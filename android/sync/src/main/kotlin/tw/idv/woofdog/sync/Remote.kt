package tw.idv.woofdog.sync

import java.io.File
import java.io.IOException
import java.net.InetAddress
import java.net.InetSocketAddress
import java.net.Socket
import java.nio.file.Files
import java.nio.file.StandardCopyOption
import java.security.MessageDigest
import java.util.concurrent.CopyOnWriteArrayList
import javax.net.SocketFactory

/**
 * For everything before the first transfer. After that the user sees the progress and can cancel.
 */
internal const val CONNECT_TIMEOUT_MS = 20_000

/** A stalled transfer counts as interrupted after this. */
internal const val READ_TIMEOUT_MS = 60_000

/**
 * A folder on a remote host. Names have no path. All calls block, and may throw [SyncException].
 */
interface Remote {
    /**
     * Connects and logs in, or does it again after a break. It fails with [SyncException.Untrusted]
     * before it sends any user name or password, if the server is not trusted.
     */
    fun connect()

    /** Accepts a fingerprint for the next [connect]. */
    fun trust(fingerprint: String)

    /** `null` if there is no such file. */
    fun download(name: String): ByteArray?

    fun upload(name: String, content: ByteArray)

    /** It is not an error when there is no such file. */
    fun remove(name: String)

    /** Gives [from] the name [to], which may exist already. When it fails, [to] is still there. */
    fun replace(from: String, to: String)

    /** Says goodbye to the server. */
    fun close()

    /**
     * Closes all connections at once, from any thread, so that a blocked call returns. The
     * synchronization is cancelled.
     */
    fun abort()
}

/** What is needed to log in to a server and to recognize it. */
internal class Server(val name: String, val secret: String, var trusted: String?) {
    fun untrusted(fingerprint: String) =
        SyncException.Untrusted(Identity(name, fingerprint, trusted))
}

/** The name under which a file is kept while another one takes its place. */
internal fun oldName(name: String) = ".$name.old"

/** The names in a path that the user has entered. */
internal fun folders(path: String): List<String> =
    path.split('/', '\\').map { it.trim() }.filter { it !in listOf("", ".", "..") }

internal fun sha256(bytes: ByteArray): ByteArray =
    MessageDigest.getInstance("SHA-256").digest(bytes)

/** Remembers the sockets that it makes, to close them when the synchronization is cancelled. */
internal class Sockets : SocketFactory() {
    private val open = CopyOnWriteArrayList<Socket>()
    @Volatile private var aborted = false

    override fun createSocket(): Socket {
        if (aborted) throw IOException("cancelled")
        return Socket().also { open += it }
    }

    override fun createSocket(host: String, port: Int): Socket =
        createSocket().apply { connect(InetSocketAddress(host, port), CONNECT_TIMEOUT_MS) }

    override fun createSocket(host: String, port: Int, local: InetAddress, localPort: Int) =
        createSocket().apply {
            bind(InetSocketAddress(local, localPort))
            connect(InetSocketAddress(host, port), CONNECT_TIMEOUT_MS)
        }

    override fun createSocket(host: InetAddress, port: Int): Socket =
        createSocket().apply { connect(InetSocketAddress(host, port), CONNECT_TIMEOUT_MS) }

    override fun createSocket(host: InetAddress, port: Int, local: InetAddress, localPort: Int) =
        createSocket().apply {
            bind(InetSocketAddress(local, localPort))
            connect(InetSocketAddress(host, port), CONNECT_TIMEOUT_MS)
        }

    fun closeAll() {
        aborted = true
        for (socket in open) runCatching { socket.close() }
        open.clear()
    }

    /** Forgets the closed ones, which the data connections of FTP leave behind. */
    fun prune() {
        open.removeAll { it.isClosed }
    }
}

/** A local folder that stands in for a server in tests. */
internal class Folder(private val path: File) : Remote {
    override fun connect() {
        if (!path.isDirectory) throw SyncException.Folder()
    }

    override fun trust(fingerprint: String) {}

    override fun download(name: String): ByteArray? {
        val file = File(path, name)
        if (!file.exists()) return null
        return try {
            file.readBytes()
        } catch (e: IOException) {
            throw SyncException.Refused(e.toString())
        }
    }

    override fun upload(name: String, content: ByteArray) =
        try {
            File(path, name).writeBytes(content)
        } catch (e: IOException) {
            throw SyncException.Refused(e.toString())
        }

    override fun remove(name: String) {
        File(path, name).delete()
    }

    override fun replace(from: String, to: String) {
        try {
            val target = File(path, to).toPath()
            Files.move(File(path, from).toPath(), target, StandardCopyOption.REPLACE_EXISTING)
        } catch (e: IOException) {
            throw SyncException.Refused(e.toString())
        }
    }

    override fun close() {}

    override fun abort() {}
}
