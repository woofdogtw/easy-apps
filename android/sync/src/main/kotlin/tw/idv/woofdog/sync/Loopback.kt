package tw.idv.woofdog.sync

import java.io.Closeable
import java.io.IOException
import java.net.InetAddress
import java.net.ServerSocket
import java.net.Socket
import java.util.concurrent.LinkedBlockingQueue
import kotlin.concurrent.thread

private const val REQUEST_TIMEOUT_MS = 10_000
private const val MAX_REQUEST = 16 * 1024

/**
 * A server on this device, where the browser sends the result of a login. [text] is the page that
 * the browser shows then.
 */
internal class Loopback(text: String) : Closeable {
    private val page =
        "<!DOCTYPE html><meta charset=\"utf-8\"><title>$text</title>" +
            "<meta name=\"viewport\" content=\"width=device-width\">" +
            "<p style=\"font: 18px sans-serif; text-align: center; margin: 4em 1em\">$text</p>"
    private val results = LinkedBlockingQueue<Result<String>>()
    private val listeners = listen()
    @Volatile private var closed = false

    val port = listeners[0].localPort

    /** Answers the browser, which brings the code that comes with [state]. */
    fun start(redirect: String, state: String) {
        for (listener in listeners) {
            thread(isDaemon = true, name = "login") { serve(listener, redirect, state) }
        }
    }

    /** Blocks until the service has sent a code. */
    fun await(): String = results.take().getOrThrow()

    override fun close() {
        closed = true
        results.offer(Result.failure(SyncException.Stopped()))
        for (listener in listeners) runCatching { listener.close() }
    }

    private fun serve(listener: ServerSocket, redirect: String, state: String) {
        while (!closed) {
            val socket =
                try {
                    listener.accept()
                } catch (_: IOException) {
                    if (closed) return
                    Thread.sleep(100)
                    continue
                }
            // All at the same time, because some of them never send anything.
            thread(isDaemon = true, name = "login") {
                socket.use { runCatching { answer(it, redirect, state) } }
            }
        }
    }

    private fun answer(socket: Socket, redirect: String, state: String) {
        socket.soTimeout = REQUEST_TIMEOUT_MS
        val input = socket.getInputStream()
        val request = StringBuilder()
        val buffer = ByteArray(4096)
        while ("\r\n\r\n" !in request) {
            val read = input.read(buffer)
            if (read < 0 || request.length + read > MAX_REQUEST) return
            request.append(String(buffer, 0, read, Charsets.ISO_8859_1))
        }
        val text = request.toString()
        val path = if (text.startsWith("GET ")) text.substring(4).substringBefore(' ') else null
        val result = path?.let {
            runCatching { OAuth.codeOf("http://localhost$it", redirect, state) }
                .fold({ code -> code?.let { Result.success(it) } }, { Result.failure(it) })
        }
        val body = if (result != null) page else ""
        val bytes = body.toByteArray()
        val head =
            "HTTP/1.1 ${if (result != null) "200 OK" else "404 Not Found"}\r\n" +
                "Content-Type: text/html; charset=utf-8\r\nContent-Length: ${bytes.size}\r\n" +
                "Cache-Control: no-store\r\nConnection: close\r\n\r\n"
        val output = socket.getOutputStream()
        output.write(head.toByteArray() + bytes)
        output.flush()
        if (result != null) results.offer(result)
    }
}

/** `localhost` may mean either version of IP, so it uses the same port of both if it can. */
private fun listen(): List<ServerSocket> {
    val first = ServerSocket(0, 50, InetAddress.getByName("127.0.0.1"))
    val other = runCatching { ServerSocket(first.localPort, 50, InetAddress.getByName("::1")) }
    return listOfNotNull(first, other.getOrNull())
}

/**
 * A login in the browser, with a server on this device for the result. [run] blocks; [close] stops
 * it from another thread.
 */
class BrowserLogin(private val config: Config, private val method: Method, text: String) :
    Closeable {
    private val loopback =
        try {
            Loopback(text)
        } catch (e: IOException) {
            throw SyncException.Local(e)
        }

    /** [open] gets the page where the user logs in. */
    fun run(open: (String) -> Unit): Login {
        val redirect = "http://localhost:${loopback.port}"
        val (state, verifier) = OAuth.random() to OAuth.random()
        val code = loopback.use {
            it.start(redirect, state)
            open(OAuth.page(config, method, redirect, state, verifier))
            it.await()
        }
        return OAuth.finish(config, method, code, redirect, verifier)
    }

    override fun close() = loopback.close()
}
