package tw.idv.woofdog.sync

import java.util.concurrent.locks.ReentrantLock
import kotlin.concurrent.withLock

/**
 * Lets the user think about cancelling without losing the work, and keeps files from being replaced
 * meanwhile. Every step passes this gate before it starts.
 */
class Gate {
    private val lock = ReentrantLock()
    private val opened = lock.newCondition()
    private var paused = false
    private var committed = false

    /**
     * No further step starts until [resume]. Returns false when it is too late, because files are
     * being replaced.
     */
    fun pause(): Boolean = lock.withLock {
        paused = !committed
        paused
    }

    fun resume() = lock.withLock {
        paused = false
        opened.signalAll()
    }

    /** Throws [InterruptedException] when the synchronization is cancelled meanwhile. */
    fun pass() = enter(false)

    /** From here on, [pause] fails. */
    fun commit() = enter(true)

    private fun enter(commit: Boolean) = lock.withLock {
        while (paused) opened.await()
        committed = committed || commit
    }
}
