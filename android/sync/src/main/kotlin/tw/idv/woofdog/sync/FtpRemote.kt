package tw.idv.woofdog.sync

import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.io.IOException
import java.net.Socket
import java.security.KeyStore
import java.security.cert.CertificateException
import java.security.cert.X509Certificate
import java.time.Duration
import javax.net.ssl.SSLContext
import javax.net.ssl.SSLEngine
import javax.net.ssl.SSLException
import javax.net.ssl.SSLHandshakeException
import javax.net.ssl.SSLSocket
import javax.net.ssl.TrustManagerFactory
import javax.net.ssl.X509ExtendedTrustManager
import javax.net.ssl.X509TrustManager
import org.apache.commons.net.ftp.FTP
import org.apache.commons.net.ftp.FTPClient
import org.apache.commons.net.ftp.FTPReply
import org.apache.commons.net.ftp.FTPSClient

/** FTP, with or without TLS. */
internal class FtpRemote(private val config: Ftp, private val server: Server) : Remote {
    private val sockets = Sockets()
    private var client: FTPClient? = null

    override fun connect() {
        client?.let { runCatching { it.disconnect() } }
        client = null
        sockets.prune()
        client = open()
    }

    private fun open(): FTPClient {
        val host = config.host.trim()
        val pinned = if (config.tls == Tls.OFF) null else Pinned(server.trusted)
        val client =
            if (pinned == null) FTPClient()
            else SecureClient(config.tls == Tls.IMPLICIT, pinned.context(), sockets)
        client.setSocketFactory(sockets)
        client.controlEncoding = "UTF-8"
        client.connectTimeout = CONNECT_TIMEOUT_MS
        client.setDefaultTimeout(CONNECT_TIMEOUT_MS)
        if (client is FTPSClient) client.isEndpointCheckingEnabled = true
        try {
            try {
                client.connect(host, config.port)
            } catch (e: SSLException) {
                // A certificate that only the user can accept, or a server without TLS.
                pinned?.seen?.let { throw server.untrusted(it) }
                throw if (e is SSLHandshakeException) SyncException.Connect(describe(e))
                else SyncException.NoTls(describe(e))
            }
            if (!FTPReply.isPositiveCompletion(client.replyCode)) {
                throw SyncException.Connect(client.reply())
            }
            if (!client.login(config.user.trim(), server.secret)) throw SyncException.Login()
            if (client is FTPSClient) {
                // Encrypts the data connections too.
                try {
                    client.execPBSZ(0)
                    client.execPROT("P")
                } catch (e: SSLException) {
                    throw SyncException.NoTls(describe(e))
                }
            }
            // Not every server knows this, and most that do not use UTF-8 anyway.
            client.sendCommand("OPTS UTF8 ON")
            if (!client.setFileType(FTP.BINARY_FILE_TYPE)) {
                throw SyncException.Connect(client.reply())
            }
            client.enterLocalPassiveMode()
            // Servers behind a router often report an address that only works in their own
            // network.
            client.setPassiveNatWorkaroundStrategy { client.remoteAddress.hostAddress }
            val folder = config.folder.trim()
            if (folder.isNotEmpty() && !client.changeWorkingDirectory(folder)) {
                throw SyncException.Folder()
            }
            client.soTimeout = READ_TIMEOUT_MS
            client.setDataTimeout(Duration.ofMillis(READ_TIMEOUT_MS.toLong()))
            return client
        } catch (e: IOException) {
            runCatching { client.disconnect() }
            throw SyncException.Connect(describe(e))
        } catch (e: SyncException) {
            runCatching { client.disconnect() }
            throw e
        }
    }

    private fun client(): FTPClient = client ?: throw SyncException.Network("not connected")

    override fun trust(fingerprint: String) {
        server.trusted = fingerprint
    }

    override fun download(name: String): ByteArray? = transfer {
        val ftp = client()
        val content = ByteArrayOutputStream()
        if (ftp.retrieveFile(name, content)) return@transfer content.toByteArray()
        val refused = ftp.reply()
        // The same answer may mean that the file must not be read. Taking that for a missing file
        // would overwrite it. Some servers refuse to list an empty folder.
        val names = ftp.listNames()
        if (names != null && names.any { isName(it, name) }) throw SyncException.Refused(refused)
        null
    }

    override fun upload(name: String, content: ByteArray) = transfer {
        val ftp = client()
        if (!ftp.storeFile(name, ByteArrayInputStream(content))) {
            throw SyncException.Refused(ftp.reply())
        }
    }

    override fun remove(name: String) = transfer {
        client().deleteFile(name)
        Unit
    }

    override fun replace(from: String, to: String) = transfer {
        val ftp = client()
        if (ftp.rename(from, to)) return@transfer
        // This server does not replace existing files: move the old one out of the way.
        val old = oldName(to)
        ftp.deleteFile(old)
        if (!ftp.rename(to, old)) throw SyncException.Refused(ftp.reply())
        if (!ftp.rename(from, to)) {
            val refused = ftp.reply()
            ftp.rename(old, to)
            throw SyncException.Refused(refused)
        }
        ftp.deleteFile(old)
        Unit
    }

    override fun close() {
        val ftp = client ?: return
        client = null
        runCatching {
            ftp.soTimeout = 2_000
            ftp.logout()
        }
        runCatching { ftp.disconnect() }
    }

    override fun abort() = sockets.closeAll()

    private inline fun <T> transfer(block: () -> T): T {
        sockets.prune()
        return try {
            block()
        } catch (e: IOException) {
            throw SyncException.Network(describe(e))
        }
    }
}

private fun FTPClient.reply() = replyString?.trim().orEmpty()

/** Some servers list names with their folder. */
internal fun isName(listed: String, name: String) = listed.trimEnd().split('/', '\\').last() == name

/**
 * Encrypts the data connections as if they were the control connection, so that the server can
 * resume the same TLS session. Many servers require that, but the JDK only resumes sessions with
 * the same host and port.
 */
private class SecureClient(implicit: Boolean, context: SSLContext, private val plain: Sockets) :
    FTPSClient(implicit, context) {
    private val factory = context.socketFactory
    private var isProtected = false

    override fun execPROT(prot: String?) {
        super.execPROT(prot)
        isProtected = prot == "P"
        // The data connections stay plain until they are wrapped below.
        setSocketFactory(plain)
    }

    override fun _openDataConnection_(command: String?, arg: String?): Socket? {
        val socket = super._openDataConnection_(command, arg) ?: return null
        if (!isProtected) return socket
        val secure = factory.createSocket(socket, _hostname_, remotePort, true) as SSLSocket
        secure.useClientMode = true
        secure.startHandshake()
        return secure
    }
}

/** Accepts what the system accepts, and the one certificate that the user trusts. */
private class Pinned(private val trusted: String?) : X509ExtendedTrustManager() {
    private val system = systemTrust()

    /** The fingerprint of a certificate that was not accepted. */
    @Volatile var seen: String? = null

    fun context(): SSLContext =
        SSLContext.getInstance("TLS").apply { init(null, arrayOf(this@Pinned), null) }

    private fun check(chain: Array<out X509Certificate>, verify: () -> Unit) {
        val fingerprint = fingerprint(chain[0].encoded)
        if (fingerprint == trusted) return
        try {
            verify()
        } catch (e: CertificateException) {
            seen = fingerprint
            throw e
        }
    }

    override fun checkServerTrusted(
        chain: Array<out X509Certificate>,
        authType: String,
        socket: Socket?,
    ) =
        check(chain) {
            // This one also compares the name of the host with the certificate.
            if (system is X509ExtendedTrustManager)
                system.checkServerTrusted(chain, authType, socket)
            else system.checkServerTrusted(chain, authType)
        }

    override fun checkServerTrusted(
        chain: Array<out X509Certificate>,
        authType: String,
        engine: SSLEngine?,
    ) =
        check(chain) {
            if (system is X509ExtendedTrustManager)
                system.checkServerTrusted(chain, authType, engine)
            else system.checkServerTrusted(chain, authType)
        }

    override fun checkServerTrusted(chain: Array<out X509Certificate>, authType: String) =
        check(chain) { system.checkServerTrusted(chain, authType) }

    override fun checkClientTrusted(chain: Array<out X509Certificate>, authType: String) =
        throw CertificateException("not a server")

    override fun checkClientTrusted(
        chain: Array<out X509Certificate>,
        authType: String,
        socket: Socket?,
    ) = throw CertificateException("not a server")

    override fun checkClientTrusted(
        chain: Array<out X509Certificate>,
        authType: String,
        engine: SSLEngine?,
    ) = throw CertificateException("not a server")

    override fun getAcceptedIssuers(): Array<X509Certificate> = system.acceptedIssuers
}

private fun systemTrust(): X509TrustManager {
    val factory = TrustManagerFactory.getInstance(TrustManagerFactory.getDefaultAlgorithm())
    factory.init(null as KeyStore?)
    return factory.trustManagers.filterIsInstance<X509TrustManager>().first()
}

/** SHA-256 the way other programs show it, such as `3F:A1:09`. */
internal fun fingerprint(certificate: ByteArray) =
    sha256(certificate).joinToString(":") { "%02X".format(it) }

internal fun describe(e: Throwable): String =
    e.message?.trim()?.ifEmpty { null } ?: e.javaClass.simpleName
