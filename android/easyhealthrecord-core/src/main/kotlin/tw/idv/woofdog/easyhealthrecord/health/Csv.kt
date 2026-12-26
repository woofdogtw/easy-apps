// CSV export.
package tw.idv.woofdog.easyhealthrecord.health

import java.io.Writer

/** Texts in the current language. */
data class CsvLabels(
    val id: String,
    val time: String,
    /** In the order of the fields of the kind. */
    val fields: List<String>,
    val meal: String,
    /** In the order of [Meal.entries]. */
    val meals: List<String>,
    val comment: String,
)

/**
 * UTF-8 with a BOM, so that Excel shows non-ASCII text correctly; the caller encodes the writer in
 * UTF-8. The values are the stored ones; what has not been measured is empty.
 */
fun writeCsv(out: Writer, kind: Kind, records: List<Record>, labels: CsvLabels) {
    val hasMeal = kind == Kind.GLUCOSE
    val header =
        listOf(labels.id, labels.time) +
            labels.fields +
            (if (hasMeal) listOf(labels.meal) else emptyList()) +
            labels.comment
    out.write("\uFEFF" + header.joinToString(",") + "\r\n")
    for (r in records) {
        val e = r.entry
        val cells = mutableListOf(r.id.toString(), e.time.toString())
        e.values.mapTo(cells) {
            if (it.signum() == 0) "" else Numbers.normalize(it).toPlainString()
        }
        if (hasMeal) cells += labels.meals[e.meal.db]
        cells += quote(e.comment)
        out.write(cells.joinToString(",") + "\r\n")
    }
    out.flush()
}

private fun quote(text: String) = "\"" + text.replace("\"", "\"\"") + "\""
