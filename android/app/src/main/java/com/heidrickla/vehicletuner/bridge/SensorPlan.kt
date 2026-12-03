package com.heidrickla.vehicletuner.bridge

/**
 * The phone sensors recorded beside the vehicle's data, and why each is there. Ids, units and
 * rates are part of the vt-phone-sensors stream format (docs/core.md). Type numbers are
 * android.hardware.Sensor's TYPE_ constants, kept as numbers so this runs in JVM tests.
 */
enum class Motion(val id: String, val type: Int, val hz: Int, val decimals: Int, val why: String) {
    Accel("accel", 1, 100, 3, "Acceleration in m/s2, for launch, braking and the torque dip at each shift."),
    Gyro("gyro", 4, 100, 4, "Rotation in rad/s: body pitch under launch and braking on the lifted truck, and turns to leave out of straight-line runs."),
    LinearAccel("linear_accel", 10, 50, 3, "Acceleration with gravity removed by Android, in m/s2, read directly as the truck's acceleration on a tilted mount."),
    Gravity("gravity", 9, 10, 3, "Gravity's direction in m/s2: how the phone sits in its mount, and road grade."),
    Pressure("pressure", 6, 10, 3, "Air pressure in hPa: the reference for boost (MAP less ambient) beside the PCM's own barometer PID, and climbs and descents."),
    ;

    val periodUs: Int get() = 1_000_000 / hz
}

/** The GNSS sensors, which need the precise location permission. */
object Gnss {
    const val FIX = "gps"
    const val STATUS = "gnss"
    const val FIX_WHY = "GNSS fixes at the fastest rate: ground speed with its accuracy for the speedometer and tire size, position, altitude and bearing."
    const val STATUS_WHY = "Satellites in view and used and their signal strength: how far to trust each fix."

    /** Why the GNSS sensors are off, or null when they can run. */
    fun blocked(precise: Boolean, approximate: Boolean, providerOn: Boolean): String? = when {
        precise && providerOn -> null
        precise -> "location is turned off in Android's settings"
        approximate -> "only approximate location is allowed; GNSS needs precise location"
        else -> "location permission refused"
    }
}

/** One sensor's state as the stream and the screen report it. */
data class SensorState(
    val id: String,
    val on: Boolean,
    val hz: Int? = null,
    val name: String? = null,
    val vendor: String? = null,
    val why: String? = null,
) {
    val label: String get() = if (on) "on" + (hz?.let { ", $it Hz" } ?: "") else "off: ${why ?: "unknown"}"

    companion object {
        const val NOT_PRESENT = "not on this phone"
        const val NOT_STARTED = "Android would not start it"
    }
}
