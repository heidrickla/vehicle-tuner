package com.heidrickla.vehicletuner.bridge

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class SampleBatcherTest {
    private class Clock(var mono: Long, var utc: Long) : PhoneClock {
        override fun monoNs() = mono
        override fun utcMs() = utc
    }

    @Test
    fun a_drain_gives_one_line_per_sensor_with_the_first_samples_utc() {
        val clock = Clock(2_000_000_000, 1_000_000)
        val b = SampleBatcher(clock)
        b.add(Motion.Accel, 1_500_000_000, floatArrayOf(1f, 2f, 3f))
        b.add(Motion.Accel, 1_510_000_000, floatArrayOf(1f, 2f, 4f))
        b.add(Motion.Pressure, 1_900_000_000, floatArrayOf(990f))
        b.line("{\"type\":\"gnss\"}\n")
        val text = b.drain()
        val lines = text.trimEnd('\n').split('\n')
        assertEquals(3, lines.size)
        assertTrue(lines.any { it == "{\"type\":\"gnss\"}" })
        // 500 ms before the clocks were read: UTC 1_000_000 - 500.
        assertTrue(text, text.contains("{\"type\":\"batch\",\"id\":\"accel\",\"mono_ns\":1500000000,\"utc_ms\":999500,\"samples\":[[0,1,2,3],[10000,1,2,4]]}"))
        assertTrue(text, text.contains("{\"type\":\"batch\",\"id\":\"pressure\",\"mono_ns\":1900000000,\"utc_ms\":999900,\"samples\":[[0,990]]}"))
        assertEquals("", b.drain())
    }

    @Test
    fun a_full_buffer_becomes_a_line_at_once_and_nothing_is_lost() {
        val b = SampleBatcher(Clock(0, 0), maxPerBatch = 4)
        repeat(10) { b.add(Motion.Gyro, it * 10_000_000L, floatArrayOf(it.toFloat(), 0f, 0f)) }
        val lines = b.drain().trimEnd('\n').split('\n')
        assertEquals(3, lines.size)
        val samples = lines.sumOf { Regex("""\[\d+,""").findAll(it).count() }
        assertEquals(10, samples)
    }
}
