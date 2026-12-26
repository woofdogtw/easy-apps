// FTPS and SFTP servers to try the app with, from an emulator on this computer (host 10.0.2.2):
//
//     SYNC_SERVE=/some/folder ./gradlew :sync:test --tests '*ServeForEmulator'
//
// User "me", password "secret"; FTPS with explicit TLS on port 2121, SFTP on port 2222, both in
// the same folder. They stop after SYNC_MINUTES (10).
package tw.idv.woofdog.sync

import java.io.File
import org.apache.ftpserver.DataConnectionConfigurationFactory
import org.apache.ftpserver.FtpServerFactory
import org.apache.ftpserver.listener.ListenerFactory
import org.apache.ftpserver.ssl.SslConfigurationFactory
import org.apache.ftpserver.usermanager.ClearTextPasswordEncryptor
import org.apache.ftpserver.usermanager.PropertiesUserManagerFactory
import org.apache.ftpserver.usermanager.impl.BaseUser
import org.apache.ftpserver.usermanager.impl.WritePermission
import org.apache.sshd.common.file.virtualfs.VirtualFileSystemFactory
import org.apache.sshd.server.SshServer
import org.apache.sshd.server.keyprovider.SimpleGeneratorHostKeyProvider
import org.apache.sshd.sftp.server.SftpSubsystemFactory
import org.junit.Assume.assumeTrue
import org.junit.Test

class ServeForEmulator {
    @Test
    fun serve() {
        val folder = System.getenv("SYNC_SERVE")
        assumeTrue(folder != null)
        val home = File(folder!!).apply { mkdirs() }
        val keystore = File(home.parentFile, "emulator-server.p12")
        if (!keystore.exists()) {
            val keytool = File(System.getProperty("java.home"), "bin/keytool").path
            val command =
                listOf(keytool, "-genkeypair", "-alias", "ftp", "-keyalg", "RSA") +
                    listOf("-validity", "30", "-dname", "CN=emulator", "-storetype", "PKCS12") +
                    listOf("-keystore", keystore.path, "-storepass", "secret", "-keypass", "secret")
            ProcessBuilder(command).inheritIO().start().waitFor()
        }
        val ssl = SslConfigurationFactory()
        ssl.keystoreFile = keystore
        ssl.keystoreType = "PKCS12"
        ssl.keystorePassword = "secret"
        ssl.keyPassword = "secret"
        val listener = ListenerFactory()
        listener.port = 2121
        listener.sslConfiguration = ssl.createSslConfiguration()
        val data = DataConnectionConfigurationFactory()
        data.passivePorts = "2122-2130"
        listener.dataConnectionConfiguration = data.createDataConnectionConfiguration()
        val factory = FtpServerFactory()
        factory.addListener("default", listener.createListener())
        val users = File(home.parentFile, "emulator-users.properties").apply { createNewFile() }
        val userFactory = PropertiesUserManagerFactory()
        userFactory.file = users
        userFactory.passwordEncryptor = ClearTextPasswordEncryptor()
        factory.userManager = userFactory.createUserManager()
        val user = BaseUser()
        user.name = "me"
        user.password = "secret"
        user.homeDirectory = home.path
        user.authorities = listOf(WritePermission())
        factory.userManager.save(user)
        val server = factory.createServer()
        server.start()
        val sftp = SshServer.setUpDefaultServer()
        sftp.port = 2222
        val hostKey = File(home.parentFile, "emulator-host.ser").toPath()
        sftp.keyPairProvider = SimpleGeneratorHostKeyProvider(hostKey)
        sftp.setPasswordAuthenticator { name, password, _ -> name == "me" && password == "secret" }
        sftp.subsystemFactories = listOf(SftpSubsystemFactory())
        sftp.fileSystemFactory = VirtualFileSystemFactory(home.toPath())
        sftp.start()
        val minutes = System.getenv("SYNC_MINUTES")?.toLongOrNull() ?: 10
        Thread.sleep(minutes * 60_000)
        sftp.stop(true)
        server.stop()
    }
}
