// Synchronizing one file with a remote host, ported from rust/crates/sync and
// rust/apps/easycashaccount/src/sync. See section 8 of doc/easycashaccount/rust-spec.md.
package tw.idv.woofdog.sync

/** Who the server claims to be. */
data class Identity(
    /** The name under which the fingerprint is remembered. */
    val server: String,
    val fingerprint: String,
    /** What was trusted until now, if it was something else. */
    val previous: String?,
)

sealed class SyncException(message: String, cause: Throwable? = null) : Exception(message, cause) {
    class Connect(val error: String) : SyncException("cannot connect: $error")

    /** The user has asked for encryption, so it must not go on without it. */
    class NoTls(val error: String) : SyncException("the server does not support TLS: $error")

    class Login : SyncException("wrong user name or password")

    /** The service does not accept the token any more. */
    class LoggedOut : SyncException("not logged in any more")

    /** The user did not allow the access. */
    class Denied : SyncException("the access was not allowed")

    class Untrusted(val identity: Identity) :
        SyncException("the identity of the server is not trusted")

    class KeyFile(val error: String) : SyncException("cannot read the key file: $error")

    class Passphrase : SyncException("the passphrase of the key file is missing or wrong")

    class Folder : SyncException("the remote folder does not exist")

    /** Google Drive allows that, but nobody knows which one is meant. */
    class SeveralFolders(val name: String) :
        SyncException("there are several folders with the name $name")

    /** Only for a new local file, which has nothing to upload. */
    class Missing(val name: String) : SyncException("there is no remote file $name")

    class Network(val error: String) : SyncException("the connection was interrupted: $error")

    class Refused(val error: String) : SyncException("the server refused: $error")

    class Full : SyncException("there is no space left")

    class Damaged : SyncException("the uploaded file differs")

    class RemoteInvalid : SyncException("the remote file is not a valid database")

    class LocalInvalid : SyncException("the local file is not a valid database")

    class LocalChanged : SyncException("the local file has changed meanwhile")

    /** [cause] is what the format or the file system has thrown. */
    class Local(cause: Throwable) : SyncException("local file: ${cause.message}", cause)

    /** The files are not meant for each other, such as books of two languages. */
    class Incompatible : SyncException("the files of both sides do not belong together")

    /** The user has decided to leave both sides as they are. */
    class Stopped : SyncException("stopped by the user")

    /** Whether changing the settings may help. */
    val isAboutSettings
        get() =
            when (this) {
                is Connect,
                is NoTls,
                is Login,
                is KeyFile,
                is Passphrase,
                is Folder,
                is Missing -> true
                else -> false
            }
}
