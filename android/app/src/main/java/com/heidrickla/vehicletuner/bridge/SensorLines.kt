package com.heidrickla.vehicletuner.bridge

/** One GNSS fix as the stream carries it; absent values are left out of the line. */
data class FixSample(
    val monoNs: Long,
    val utcMs: Long,
    val lat: Double,
    val lon: Double,
    val accM: Double? = null,
    val altM: Double? = null,
    val vaccM: Double? = null,
    val speedMps: Double? = null,
    val speedAccMps: Double? = null,
    val bearingDeg: Double? = null,
    val bearingAccDeg: Double? = null,
    val sats: Int? = null,
)

/**
 * Writes the lines of the vt-phone-sensors stream, format version 1 (docs/core.md): one JSON
 * object per line, each with the phone's monotonic time (mono_ns) and its UTC (utc_ms) for the
 * same instant. Written by hand: every key is fixed and every value a number or a plain name.
 */
object SensorLines {
    const val FORMAT = "vt-phone-sensors"
    const val VERSION = 1

    fun start(app: String, model: String, monoNs: Long, utcMs: Long): String =
        "{\"type\":\"start\",\"format\":\"$FORMAT\",\"version\":$VERSION,\"app\":${str(app)},\"model\":${str(model)},\"mono_ns\":$monoNs,\"utc_ms\":$utcMs}\n"

    fun sensors(states: List<SensorState>, monoNs: Long, utcMs: Long): String = buildString {
        append("{\"type\":\"sensors\",\"mono_ns\":").append(monoNs).append(",\"utc_ms\":").append(utcMs).append(",\"sensors\":[")
        states.forEachIndexed { i, s ->
            if (i > 0) append(',')
            append("{\"id\":").append(str(s.id)).append(",\"state\":\"").append(if (s.on) "on" else "off").append('"')
            s.hz?.let { append(",\"hz\":").append(it) }
            s.name?.let { append(",\"name\":").append(str(it)) }
            s.vendor?.let { append(",\"vendor\":").append(str(it)) }
            s.why?.let { append(",\"why\":").append(str(it)) }
            append('}')
        }
        append("]}\n")
    }

    /**
     * Samples of one sensor: times are microseconds after the first sample, whose own times are
     * mono_ns and utc_ms. values holds `width` numbers per sample.
     */
    fun batch(id: String, decimals: Int, timesNs: LongArray, values: FloatArray, width: Int, count: Int, utcOfFirstMs: Long): String =
        buildString(32 + count * 8 * (width + 1)) {
            val first = timesNs[0]
            append("{\"type\":\"batch\",\"id\":").append(str(id)).append(",\"mono_ns\":").append(first)
            append(",\"utc_ms\":").append(utcOfFirstMs).append(",\"samples\":[")
            for (i in 0 until count) {
                if (i > 0) append(',')
                append('[').append((timesNs[i] - first) / 1000)
                for (k in 0 until width) {
                    append(',')
                    fixed(this, values[i * width + k].toDouble(), decimals)
                }
                append(']')
            }
            append("]}\n")
        }

    fun fix(f: FixSample): String = buildString {
        append("{\"type\":\"fix\",\"mono_ns\":").append(f.monoNs).append(",\"utc_ms\":").append(f.utcMs)
        append(",\"lat\":"); fixed(this, f.lat, 7)
        append(",\"lon\":"); fixed(this, f.lon, 7)
        optional("acc_m", f.accM, 2)
        optional("alt_m", f.altM, 2)
        optional("vacc_m", f.vaccM, 2)
        optional("speed_mps", f.speedMps, 3)
        optional("speed_acc_mps", f.speedAccMps, 3)
        optional("bearing_deg", f.bearingDeg, 2)
        optional("bearing_acc_deg", f.bearingAccDeg, 2)
        f.sats?.let { append(",\"sats\":").append(it) }
        append("}\n")
    }

    fun gnss(inView: Int, used: Int, cn0Used: Double?, monoNs: Long, utcMs: Long): String = buildString {
        append("{\"type\":\"gnss\",\"mono_ns\":").append(monoNs).append(",\"utc_ms\":").append(utcMs)
        append(",\"in_view\":").append(inView).append(",\"used\":").append(used)
        optional("cn0_used", cn0Used, 1)
        append("}\n")
    }

    fun dropped(lines: Long, monoNs: Long, utcMs: Long): String =
        "{\"type\":\"dropped\",\"mono_ns\":$monoNs,\"utc_ms\":$utcMs,\"lines\":$lines}\n"

    private fun StringBuilder.optional(key: String, v: Double?, decimals: Int) {
        if (v == null || !v.isFinite()) return
        append(",\"").append(key).append("\":")
        fixed(this, v, decimals)
    }

    /** A number rounded to at most `decimals` places, trailing zeros dropped; null when not finite. */
    fun fixed(sb: StringBuilder, v: Double, decimals: Int) {
        if (!v.isFinite()) {
            sb.append("null")
            return
        }
        var scale = 1L
        repeat(decimals) { scale *= 10 }
        val n = Math.round(v * scale)
        val whole = Math.abs(n) / scale
        var frac = Math.abs(n) % scale
        if (n < 0) sb.append('-')
        sb.append(whole)
        if (frac == 0L) return
        var digits = decimals
        while (frac % 10 == 0L) {
            frac /= 10
            digits--
        }
        sb.append('.')
        val text = frac.toString()
        repeat(digits - text.length) { sb.append('0') }
        sb.append(text)
    }

    /** A JSON string of printable ASCII; anything else becomes '?', so a device name cannot break a line. */
    private fun str(s: String): String = buildString(s.length + 2) {
        append('"')
        for (c in s) {
            when {
                c == '"' || c == '\\' -> append('\\').append(c)
                c in ' '..'~' -> append(c)
                else -> append('?')
            }
        }
        append('"')
    }
}
