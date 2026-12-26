// CSV export.
package tw.idv.woofdog.easycashaccount.ledger

import java.io.Writer

/** Texts in the current language. */
data class CsvLabels(
    /** No., date, type, in/exp, money, description, location. */
    val columns: List<String>,
    /** Income, expense, budget. */
    val kinds: List<String>,
)

/**
 * UTF-8 with a BOM, so that Excel shows non-ASCII text correctly; the caller encodes the writer in
 * UTF-8. Amounts are the stored values, without thousands separators.
 */
fun writeCsv(out: Writer, transactions: List<Transaction>, labels: CsvLabels) {
    out.write("\uFEFF" + labels.columns.joinToString(",") + "\r\n")
    for (t in transactions) {
        val e = t.entry
        out.write(
            listOf(
                    t.no.toString(),
                    e.date.toString(),
                    quote(e.typeName),
                    labels.kinds[e.kind.db],
                    e.money.stripTrailingZeros().toPlainString(),
                    quote(e.descript),
                    quote(e.location),
                )
                .joinToString(",") + "\r\n",
        )
    }
    out.flush()
}

private fun quote(text: String) = "\"" + text.replace("\"", "\"\"") + "\""
