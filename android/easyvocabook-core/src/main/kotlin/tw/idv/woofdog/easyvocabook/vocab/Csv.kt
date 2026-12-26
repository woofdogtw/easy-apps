// CSV export.
package tw.idv.woofdog.easyvocabook.vocab

import java.io.OutputStream
import java.io.Writer

/** The number of columns. */
const val COLUMNS = 13

/**
 * UTF-8 with a BOM, so that Excel shows non-ASCII text correctly. Several values in one cell are
 * separated by line breaks.
 *
 * [name] translates the keys of classes, forms, types and groups. Names given by the user are to be
 * returned as they are.
 */
fun writeCsv(out: OutputStream, words: List<Word>, header: List<String>, name: (String) -> String) {
    require(header.size == COLUMNS)
    val writer = out.writer(Charsets.UTF_8)
    writer.write("\uFEFF")
    row(writer, header)
    for (word in words) {
        val e = word.entry
        val named = { key: String -> if (key.isEmpty()) "" else name(key) }
        val forms =
            e.forms.map { f ->
                val value = f.value.ifEmpty { f.reading }
                val reading = if (f.value.isEmpty()) "" else f.reading
                "${name(f.label)}: ${with(value, reading)}"
            }
        val sentences = e.sentences.map { with(it.text, it.translation) }
        val skill = skill(word.log)
        row(
            writer,
            listOf(
                e.word,
                e.reading,
                named(e.cls),
                named(e.transitivity?.key ?: ""),
                named(e.group?.key ?: ""),
                e.meanings.joinToString("\n"),
                forms.joinToString("\n"),
                sentences.joinToString("\n"),
                e.note,
                e.tags.joinToString("\n"),
                word.created.date.toString(),
                questions(word).toString(),
                // Ties to even, like Rust.
                skill?.let { "${Math.rint(it * 100).toLong()}%" } ?: "",
            ),
        )
    }
    writer.flush()
}

private fun with(text: String, more: String) = if (more.isEmpty()) text else "$text ($more)"

private fun row(out: Writer, cells: List<String>) {
    out.write(cells.joinToString(",") { "\"" + it.replace("\"", "\"\"") + "\"" })
    out.write("\r\n")
}
