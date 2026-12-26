// Synchronizes with real FTP, FTPS and SFTP servers on this computer, as the ignored test of the
// desktop version does with a server of the user.
package tw.idv.woofdog.sync

import com.jcraft.jsch.JSch
import com.jcraft.jsch.KeyPair
import java.io.File
import java.nio.file.Files
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.TimeUnit
import org.apache.ftpserver.FtpServer
import org.apache.ftpserver.FtpServerFactory
import org.apache.ftpserver.listener.ListenerFactory
import org.apache.ftpserver.ssl.SslConfigurationFactory
import org.apache.ftpserver.usermanager.ClearTextPasswordEncryptor
import org.apache.ftpserver.usermanager.PropertiesUserManagerFactory
import org.apache.ftpserver.usermanager.impl.BaseUser
import org.apache.ftpserver.usermanager.impl.WritePermission
import org.apache.sshd.common.file.virtualfs.VirtualFileSystemFactory
import org.apache.sshd.server.SshServer
import org.apache.sshd.server.auth.pubkey.AcceptAllPublickeyAuthenticator
import org.apache.sshd.server.keyprovider.SimpleGeneratorHostKeyProvider
import org.apache.sshd.sftp.server.SftpSubsystemFactory
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

private const val USER = "me"
private const val PASSWORD = "secret"

class ServersTest {
    private val root: File = Files.createTempDirectory("servers").toFile()
    private val home = File(root, "home").apply { mkdirs() }
    private val stops = mutableListOf<() -> Unit>()

    @After
    fun clean() {
        stops.forEach { it() }
        root.deleteRecursively()
    }

    /** A certificate that no system trusts. */
    private fun keystore(): File {
        val file = File(root, "server.p12")
        val keytool = File(System.getProperty("java.home"), "bin/keytool").path
        val command =
            listOf(keytool, "-genkeypair", "-alias", "ftp", "-keyalg", "RSA", "-keysize", "2048") +
                listOf("-validity", "2", "-dname", "CN=localhost", "-storetype", "PKCS12") +
                listOf("-keystore", file.path, "-storepass", PASSWORD, "-keypass", PASSWORD)
        val process = ProcessBuilder(command).redirectErrorStream(true).start()
        process.inputStream.readBytes()
        assertEquals(0, process.waitFor())
        return file
    }

    /** Returns the port. */
    private fun ftpServer(tls: Tls?): Int {
        val factory = FtpServerFactory()
        val listener = ListenerFactory()
        listener.port = 0
        if (tls != null) {
            val ssl = SslConfigurationFactory()
            ssl.keystoreFile = keystore()
            ssl.keystoreType = "PKCS12"
            ssl.keystorePassword = PASSWORD
            ssl.keyPassword = PASSWORD
            listener.sslConfiguration = ssl.createSslConfiguration()
            listener.isImplicitSsl = tls == Tls.IMPLICIT
        }
        val created = listener.createListener()
        factory.addListener("default", created)
        val users = File(root, "users.properties").apply { createNewFile() }
        val userFactory = PropertiesUserManagerFactory()
        userFactory.file = users
        userFactory.passwordEncryptor = ClearTextPasswordEncryptor()
        factory.userManager = userFactory.createUserManager()
        val user = BaseUser()
        user.name = USER
        user.password = PASSWORD
        user.homeDirectory = home.path
        user.authorities = listOf(WritePermission())
        factory.userManager.save(user)
        val server: FtpServer = factory.createServer()
        server.start()
        stops += { server.stop() }
        return created.port
    }

    private fun sftpServer(): Int {
        val server = SshServer.setUpDefaultServer()
        server.port = 0
        server.keyPairProvider = SimpleGeneratorHostKeyProvider(File(root, "host.ser").toPath())
        server.setPasswordAuthenticator { user, password, _ ->
            user == USER && password == PASSWORD
        }
        server.publickeyAuthenticator = AcceptAllPublickeyAuthenticator.INSTANCE
        server.subsystemFactories = listOf(SftpSubsystemFactory())
        server.fileSystemFactory = VirtualFileSystemFactory(home.toPath())
        server.start()
        stops += { server.stop(true) }
        return server.port
    }

    /** The number of questions about the server, and the result. */
    private fun run(
        setup: Setup,
        config: Config,
        secret: String,
        trust: Answer,
    ): Pair<Int, Message.Done> {
        val messages = LinkedBlockingQueue<Message>()
        val sync = Sync.start(setup.task(config, secret)) { messages.put(it) }
        var trusts = 0
        while (true) {
            when (val message = messages.poll(60, TimeUnit.SECONDS) ?: error("no result")) {
                is Message.Progress,
                is Message.Secret -> {}
                is Message.Trust -> {
                    trusts += 1
                    sync.answer(trust)
                }
                is Message.Ask -> error("$message")
                is Message.Done -> {
                    setup.checkLeftovers()
                    // Neither the temporary file nor the old one is left on the server.
                    assertTrue(home.list()!!.all { it == NAME })
                    return trusts to message
                }
            }
        }
    }

    /** Like the ignored test of the desktop version. */
    private fun synchronize(config: Config, secret: String, trusts: Boolean) {
        val (here, there) = TextSetup() to TextSetup()
        stops += { here.close() }
        stops += { there.close() }
        fun expect(setup: Setup, outcome: Outcome) {
            val (asked, done) = run(setup, config, secret, Answer.NO)
            assertEquals(done.error?.toString(), 0 to outcome, asked to done.outcome)
        }
        if (trusts) {
            val (asked, done) = run(here, config, secret, Answer.NO)
            assertTrue(done.error.toString(), done.error is SyncException.Untrusted)
            assertEquals(1, asked)
            assertTrue(home.list()!!.isEmpty())
        }
        val done = runEmpty(here, config, secret)
        assertEquals(done.error?.toString(), Outcome.CREATED, done.outcome)
        expect(here, Outcome.SAME)
        // This replaces an existing file.
        here.write(here.local, 90, 1100)
        expect(here, Outcome.UPLOADED)
        expect(here, Outcome.SAME)

        // Another device that had the same file before.
        there.write(there.local, 90, 1100)
        assertEquals(Outcome.SAME, runEmpty(there, config, secret).outcome)
        there.write(there.local, 5, 1200)
        expect(there, Outcome.UPLOADED)
        expect(here, Outcome.DOWNLOADED)
        assertEquals(5 to 1200L, content(here.local))

        val wrong =
            config.copy(
                ftp = config.ftp.copy(folder = "no such folder"),
                sftp = config.sftp.copy(folder = "no such folder"),
            )
        val folder = run(here, wrong, secret, Answer.NO).second.error
        assertTrue(folder.toString(), folder is SyncException.Folder)
        val login = run(here, config, "wrong", Answer.NO).second.error
        assertTrue(
            login.toString(),
            login is SyncException.Login || login is SyncException.Passphrase,
        )
    }

    /** Trusts the server, which another device would have to do too. */
    private fun runEmpty(setup: Setup, config: Config, secret: String) =
        run(setup, config, secret, Answer.YES).second

    private fun ftp(port: Int, tls: Tls) =
        Config(Method.FTP, ftp = Ftp("127.0.0.1", port, tls, USER, ""))

    @Test fun ftp() = synchronize(ftp(ftpServer(null), Tls.OFF), PASSWORD, trusts = false)

    @Test
    fun explicitTls() = synchronize(ftp(ftpServer(Tls.EXPLICIT), Tls.EXPLICIT), PASSWORD, true)

    @Test
    fun implicitTls() = synchronize(ftp(ftpServer(Tls.IMPLICIT), Tls.IMPLICIT), PASSWORD, true)

    @Test
    fun refusesToGoOnWithoutTls() {
        TextSetup().use { s ->
            val done = run(s, ftp(ftpServer(null), Tls.EXPLICIT), PASSWORD, Answer.YES).second
            assertTrue(done.error.toString(), done.error is SyncException.NoTls)
        }
    }

    @Test
    fun sftpWithAPassword() {
        val config = Config(Method.SFTP, sftp = Sftp("127.0.0.1", sftpServer(), USER))
        synchronize(config, PASSWORD, trusts = true)
    }

    @Test
    fun sftpWithAKey() {
        val key = File(root, "id_test")
        val pair = KeyPair.genKeyPair(JSch(), KeyPair.RSA, 2048)
        pair.writePrivateKey(key.path, PASSWORD.toByteArray())
        pair.dispose()
        val config = Config(Method.SFTP, sftp = Sftp("127.0.0.1", sftpServer(), USER, key.path))
        synchronize(config, PASSWORD, trusts = true)
        TextSetup().use { s ->
            val error = run(s, config, "", Answer.YES).second.error
            assertTrue(error.toString(), error is SyncException.Passphrase)
        }
        key.writeText("not a key")
        TextSetup().use { s ->
            val error = run(s, config, PASSWORD, Answer.YES).second.error
            assertTrue(error.toString(), error is SyncException.KeyFile)
        }
    }
}
