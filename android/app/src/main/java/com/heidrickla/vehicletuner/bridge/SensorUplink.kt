package com.heidrickla.vehicletuner.bridge

import com.heidrickla.relayclient.Messages
import com.heidrickla.relayclient.RelayHandler
import com.heidrickla.relayclient.RelayLink
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicLong

/** What the sensor session reports. Calls arrive on the uplink's, the relay link's and the recorder's threads. */
interface SensorEvents {
    fun sensorRelayOpened(session: String?)
    fun sensorRelayClosed(reason: String, retryInMs: Long)
    fun sensorTraffic(sentLines: Long, droppedLines: Long)
    fun sensorStates(states: List<SensorState>, recording: Boolean)
}

/**
 * The sensor stream's own relay session. Lines wait in a bounded queue, about two minutes of
 * flushes, so a short relay outage loses nothing; when it is full the oldest go, and the next
 * line sent says how many. Every write to the relay happens on the uplink's thread, so no
 * caller waits on the network.
 */
class SensorUplink(
    connect: (RelayHandler) -> RelayLink,
    private val events: SensorEvents,
    private val clock: PhoneClock,
    /** The start line and the current sensors line, sent first on every session open. */
    private val greeting: () -> String,
    private val capacity: Int = 240,
    private val retryMs: Long = 200,
) {
    private val lock = Object()
    private val queue = ArrayDeque<String>() // guarded by lock
    private var inFlight: String? = null // guarded by lock: the head while it is being sent
    private val stopped = AtomicBoolean(false)
    @Volatile private var open = false
    @Volatile private var recording = false
    private val greet = AtomicBoolean(false)
    private val statusDue = AtomicBoolean(false)
    private val sent = AtomicLong()
    private val dropped = AtomicLong()
    private val unreported = AtomicLong()
    private var thread: Thread? = null

    private val handler = object : RelayHandler {
        override fun opened(session: String?) {
            open = true
            greet.set(true)
            statusDue.set(true)
            wake()
            events.sensorRelayOpened(session)
        }

        // The desktop attaches read-only, so nothing should come; whatever does is not for the sensors.
        override fun data(bytes: ByteArray) = Unit
        override fun line(payload: ByteArray) = Unit
        override fun breakRequested(payload: ByteArray) = Unit

        override fun closed(reason: String, retryInMs: Long) {
            open = false
            events.sensorRelayClosed(reason, retryInMs)
        }
    }

    private val link: RelayLink = connect(handler)

    fun start() {
        if (thread != null) return
        link.start()
        thread = Thread({ pump() }, "sensor-uplink").apply { isDaemon = true; start() }
    }

    /** Ends the session; returns at once, and nothing is sent after it. */
    fun stop() {
        if (!stopped.compareAndSet(false, true)) return
        link.stop()
        wake()
    }

    /** One flush of lines; dropped, oldest first, when the queue is full. */
    fun offer(chunk: String) {
        if (chunk.isEmpty() || stopped.get()) return
        synchronized(lock) {
            if (queue.size >= capacity) {
                // The line being sent is not dropped: it would be counted both sent and dropped.
                val n = lines(queue.removeAt(if (queue.first() === inFlight && queue.size > 1) 1 else 0))
                dropped.addAndGet(n)
                unreported.addAndGet(n)
            }
            queue.addLast(chunk)
            lock.notifyAll()
        }
    }

    /** STATUS says whether the sensors are recording: usb connected while they are. */
    fun recording(on: Boolean) {
        recording = on
        statusDue.set(true)
        wake()
    }

    val queued: Int get() = synchronized(lock) { queue.size }

    private fun wake() = synchronized(lock) { lock.notifyAll() }

    private fun pause(ms: Long) = synchronized(lock) { if (!stopped.get()) lock.wait(ms) }

    private fun pump() {
        while (!stopped.get()) {
            if (!open) {
                pause(retryMs)
                continue
            }
            if (greet.getAndSet(false) && !link.sendData(greeting().encodeToByteArray())) {
                greet.set(true)
                pause(retryMs)
                continue
            }
            if (statusDue.getAndSet(false) && !link.sendStatus(Messages.status(recording, DRIVER, TRANSPORT))) {
                statusDue.set(true)
                pause(retryMs)
                continue
            }
            val head = synchronized(lock) {
                if (queue.isEmpty() && !stopped.get()) lock.wait(1_000)
                queue.firstOrNull().also { inFlight = it }
            } ?: continue
            val owed = unreported.get()
            val text = if (owed > 0) SensorLines.dropped(owed, clock.monoNs(), clock.utcMs()) + head else head
            if (stopped.get()) break
            val ok = link.sendData(text.encodeToByteArray())
            synchronized(lock) {
                inFlight = null
                if (ok && queue.firstOrNull() === head) queue.removeFirst()
            }
            if (ok) {
                unreported.addAndGet(-owed)
                sent.addAndGet(lines(head))
                events.sensorTraffic(sent.get(), dropped.get())
            } else {
                pause(retryMs)
            }
        }
    }

    private fun lines(chunk: String): Long = chunk.count { it == '\n' }.toLong()

    companion object {
        const val DRIVER = "phone sensors"
        const val TRANSPORT = "sensors"
    }
}
