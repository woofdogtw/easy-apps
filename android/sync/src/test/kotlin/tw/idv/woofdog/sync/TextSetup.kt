package tw.idv.woofdog.sync

import java.io.File

/** Files that only say how many entries they have and when they were changed. */
internal object TextFormat : Format {
    override val version = 2L

    override fun inspect(file: File): Stamp? {
        val (count, lastModify) = read(file) ?: return null
        return Stamp(version, lastModify, count.toLong())
    }

    override fun copy(from: File, to: File) {
        from.copyTo(to, overwrite = true)
    }

    override fun stamp(file: File, lastModify: Long) {
        val (count, _) = read(file) ?: error("not a text file")
        write(file, count, lastModify)
    }

    fun read(file: File): Pair<Int, Long>? {
        val words = file.useLines { it.firstOrNull() }?.split(' ') ?: return null
        val count = words.getOrNull(0)?.toIntOrNull() ?: return null
        val lastModify = words.getOrNull(1)?.toLongOrNull() ?: return null
        return count to lastModify
    }

    /** Longer with more entries, as databases are. */
    fun write(file: File, count: Int, lastModify: Long) {
        file.writeText("$count $lastModify\n" + "entry\n".repeat(count * 20))
    }
}

internal class TextSetup : Setup(TextFormat) {
    init {
        start()
    }

    override fun write(file: File, count: Int, lastModify: Long) =
        TextFormat.write(file, count, lastModify)

    override fun blank(file: File) = TextFormat.write(file, 0, System.currentTimeMillis() / 1000)

    override fun content(file: File) = TextFormat.read(file)!!
}

internal fun content(file: File) = TextFormat.read(file)!!
