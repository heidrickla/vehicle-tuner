package com.heidrickla.vehicletuner.bridge

import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.update
import java.time.LocalTime
import java.time.format.DateTimeFormatter

enum class LinkState(val label: String) {
    Idle("not connected"),
    Connecting("connecting"),
    Up("connected"),
    Lost("lost"),
    Failed("failed"),
}

enum class RelayState(val label: String) {
    Off("off"),
    NotPaired("not paired"),
    Dialling("dialling"),
    Open("open"),
    Retrying("retrying"),
}

data class BridgeState(
    /** The service is up: the relay link runs and the adapter link is kept or retried. */
    val running: Boolean = false,
    val link: LinkState = LinkState.Idle,
    val linkDetail: String = "",
    val device: String? = null,
    val relay: RelayState = RelayState.Off,
    val relayDetail: String = "",
    val session: String? = null,
    val toDevice: Long = 0,
    val toRelay: Long = 0,
    val discarded: Long = 0,
    /** The sensor session's name, or null without a sensor pairing. */
    val sensorName: String? = null,
    val sensorRelay: RelayState = RelayState.Off,
    val sensorRelayDetail: String = "",
    val sensorsRecording: Boolean = false,
    val sensors: List<SensorState> = emptyList(),
    val sensorLinesSent: Long = 0,
    val sensorLinesDropped: Long = 0,
    val log: List<String> = emptyList(),
) {
    val adapterBusy: Boolean get() = link == LinkState.Connecting || link == LinkState.Up
}

/** The one place the service writes and the screen reads; it outlives both so the last outcome stays visible. */
object BridgeStatus : BridgeEvents {
    private const val LOG_LINES = 40
    private val clock = DateTimeFormatter.ofPattern("HH:mm:ss")
    private val flow = MutableStateFlow(BridgeState())
    val state: StateFlow<BridgeState> = flow

    fun log(line: String) = flow.update { it.withLog(line) }

    /** relay is null when the app is not paired with one, sensors when it has no sensor pairing. */
    fun started(relay: String?, sensors: String?) = flow.update {
        val s = BridgeState(
            running = true,
            sensorName = sensors,
            sensorRelay = if (sensors == null) RelayState.NotPaired else RelayState.Dialling,
            log = it.log,
        )
        if (relay == null) {
            s.copy(relay = RelayState.NotPaired).withLog("Started; not paired with a relay, so nothing is relayed")
        } else {
            s.copy(relay = RelayState.Dialling, relayDetail = relay).withLog("Started; dialling the relay at $relay")
        }
    }

    fun connecting(device: String) = flow.update {
        it.copy(link = LinkState.Connecting, linkDetail = "", device = device).withLog("Connecting to $device")
    }

    fun linkUp(device: String) = flow.update {
        it.copy(link = LinkState.Up, linkDetail = "", device = device).withLog("Bluetooth connected to $device")
    }

    /** The adapter could not be reached or was lost; the service tries again after retryInMs. */
    fun adapterRetry(reason: String, retryInMs: Long) = flow.update {
        val retry = "retry in ${(retryInMs + 999) / 1000} s"
        it.copy(link = LinkState.Lost, linkDetail = "$reason; $retry").withLog("$reason; $retry")
    }

    fun failed(reason: String) = flow.update {
        it.copy(link = LinkState.Failed, linkDetail = reason).withLog(reason)
    }

    override fun relayOpened(session: String?) = flow.update {
        it.copy(relay = RelayState.Open, relayDetail = "", session = session).withLog("Relay session ${session ?: "?"} open")
    }

    override fun relayClosed(reason: String, retryInMs: Long) = flow.update {
        val retry = "retry in ${(retryInMs + 999) / 1000} s"
        it.copy(relay = RelayState.Retrying, relayDetail = "$reason; $retry", session = null)
            .withLog("Relay: $reason; $retry")
    }

    override fun ignored(what: String) = flow.update { it.withLog("Ignored $what") }

    override fun traffic(toDevice: Long, toRelay: Long, discarded: Long) = flow.update {
        it.copy(toDevice = toDevice, toRelay = toRelay, discarded = discarded)
    }

    override fun adapterLost(cause: String) = flow.update {
        it.copy(link = LinkState.Lost, linkDetail = cause).withLog("$cause; the relay session stays")
    }

    override fun ended(cause: String?) = flow.update {
        it.copy(
            running = false, link = LinkState.Idle, linkDetail = "", relay = RelayState.Off, relayDetail = "", session = null,
            sensorRelay = RelayState.Off, sensorRelayDetail = "", sensorsRecording = false,
        ).withLog(cause ?: "Stopped")
    }

    fun sensorRelayOpened(session: String?) = flow.update {
        it.copy(sensorRelay = RelayState.Open, sensorRelayDetail = "").withLog("Sensor session ${session ?: "?"} open")
    }

    fun sensorRelayClosed(reason: String, retryInMs: Long) = flow.update {
        val retry = "retry in ${(retryInMs + 999) / 1000} s"
        it.copy(sensorRelay = RelayState.Retrying, sensorRelayDetail = "$reason; $retry").withLog("Sensor session: $reason; $retry")
    }

    fun sensorTraffic(sent: Long, dropped: Long) = flow.update { it.copy(sensorLinesSent = sent, sensorLinesDropped = dropped) }

    /** Logs only what changed, so the 10 s repeat of the same states stays out of the log. */
    fun sensorStates(states: List<SensorState>, recording: Boolean) = flow.update {
        var s = it.copy(sensors = states, sensorsRecording = recording)
        if (recording != it.sensorsRecording) s = s.withLog(if (recording) "Recording the phone's sensors" else "Sensors stopped with the adapter link")
        for (st in states) {
            if (it.sensors.none { old -> old.id == st.id && old.on == st.on && old.why == st.why }) s = s.withLog("Sensor ${st.id}: ${st.label}")
        }
        s
    }

    private fun BridgeState.withLog(line: String) =
        copy(log = (log + "${LocalTime.now().format(clock)}  $line").takeLast(LOG_LINES))
}
