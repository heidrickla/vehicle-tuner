package com.heidrickla.vehicletuner.bridge

import android.Manifest
import android.annotation.SuppressLint
import android.content.Context
import android.content.pm.PackageManager
import android.hardware.Sensor
import android.hardware.SensorEvent
import android.hardware.SensorEventListener
import android.hardware.SensorManager
import android.location.GnssStatus
import android.location.Location
import android.location.LocationListener
import android.location.LocationManager
import android.location.LocationRequest
import android.os.Build
import android.os.Handler
import android.os.HandlerThread
import android.os.SystemClock
import com.heidrickla.relayclient.Pairing
import com.heidrickla.relayclient.RelayClient
import java.util.concurrent.Executor

object AndroidClock : PhoneClock {
    override fun monoNs() = SystemClock.elapsedRealtimeNanos()
    override fun utcMs() = System.currentTimeMillis()
}

/** The run's sensor recording: its own relay session, and the phone's sensors while the adapter link is up. */
class PhoneSensorSession(context: Context, pairing: Pairing, version: String, events: SensorEvents) : SensorSession {
    private val recorder: SensorRecorder = SensorRecorder(context, version, events) { uplink.offer(it) }
    private val uplink = SensorUplink({ RelayClient(pairing, version, it) }, events, AndroidClock, { recorder.greeting() })

    override fun start() = uplink.start()

    override fun record(on: Boolean) {
        recorder.record(on)
        uplink.recording(on)
    }

    override fun refresh() = recorder.refresh()

    override fun stop() {
        recorder.shutdown()
        uplink.stop()
    }
}

/**
 * Registers the motion sensors, the barometer and GNSS on a thread of its own, batches what they
 * report and hands a chunk of lines to `sink` every half second. Each sensor that cannot run is
 * reported off with the reason, and the rest carry on. Every registration is held in
 * `registrations`, so whatever Android took is undone at the end whatever failed after it.
 */
class SensorRecorder(
    context: Context,
    private val version: String,
    private val events: SensorEvents,
    private val sink: (String) -> Unit,
) {
    private val app = context.applicationContext
    private val thread = HandlerThread("sensor-recorder").apply { start() }
    private val handler = Handler(thread.looper)
    private val executor = Executor { handler.post(it) }
    private val sensorManager = app.getSystemService(SensorManager::class.java)
    private val locationManager = app.getSystemService(LocationManager::class.java)
    private val batcher = SampleBatcher(AndroidClock)

    // Recorder thread only, except states, which the uplink reads for its greeting.
    private var recording = false
    private val registrations = Registrations()
    private var satsUsed: Int? = null
    private var lastGnssLineMs = 0L
    private var lastStatesMs = 0L
    @Volatile private var states: List<SensorState> = emptyList()

    private val motionByType = Motion.entries.associateBy { it.type }

    private val motionListener = object : SensorEventListener {
        override fun onSensorChanged(event: SensorEvent) {
            val m = motionByType[event.sensor.type] ?: return
            batcher.add(m, event.timestamp, event.values)
        }

        override fun onAccuracyChanged(sensor: Sensor, accuracy: Int) = Unit
    }

    private val fixListener = object : LocationListener {
        override fun onLocationChanged(l: Location) = batcher.line(SensorLines.fix(fixOf(l, satsUsed)))

        override fun onProviderDisabled(provider: String) = setGnss(false, "location is turned off in Android's settings")

        override fun onProviderEnabled(provider: String) = setGnss(true, null)
    }

    private val gnssListener = object : GnssStatus.Callback() {
        override fun onSatelliteStatusChanged(status: GnssStatus) {
            var used = 0
            var cn0 = 0.0
            for (i in 0 until status.satelliteCount) {
                if (status.usedInFix(i)) {
                    used++
                    cn0 += status.getCn0DbHz(i)
                }
            }
            satsUsed = used
            val now = SystemClock.elapsedRealtime()
            if (now - lastGnssLineMs < 1_000) return
            lastGnssLineMs = now
            batcher.line(SensorLines.gnss(status.satelliteCount, used, if (used > 0) cn0 / used else null, AndroidClock.monoNs(), AndroidClock.utcMs()))
        }
    }

    private val location: LocationPort? = locationManager?.let { lm ->
        object : LocationPort {
            // Both registrations are taken only after blocked() has found the permission granted.
            @SuppressLint("MissingPermission")
            override fun requestFixes() {
                val request = LocationRequest.Builder(0).setQuality(LocationRequest.QUALITY_HIGH_ACCURACY).setMinUpdateIntervalMillis(0).build()
                lm.requestLocationUpdates(LocationManager.GPS_PROVIDER, request, executor, fixListener)
            }

            override fun removeFixes() = lm.removeUpdates(fixListener)

            @SuppressLint("MissingPermission")
            override fun registerStatus() = lm.registerGnssStatusCallback(executor, gnssListener)

            override fun unregisterStatus() = lm.unregisterGnssStatusCallback(gnssListener)
        }
    }
    private val gnss = location?.let(::gnssRegistrations).orEmpty()

    private val tick = object : Runnable {
        override fun run() {
            if (!recording) return
            val now = SystemClock.elapsedRealtime()
            // The sensors line again every 10 s, for a desktop that attaches late.
            if (now - lastStatesMs >= STATES_EVERY_MS) statesLine()
            flush()
            handler.postDelayed(this, FLUSH_MS)
        }
    }

    fun record(on: Boolean) {
        handler.post { if (on) begin() else end() }
    }

    /** Permissions may have changed: GNSS starts or stops to match. */
    fun refresh() {
        handler.post { if (recording) startGnss() }
    }

    fun shutdown() {
        handler.post { end() }
        thread.quitSafely()
    }

    /** The start line and the current sensors line, for each new session; on the uplink's thread. */
    fun greeting(): String = SensorLines.start(version, "${Build.MANUFACTURER} ${Build.MODEL}", AndroidClock.monoNs(), AndroidClock.utcMs()) +
        SensorLines.sensors(states, AndroidClock.monoNs(), AndroidClock.utcMs())

    private fun begin() {
        if (recording) return
        recording = true
        val sm = sensorManager
        val motion = Motion.entries.map { m ->
            val sensor = sm?.getDefaultSensor(m.type)
            if (sm == null || sensor == null) return@map SensorState(m.id, on = false, why = SensorState.NOT_PRESENT)
            // The hub may hold samples up to 100 ms; each keeps its own timestamp.
            val listening = Registration(
                m.id,
                { sm.registerListener(motionListener, sensor, m.periodUs, REPORT_LATENCY_US, handler) },
                { sm.unregisterListener(motionListener, sensor) },
            )
            when (val why = registrations.take(listOf(listening))) {
                null -> SensorState(m.id, on = true, hz = m.hz, name = sensor.name, vendor = sensor.vendor)
                else -> SensorState(m.id, on = false, why = why)
            }
        }
        states = motion + gnssStates(false, "starting")
        startGnss()
        handler.post(tick)
    }

    private fun end() {
        if (!recording) return
        recording = false
        registrations.releaseAll()
        handler.removeCallbacks(tick)
        flush()
        events.sensorStates(states, false)
    }

    private fun startGnss() {
        val lm = locationManager
        val precise = granted(Manifest.permission.ACCESS_FINE_LOCATION)
        val why = Gnss.blocked(precise, granted(Manifest.permission.ACCESS_COARSE_LOCATION), lm?.isProviderEnabled(LocationManager.GPS_PROVIDER) == true)
        if (why != null || gnss.isEmpty()) {
            stopGnss()
            return setGnss(false, why ?: SensorState.NOT_PRESENT)
        }
        if (gnss.all { registrations.holds(it.id) }) return
        val refused = registrations.take(gnss)
        setGnss(refused == null, refused)
    }

    private fun stopGnss() = gnss.forEach { registrations.release(it.id) }

    private fun setGnss(on: Boolean, why: String?) {
        states = states.filter { it.id != Gnss.FIX && it.id != Gnss.STATUS } + gnssStates(on, why)
        if (recording) statesLine()
    }

    private fun gnssStates(on: Boolean, why: String?) = listOf(
        SensorState(Gnss.FIX, on = on, why = why),
        SensorState(Gnss.STATUS, on = on, why = why),
    )

    private fun statesLine() {
        lastStatesMs = SystemClock.elapsedRealtime()
        batcher.line(SensorLines.sensors(states, AndroidClock.monoNs(), AndroidClock.utcMs()))
        events.sensorStates(states, recording)
    }

    private fun flush() {
        val text = batcher.drain()
        if (text.isNotEmpty()) sink(text)
    }

    private fun granted(permission: String) = app.checkSelfPermission(permission) == PackageManager.PERMISSION_GRANTED

    companion object {
        const val FLUSH_MS = 500L
        const val STATES_EVERY_MS = 10_000L
        const val REPORT_LATENCY_US = 100_000

        fun fixOf(l: Location, sats: Int?) = FixSample(
            monoNs = l.elapsedRealtimeNanos,
            utcMs = l.time,
            lat = l.latitude,
            lon = l.longitude,
            accM = if (l.hasAccuracy()) l.accuracy.toDouble() else null,
            altM = if (l.hasAltitude()) l.altitude else null,
            vaccM = if (l.hasVerticalAccuracy()) l.verticalAccuracyMeters.toDouble() else null,
            speedMps = if (l.hasSpeed()) l.speed.toDouble() else null,
            speedAccMps = if (l.hasSpeedAccuracy()) l.speedAccuracyMetersPerSecond.toDouble() else null,
            bearingDeg = if (l.hasBearing()) l.bearing.toDouble() else null,
            bearingAccDeg = if (l.hasBearingAccuracy()) l.bearingAccuracyDegrees.toDouble() else null,
            sats = sats,
        )
    }
}
