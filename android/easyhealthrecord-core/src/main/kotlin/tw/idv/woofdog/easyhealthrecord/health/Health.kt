// The records: database access, statistics and CSV. It does not use Android, so the tests run on
// the JVM. Errors are types only; the UI turns them into texts in the current language.
package tw.idv.woofdog.easyhealthrecord.health

import java.math.BigDecimal

/** One value of a record. */
data class Field(
    /** The column in the database, which is also the key of the texts. */
    val name: String,
    val required: Boolean = false,
    /** Whether the value has no decimals. */
    val integer: Boolean = false,
)

/** Every kind has a table of its own. */
enum class Kind(
    /** The key of the texts, and of the names of exported files. */
    val key: String,
    internal val table: String,
    val fields: List<Field>,
) {
    WEIGHT(
        "weight",
        "db_body_weight",
        listOf(
            Field("weight", required = true),
            Field("fat"),
            Field("int_fat"),
            Field("bmi"),
            Field("wc"),
            Field("bone"),
            Field("muscle"),
            Field("water"),
            Field("metabolic", integer = true),
            Field("age", integer = true),
        ),
    ),
    PRESSURE(
        "pressure",
        "db_blood_pressure",
        listOf(
            Field("systolic", required = true, integer = true),
            Field("diastolic", required = true, integer = true),
            Field("pulse", integer = true),
        ),
    ),
    GLUCOSE("glucose", "db_blood_glucose", listOf(Field("glucose", required = true))),
}

/** When the blood glucose was measured. The values are those of the `meal` column. */
enum class Meal(val db: Int) {
    NORMAL(0),
    BEFORE(1),
    AFTER(2);

    companion object {
        fun fromDb(n: Long): Meal? = entries.firstOrNull { it.db.toLong() == n }
    }
}

/**
 * The content of a record, without its number.
 *
 * [values] are in the order of the fields of the kind; 0 is not measured. They are the stored
 * values, which may have more decimals than can be entered. When a record is modified without
 * touching a value, pass it back unchanged. Values are compared with [BigDecimal.compareTo],
 * because [BigDecimal.equals] also compares the scale.
 */
data class Entry(
    val time: Moment,
    val values: List<BigDecimal>,
    /** Only for the blood glucose. */
    val meal: Meal = Meal.NORMAL,
    val comment: String = "",
) {
    override fun equals(other: Any?): Boolean =
        other is Entry &&
            time == other.time &&
            values.size == other.values.size &&
            values.indices.all { values[it].compareTo(other.values[it]) == 0 } &&
            meal == other.meal &&
            comment == other.comment

    override fun hashCode(): Int =
        listOf(time, values.map { it.stripTrailingZeros() }, meal, comment).hashCode()
}

data class Record(
    /** Unix time of creation, and the only key within its kind. */
    val id: Long,
    val entry: Entry,
)

/** The records of each kind, for example all records of a database. */
data class Records(
    val weight: List<Record> = emptyList(),
    val pressure: List<Record> = emptyList(),
    val glucose: List<Record> = emptyList(),
) {
    operator fun get(kind: Kind): List<Record> =
        when (kind) {
            Kind.WEIGHT -> weight
            Kind.PRESSURE -> pressure
            Kind.GLUCOSE -> glucose
        }

    fun with(kind: Kind, list: List<Record>): Records =
        when (kind) {
            Kind.WEIGHT -> copy(weight = list)
            Kind.PRESSURE -> copy(pressure = list)
            Kind.GLUCOSE -> copy(glucose = list)
        }

    val count
        get() = weight.size + pressure.size + glucose.size
}

/** How many records of each kind an import has added or would add. */
data class Inserted(val weight: Int = 0, val pressure: Int = 0, val glucose: Int = 0) {
    operator fun get(kind: Kind): Int =
        when (kind) {
            Kind.WEIGHT -> weight
            Kind.PRESSURE -> pressure
            Kind.GLUCOSE -> glucose
        }

    fun with(kind: Kind, count: Int): Inserted =
        when (kind) {
            Kind.WEIGHT -> copy(weight = count)
            Kind.PRESSURE -> copy(pressure = count)
            Kind.GLUCOSE -> copy(glucose = count)
        }

    val total
        get() = weight + pressure + glucose
}

sealed class HealthException(message: String? = null, cause: Throwable? = null) :
    Exception(message, cause) {
    /** [code] is the primary SQLite result code. */
    class Sqlite(val code: Int, cause: Throwable) : HealthException(cause.message, cause)

    class Io(cause: java.io.IOException) : HealthException(cause.message, cause)

    class NotOurs : HealthException("not an Easy Health Record database")

    class TooNew(val version: Long) :
        HealthException("database version $version is newer than this program")

    class ReadOnly : HealthException("the database is read-only")

    class Cancelled : HealthException("cancelled")

    class NotFound : HealthException("not found")

    class BadRecord(val id: Long) : HealthException("record $id has invalid data")

    class FileExists : HealthException("the file already exists")

    class SameFile : HealthException("the source and the destination are the same file")

    class FileName(val error: NameError) : HealthException("invalid file name: $error")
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
        if (isCancelled) throw HealthException.Cancelled()
    }
}
