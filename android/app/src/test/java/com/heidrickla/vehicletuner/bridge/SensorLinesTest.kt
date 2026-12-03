package com.heidrickla.vehicletuner.bridge

import org.junit.Assert.assertEquals
import org.junit.Test
import java.io.File

class SensorLinesTest {
    private val t0 = 1_793_275_232_000L

    /** The Rust reader's test parses this same file, so the two ends cannot drift apart. */
    @Test
    fun the_encoder_writes_the_shared_fixture_exactly() {
        val fixture = File("../../crates/vt-log/tests/fixtures/phone-sensors.jsonl").readText().replace("\r\n", "\n")
        val lines = listOf(
            SensorLines.start("0.2.0", "Google Pixel 11 Pro XL", 1_000_000_000, t0),
            SensorLines.sensors(
                listOf(
                    SensorState("accel", on = true, hz = 100, name = "LSM6DSV Accelerometer", vendor = "STMicro"),
                    SensorState("gps", on = false, why = "location permission refused"),
                ),
                1_000_000_000,
                t0,
            ),
            SensorLines.batch("accel", 3, longArrayOf(1_000_000_000, 1_010_012_000), floatArrayOf(0.1234f, 9.80665f, -0.0004f, 0.125f, 9.8f, 0f), 3, 2, t0),
            SensorLines.batch("pressure", 3, longArrayOf(1_000_000_000), floatArrayOf(985.4321f), 1, 1, t0),
            SensorLines.fix(
                FixSample(1_500_000_000, t0 + 400, 38.9012345, -94.6054321, accM = 3.8, altM = 287.25, speedMps = 28.5, speedAccMps = 0.25, bearingDeg = 271.5, sats = 21),
            ),
            SensorLines.gnss(34, 21, 31.46, 1_600_000_000, t0 + 500),
            SensorLines.dropped(7, 1_700_000_000, t0 + 600),
        )
        assertEquals(fixture, lines.joinToString(""))
    }

    @Test
    fun numbers_are_rounded_trimmed_and_never_invalid_json() {
        fun f(v: Double, d: Int) = StringBuilder().also { SensorLines.fixed(it, v, d) }.toString()
        assertEquals("1.5", f(1.5, 3))
        assertEquals("-0.001", f(-0.0012, 3))
        assertEquals("0", f(-0.0004, 3))
        assertEquals("10", f(9.9999, 3))
        assertEquals("0.05", f(0.05, 3))
        assertEquals("-94.6054321", f(-94.6054321, 7))
        assertEquals("null", f(Double.NaN, 3))
        assertEquals("null", f(Double.POSITIVE_INFINITY, 3))
    }

    @Test
    fun names_cannot_break_a_line() {
        val line = SensorLines.start("0.2\"x\n", "Pixél\\", 1, 2)
        assertEquals("{\"type\":\"start\",\"format\":\"vt-phone-sensors\",\"version\":1,\"app\":\"0.2\\\"x?\",\"model\":\"Pix?l\\\\\",\"mono_ns\":1,\"utc_ms\":2}\n", line)
        assertEquals(1, line.count { it == '\n' })
    }

    @Test
    fun a_fix_leaves_out_what_it_lacks() {
        assertEquals(
            "{\"type\":\"fix\",\"mono_ns\":1,\"utc_ms\":2,\"lat\":1,\"lon\":-2}\n",
            SensorLines.fix(FixSample(1, 2, 1.0, -2.0, speedMps = Double.NaN)),
        )
    }
}
