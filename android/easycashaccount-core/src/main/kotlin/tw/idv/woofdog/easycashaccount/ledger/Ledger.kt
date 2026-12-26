// The ledger: database access, search, statistics and CSV. It does not use Android, so the tests
// run on the JVM. Errors are types only; the UI turns them into texts in the current language.
package tw.idv.woofdog.easycashaccount.ledger

import java.math.BigDecimal

/** The values are those of the `in_out` column. */
enum class Kind(val db: Int) {
    INCOME(0),
    EXPENSE(1),
    BUDGET(2);

    companion object {
        fun fromDb(n: Long): Kind? = entries.firstOrNull { it.db.toLong() == n }
    }
}

/**
 * The content of a transaction, without its number.
 *
 * [money] is the stored value, which may have more than three decimals. When a transaction is
 * modified without touching the amount, pass this value back unchanged. Amounts are compared with
 * [sameMoney], because [BigDecimal.equals] also compares the scale.
 */
data class Entry(
    val date: Date,
    val typeName: String,
    val kind: Kind,
    val money: BigDecimal,
    val descript: String,
    val location: String,
) {
    override fun equals(other: Any?): Boolean =
        other is Entry &&
            date == other.date &&
            typeName == other.typeName &&
            kind == other.kind &&
            money.compareTo(other.money) == 0 &&
            descript == other.descript &&
            location == other.location

    override fun hashCode(): Int =
        listOf(date, typeName, kind, money.stripTrailingZeros(), descript, location).hashCode()
}

data class Transaction(
    /** Unix time of creation, and the only key. */
    val no: Long,
    val entry: Entry,
)

sealed class LedgerException(message: String? = null, cause: Throwable? = null) :
    Exception(message, cause) {
    /** [code] is the primary SQLite result code. */
    class Sqlite(val code: Int, cause: Throwable) : LedgerException(cause.message, cause)

    class Io(cause: java.io.IOException) : LedgerException(cause.message, cause)

    class NotLedger : LedgerException("not an Easy Cash Account database")

    class TooNew(val version: Long) :
        LedgerException("database version $version is newer than this program")

    class ReadOnly : LedgerException("the database is read-only")

    class Cancelled : LedgerException("cancelled")

    class NotFound : LedgerException("not found")

    class EmptyType : LedgerException("the type name is empty")

    class TypeExists : LedgerException("the type already exists")

    class TypeInUse(val count: Long) : LedgerException("the type is used by $count transactions")

    class BadTransaction(val no: Long) : LedgerException("transaction $no has invalid data")

    class FileExists : LedgerException("the file already exists")

    class SameFile : LedgerException("the source and the destination are the same file")

    class FileName(val error: NameError) : LedgerException("invalid file name: $error")
}

/** Lets the UI thread tell background work to stop. */
class Cancel {
    @Volatile
    var isCancelled = false
        private set

    fun cancel() {
        isCancelled = true
    }

    fun check() {
        if (isCancelled) throw LedgerException.Cancelled()
    }
}
