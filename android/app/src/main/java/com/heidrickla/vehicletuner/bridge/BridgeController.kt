package com.heidrickla.vehicletuner.bridge

import com.heidrickla.relayclient.Pairing
import com.heidrickla.relayclient.RelayHandler
import com.heidrickla.relayclient.RelayLink
import java.io.Closeable
import java.io.IOException
import java.util.concurrent.CountDownLatch
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.TimeUnit

/** One attempt to reach the adapter. */
sealed interface Attempt {
    class Connected(val endpoint: Endpoint) : Attempt
    class NotConnected(val reason: String) : Attempt
}

/** What a dial may tell the run it dials for. */
interface DialScope {
    fun connecting(name: String)

    /** Holds the socket being connected so a stop can close it; false, and it is closed, once the run has stopped. */
    fun hold(socket: Closeable): Boolean

    fun release(socket: Closeable)
}

/** What the controller needs from Android. */
interface BridgeHost {
    /** Runs block on the owner thread, after everything posted before it. */
    fun post(block: () -> Unit)

    /** Keeps the CPU awake and Wi-Fi at low latency, or lets both go. On the owner thread. */
    fun wakeLock(hold: Boolean)

    /** On the owner thread: the service leaves the foreground and stops, unless a later start has arrived. */
    fun leave(startId: Int)

    fun relay(pairing: Pairing?, handler: RelayHandler): RelayLink

    /** Runs block on a thread of its own. */
    fun background(name: String, block: () -> Unit)

    /** One connection attempt to the adapter, on the run's adapter thread. */
    fun dial(address: String, scope: DialScope): Attempt

    /** The run's sensor recording, for a sensor pairing; NoSensors without one. */
    fun sensors(pairing: Pairing?, events: SensorEvents): SensorSession
}

/** The phone's sensors for one run. Every call is on the owner thread and returns at once. */
interface SensorSession {
    /** Opens the sensor stream's relay session, kept until stop(). */
    fun start()

    /** Records while on; the run turns it on while the adapter link is up. */
    fun record(on: Boolean)

    /** Permissions may have changed. */
    fun refresh()

    fun stop()
}

/** No sensor pairing: nothing is recorded, as nothing could reach the desktop. */
object NoSensors : SensorSession {
    override fun start() = Unit
    override fun record(on: Boolean) = Unit
    override fun refresh() = Unit
    override fun stop() = Unit
}

/**
 * The service's state, changed only on the owner thread. Each start that opens a relay link makes
 * a run: its bridge, its adapter retry thread and its stop signal. A replaced or stopped run is
 * retired whole, and anything it reports afterwards is ignored, so it can change nothing of the next.
 */
class BridgeController(
    private val host: BridgeHost,
    private val retryMinMs: Long = 5_000,
    private val retryMaxMs: Long = 60_000,
) {
    private var current: Run? = null
    private var destroyed = false
    @Volatile private var address: String? = null

    /**
     * Starts a run, or a new one when a pairing changed; then keeps the adapter at address joined.
     * print stands for both pairings. Owner thread.
     */
    fun start(pairing: Pairing?, sensorPairing: Pairing?, print: String?, chosen: String?, adapterAllowed: Boolean) {
        if (destroyed) return
        if (chosen != null) address = chosen
        var r = current
        if (r != null && r.print != print) {
            // A new pairing (a QR scan) takes a new relay link; the service carries on.
            retire()
            BridgeStatus.log("Relay pairing changed; starting a new relay link")
            r = null
        }
        if (r == null) {
            r = Run(pairing, sensorPairing, print)
            current = r
            BridgeStatus.started(pairing?.relayLabel, sensorPairing?.name)
            r.bridge.start()
            r.sensors.start()
        } else {
            r.sensors.refresh()
        }
        if (address == null) return BridgeStatus.log("No adapter chosen; the relay session runs without one")
        if (!adapterAllowed) return BridgeStatus.failed("Bluetooth permission is not granted")
        r.keepAdapter()
    }

    /** Ends the run and the service; cause is null for a requested stop. Owner thread. */
    fun stop(startId: Int, cause: String? = null) {
        val had = retire()
        if (had || cause != null) BridgeStatus.ended(cause)
        host.leave(startId)
    }

    /** The service is going away: nothing may hold the wake lock or start again. Owner thread. */
    fun destroy() {
        if (retire()) BridgeStatus.ended(null)
        destroyed = true
        host.wakeLock(false)
    }

    private fun retire(): Boolean {
        val r = current ?: return false
        current = null
        r.retire()
        updateWakeLock()
        return true
    }

    /**
     * As in console-bridge: the CPU stays awake only while the adapter link is up and a relay
     * session is open to carry it, the adapter's or the sensors'.
     */
    private fun updateWakeLock() {
        val r = current
        host.wakeLock(!destroyed && r != null && (r.relayOpen || r.sensorRelayOpen) && r.bridge.hasAdapter)
    }

    private inner class Run(pairing: Pairing?, sensorPairing: Pairing?, val print: String?) : BridgeEvents, DialScope, SensorEvents {
        private val stopping = CountDownLatch(1)
        private val lost = LinkedBlockingQueue<String>()
        private var connecting: Closeable? = null // guarded by this
        private var worker: Thread? = null // owner thread

        /** Owner thread only. */
        var relayOpen = false
        var sensorRelayOpen = false
        private var recordingSensors = false

        val bridge = Bridge(this) { host.relay(pairing, it) }
        val sensors: SensorSession = host.sensors(sensorPairing, this)

        /** Runs block on the owner thread if this run is still the current one. */
        private fun owner(block: () -> Unit) = host.post { if (this === current) block() }

        fun keepAdapter() {
            if (worker == null) worker = Thread({ adapterLoop() }, "bridge-adapter").apply { isDaemon = true; start() }
        }

        /**
         * Stops the run. Forwarding ends and the adapter link is let go before this returns, so the
         * next run starts clear of it; the rest of the bridge's stop writes to the relay socket, so it
         * runs off the owner thread.
         */
        fun retire() {
            stopping.countDown()
            sensors.stop()
            synchronized(this) { connecting.also { connecting = null } }?.let { closeQuietly(it) }
            bridge.beginStop()
            host.background("bridge-retire") { bridge.stop() }
        }

        /** Connects, waits for the link to end, and tries again with backoff until the run stops. */
        private fun adapterLoop() {
            var backoff = retryMinMs
            while (stopping.count > 0) {
                val target = address ?: return
                val reason = when (val a = host.dial(target, this)) {
                    is Attempt.Connected -> {
                        // Refused only once the run has stopped.
                        if (!bridge.attach(a.endpoint)) return
                        owner {
                            BridgeStatus.linkUp(a.endpoint.name)
                            record(true)
                            updateWakeLock()
                        }
                        backoff = retryMinMs
                        waitForLoss() ?: return
                    }
                    is Attempt.NotConnected -> a.reason
                }
                if (stopping.count == 0L) return
                val wait = backoff
                owner { BridgeStatus.adapterRetry(reason, wait) }
                if (stopping.await(backoff, TimeUnit.MILLISECONDS)) return
                backoff = (backoff * 2).coerceAtMost(retryMaxMs)
            }
        }

        /** The cause the bridge reported when the adapter link ended, or null once the run stops. */
        private fun waitForLoss(): String? {
            while (stopping.count > 0) {
                lost.poll(1, TimeUnit.SECONDS)?.let { return it }
            }
            return null
        }

        // DialScope, on the adapter thread.
        override fun connecting(name: String) = owner { BridgeStatus.connecting(name) }

        override fun hold(socket: Closeable): Boolean {
            val held = synchronized(this) {
                if (stopping.count == 0L) false else true.also { connecting = socket }
            }
            if (!held) closeQuietly(socket)
            return held
        }

        override fun release(socket: Closeable) {
            synchronized(this) { if (connecting === socket) connecting = null }
        }

        // BridgeEvents, on the bridge's and the relay link's threads.
        override fun relayOpened(session: String?) = owner {
            BridgeStatus.relayOpened(session)
            relayOpen = true
            updateWakeLock()
        }

        override fun relayClosed(reason: String, retryInMs: Long) = owner {
            BridgeStatus.relayClosed(reason, retryInMs)
            relayOpen = false
            updateWakeLock()
        }

        override fun ignored(what: String) = owner { BridgeStatus.ignored(what) }

        override fun traffic(toDevice: Long, toRelay: Long, discarded: Long) =
            owner { BridgeStatus.traffic(toDevice, toRelay, discarded) }

        override fun adapterLost(cause: String) {
            lost.put(cause)
            owner {
                BridgeStatus.adapterLost(cause)
                record(false)
                updateWakeLock()
            }
        }

        /** The sensors record while the adapter link is up: that is when the vehicle is on. Owner thread. */
        private fun record(on: Boolean) {
            if (recordingSensors == on) return
            recordingSensors = on
            sensors.record(on)
        }

        // SensorEvents, on the sensor session's threads.
        override fun sensorRelayOpened(session: String?) = owner {
            BridgeStatus.sensorRelayOpened(session)
            sensorRelayOpen = true
            updateWakeLock()
        }

        override fun sensorRelayClosed(reason: String, retryInMs: Long) = owner {
            BridgeStatus.sensorRelayClosed(reason, retryInMs)
            sensorRelayOpen = false
            updateWakeLock()
        }

        override fun sensorTraffic(sentLines: Long, droppedLines: Long) = owner { BridgeStatus.sensorTraffic(sentLines, droppedLines) }

        override fun sensorStates(states: List<SensorState>, recording: Boolean) = owner { BridgeStatus.sensorStates(states, recording) }

        // The controller reports the end itself, so a replaced run's end says nothing.
        override fun ended(cause: String?) = Unit
    }

    private fun closeQuietly(c: Closeable) {
        try {
            c.close()
        } catch (e: IOException) {
        }
    }
}
