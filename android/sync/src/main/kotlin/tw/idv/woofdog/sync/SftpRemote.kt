package tw.idv.woofdog.sync

import com.jcraft.jsch.ChannelSftp
import com.jcraft.jsch.HostKey
import com.jcraft.jsch.HostKeyRepository
import com.jcraft.jsch.JSch
import com.jcraft.jsch.JSchException
import com.jcraft.jsch.KeyPair
import com.jcraft.jsch.Session
import com.jcraft.jsch.SftpException
import com.jcraft.jsch.UIKeyboardInteractive
import com.jcraft.jsch.UserInfo
import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.io.File
import java.io.IOException
import java.net.Socket
import java.util.Base64

/** Some servers ask more than one question, but none asks forever. */
private const val MAX_PROMPTS = 5

/** SFTP, with a password or a key file. */
internal class SftpRemote(private val config: Sftp, private val server: Server) : Remote {
    private val sockets = Sockets()
    private var session: Session? = null
    private var files: ChannelSftp? = null

    /** The full path of the folder. */
    private var folder = ""

    override fun connect() {
        close()
        val jsch = JSch()
        val keys = HostKeys(server.trusted)
        jsch.hostKeyRepository = keys
        config.key?.let { addKey(jsch, File(it)) }
        val session =
            try {
                jsch.getSession(config.user.trim(), config.host.trim(), config.port)
            } catch (e: JSchException) {
                throw SyncException.Connect(describe(e))
            }
        session.setSocketFactory(
            object : com.jcraft.jsch.SocketFactory {
                override fun createSocket(host: String, port: Int) =
                    sockets.createSocket(host, port)

                override fun getInputStream(socket: Socket) = socket.getInputStream()

                override fun getOutputStream(socket: Socket) = socket.getOutputStream()
            },
        )
        session.setConfig("StrictHostKeyChecking", "yes")
        if (config.key == null) {
            session.setConfig("PreferredAuthentications", "password,keyboard-interactive")
            session.setPassword(server.secret)
            session.userInfo = Answers(server.secret)
        } else {
            session.setConfig("PreferredAuthentications", "publickey")
        }
        try {
            session.timeout = CONNECT_TIMEOUT_MS
            session.connect(CONNECT_TIMEOUT_MS)
        } catch (e: JSchException) {
            session.disconnect()
            keys.refused?.let { throw server.untrusted(it) }
            val text = e.message.orEmpty()
            if (text.startsWith("Auth fail") || text.startsWith("Auth cancel")) {
                throw SyncException.Login()
            }
            throw SyncException.Connect(describe(e))
        }
        this.session = session
        try {
            val files = session.openChannel("sftp") as ChannelSftp
            files.connect(CONNECT_TIMEOUT_MS)
            this.files = files
            folder = files.realpath(config.folder.trim().ifEmpty { "." })
            if (!files.stat(folder).isDir) throw SyncException.Folder()
            session.timeout = READ_TIMEOUT_MS
        } catch (e: Exception) {
            close()
            throw when (e) {
                is SyncException -> e
                is SftpException -> if (isNetwork(e)) connecting(e) else SyncException.Folder()
                else -> connecting(e)
            }
        }
    }

    private fun addKey(jsch: JSch, file: File) {
        val key =
            try {
                file.readBytes()
            } catch (e: IOException) {
                throw SyncException.KeyFile(describe(e))
            }
        val pair =
            try {
                KeyPair.load(jsch, key, null)
            } catch (e: JSchException) {
                throw SyncException.KeyFile(describe(e))
            }
        val passphrase = server.secret.ifEmpty { null }
        // Decrypting it clears this.
        val encrypted = pair.isEncrypted
        if (encrypted && (passphrase == null || !pair.decrypt(passphrase))) {
            throw SyncException.Passphrase()
        }
        pair.dispose()
        val bytes = if (encrypted) passphrase?.toByteArray() else null
        try {
            jsch.addIdentity("key", key, null, bytes)
        } catch (e: JSchException) {
            throw SyncException.KeyFile(describe(e))
        }
    }

    private fun files(): ChannelSftp = files ?: throw SyncException.Network("not connected")

    private fun path(name: String) = "${folder.trimEnd('/')}/$name"

    override fun trust(fingerprint: String) {
        server.trusted = fingerprint
    }

    override fun download(name: String): ByteArray? =
        try {
            ByteArrayOutputStream().also { files().get(path(name), it) }.toByteArray()
        } catch (e: SftpException) {
            if (isMissing(e)) null else throw transfer(e)
        }

    override fun upload(name: String, content: ByteArray) =
        try {
            files().put(ByteArrayInputStream(content), path(name), ChannelSftp.OVERWRITE)
        } catch (e: SftpException) {
            throw transfer(e)
        }

    override fun remove(name: String) {
        try {
            files().rm(path(name))
        } catch (e: SftpException) {
            if (isNetwork(e)) throw transfer(e)
        }
    }

    override fun replace(from: String, to: String) {
        val files = files()
        val (source, target, old) = Triple(path(from), path(to), path(oldName(to)))
        try {
            // With the extension of OpenSSH, this replaces the file at once.
            files.rename(source, target)
            return
        } catch (e: SftpException) {
            if (isNetwork(e)) throw transfer(e)
        }
        // The standard command does not replace existing files: move the old one out of the way.
        try {
            files.rm(old)
        } catch (_: SftpException) {}
        try {
            files.rename(target, old)
        } catch (e: SftpException) {
            if (!isMissing(e)) throw transfer(e)
        }
        try {
            files.rename(source, target)
        } catch (e: SftpException) {
            try {
                files.rename(old, target)
            } catch (_: SftpException) {}
            throw transfer(e)
        }
        try {
            files.rm(old)
        } catch (_: SftpException) {}
    }

    override fun close() {
        files?.let { runCatching { it.disconnect() } }
        session?.let { runCatching { it.disconnect() } }
        files = null
        session = null
    }

    override fun abort() = sockets.closeAll()
}

/** Remembers the key of the server, and accepts only the one that the user trusts. */
private class HostKeys(private val trusted: String?) : HostKeyRepository {
    @Volatile var refused: String? = null

    override fun check(host: String?, key: ByteArray): Int {
        val fingerprint = hostKeyFingerprint(key)
        if (fingerprint == trusted) return HostKeyRepository.OK
        refused = fingerprint
        return HostKeyRepository.NOT_INCLUDED
    }

    override fun add(hostkey: HostKey?, ui: UserInfo?) {}

    override fun remove(host: String?, type: String?) {}

    override fun remove(host: String?, type: String?, key: ByteArray?) {}

    override fun getKnownHostsRepositoryID() = "easy"

    override fun getHostKey(): Array<HostKey> = emptyArray()

    override fun getHostKey(host: String?, type: String?): Array<HostKey> = emptyArray()
}

/** As OpenSSH shows it, such as `SHA256:uNiVztksCsDhcc0u9e8BujQXVUpKZIDTMczCvj3tD2s`. */
internal fun hostKeyFingerprint(key: ByteArray) =
    "SHA256:" + Base64.getEncoder().withoutPadding().encodeToString(sha256(key))

/** Some servers only take the password as the answer to a question. */
private class Answers(private val secret: String) : UserInfo, UIKeyboardInteractive {
    private var prompts = 0

    override fun promptKeyboardInteractive(
        destination: String?,
        name: String?,
        instruction: String?,
        prompt: Array<out String>,
        echo: BooleanArray?,
    ): Array<String>? {
        prompts += 1
        return if (prompts > MAX_PROMPTS) null else Array(prompt.size) { secret }
    }

    override fun getPassphrase(): String? = null

    override fun getPassword(): String = secret

    // The password has been tried already; asking again would not help.
    override fun promptPassword(message: String?) = false

    override fun promptPassphrase(message: String?) = false

    override fun promptYesNo(message: String?) = false

    override fun showMessage(message: String?) {}
}

private fun isMissing(e: SftpException) = e.id == ChannelSftp.SSH_FX_NO_SUCH_FILE

/** Whether the connection has failed, rather than the server refused. */
private fun isNetwork(e: SftpException) = e.cause != null && e.cause !is SftpException

private fun connecting(e: Exception) = SyncException.Connect(describe(e))

private fun transfer(e: SftpException): SyncException =
    if (isNetwork(e)) SyncException.Network(describe(e.cause!!))
    else SyncException.Refused("${statusName(e.id)}: ${e.message.orEmpty()}")

private fun statusName(id: Int) =
    when (id) {
        ChannelSftp.SSH_FX_EOF -> "Eof"
        ChannelSftp.SSH_FX_NO_SUCH_FILE -> "NoSuchFile"
        ChannelSftp.SSH_FX_PERMISSION_DENIED -> "PermissionDenied"
        ChannelSftp.SSH_FX_FAILURE -> "Failure"
        ChannelSftp.SSH_FX_BAD_MESSAGE -> "BadMessage"
        ChannelSftp.SSH_FX_OP_UNSUPPORTED -> "OpUnsupported"
        else -> "Status $id"
    }
