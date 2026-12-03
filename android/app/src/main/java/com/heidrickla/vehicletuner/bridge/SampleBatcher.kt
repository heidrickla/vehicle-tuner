package com.heidrickla.vehicletuner.bridge

/** The phone's two clocks read together: elapsedRealtimeNanos, the base of sensor and fix times, and UTC. */
interface PhoneClock {
    fun monoNs(): Long
    fun utcMs(): Long
}

/**
 * Collects samples between flushes and writes them as stream lines, one batch line per sensor,
 * so the relay gets a few lines a second, not one per sample. Not thread-safe: the recorder
 * calls it on its own thread only.
 */
class SampleBatcher(private val clock: PhoneClock, private val maxPerBatch: Int = 256) {
    private class Buffer(val motion: Motion, val width: Int, cap: Int) {
        val times = LongArray(cap)
        val values = FloatArray(cap * width)
        var count = 0
    }

    private val buffers = HashMap<Motion, Buffer>()
    private val ready = StringBuilder()

    /** A sample whose time is on the monotonic clock (SensorEvent.timestamp). */
    fun add(motion: Motion, timeNs: Long, values: FloatArray) {
        val width = if (motion == Motion.Pressure) 1 else 3
        val b = buffers.getOrPut(motion) { Buffer(motion, width, maxPerBatch) }
        for (k in 0 until width) b.values[b.count * width + k] = values.getOrElse(k) { Float.NaN }
        b.times[b.count] = timeNs
        b.count++
        // A full buffer becomes a line at once, so a late flush loses nothing.
        if (b.count == maxPerBatch) close(b)
    }

    /** A line already written, such as a fix, sent with the next flush. */
    fun line(text: String) {
        ready.append(text)
    }

    /** Everything collected since the last drain, as stream lines; empty when nothing came. */
    fun drain(): String {
        for (b in buffers.values) if (b.count > 0) close(b)
        return ready.toString().also { ready.setLength(0) }
    }

    private fun close(b: Buffer) {
        // The first sample's UTC, from the two clocks read together now.
        val monoNow = clock.monoNs()
        val utcNow = clock.utcMs()
        val utcFirst = utcNow - (monoNow - b.times[0]) / 1_000_000
        ready.append(SensorLines.batch(b.motion.id, b.motion.decimals, b.times, b.values, b.width, b.count, utcFirst))
        b.count = 0
    }
}
