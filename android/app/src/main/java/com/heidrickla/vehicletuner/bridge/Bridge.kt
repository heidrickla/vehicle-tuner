package com.heidrickla.vehicletuner.bridge

import com.heidrickla.relayclient.Messages
import com.heidrickla.relayclient.RelayHandler
import com.heidrickla.relayclient.RelayLink
import java.io.Closeable
import java.io.IOException
import java.io.InputStream
import java.io.OutputStream
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicLong

/** One end of a byte stream; here, the RFCOMM link to the adapter. */
interface Endpoint : Closeable {
    val name: String
    val input: InputStream
    val output: OutputStream
}

/** What the bridge reports. Calls arrive on the bridge's and the relay link's threads. */
interface BridgeEvents {
    fun relayOpened(session: String?)
    fun relayClosed(reason: String, retryInMs: Long)
    fun ignored(what: String)
    fun traffic(toDevice: Long, toRelay: Long, discarded: Long)

    /** The adapter link ended; the relay session stays and reports no adapter. */
    fun adapterLost(cause: String)

    /** The bridge has stopped and closed both links; cause is null for a requested stop. */
    fun ended(cause: String?)
}

/** The link when the app is not paired with a relay: the adapter link stays up on its own and nothing leaves the phone. */
object NoRelay : RelayLink {
    override fun start() = Unit
    override fun stop() = Unit
    override fun sendData(bytes: ByteArray, offset: Int, length: Int) = false
    override fun sendStatus(payload: ByteArray) = false
}

/**
 * Keeps the relay session for as long as the bridge runs, as console-bridge keeps its session
 * with no cable attached, and joins an adapter link to it whenever one is attached. Bytes are
 * copied both ways unchanged and never read. STATUS tells the desktop whether an adapter is there.
 */
class Bridge(
    private val events: BridgeEvents,
    private val stopWaitMs: Long = STOP_WAIT_MS,
    connect: (RelayHandler) -> RelayLink,
) {
    private val ended = AtomicBoolean(false)
    private val finished = AtomicBoolean(false)
    private val toDevice = AtomicLong()
    private val toRelay = AtomicLong()
    private val discarded = AtomicLong()

    // Guards device and orders each adapter change with its STATUS and with every byte forwarded,
    // so the relay never sees a byte or a STATUS from an adapter link after the one that ended it.
    private val lock = Any()
    @Volatile private var device: Attachment? = null

    /** One adapter link from attach to its end; a later link to the same adapter is a new one. */
    private class Attachment(val endpoint: Endpoint)

    private val handler = object : RelayHandler {
        override fun opened(session: String?) {
            synchronized(lock) {
                if (ended.get()) return
                link.sendStatus(status(device))
            }
            events.relayOpened(session)
        }

        override fun data(bytes: ByteArray) {
            synchronized(lock) {
                val a = device
                if (a == null || ended.get()) {
                    // No adapter, or the bridge is stopping: the command has nowhere to go and gets no reply, as with no cable.
                    discarded.addAndGet(bytes.size.toLong())
                } else {
                    try {
                        a.endpoint.output.write(bytes)
                        a.endpoint.output.flush()
                        toDevice.addAndGet(bytes.size.toLong())
                    } catch (e: IOException) {
                        discarded.addAndGet(bytes.size.toLong())
                        detach(a, "Bluetooth write failed: ${e.message}")
                    }
                }
            }
            report()
        }

        // RFCOMM has no baud rate, framing or break to set: the adapter's serial side is inside it.
        override fun line(payload: ByteArray) =
            events.ignored("LINE ${payload.decodeToString()}: Bluetooth has no line settings, nothing changed")

        override fun breakRequested(payload: ByteArray) =
            events.ignored("BREAK ${payload.decodeToString()}: Bluetooth has no break signal, nothing sent")

        override fun closed(reason: String, retryInMs: Long) = events.relayClosed(reason, retryInMs)
    }

    private val link: RelayLink = connect(handler)

    /** Starts the relay link; it redials on its own until stop(). */
    fun start() = link.start()

    /** Joins an adapter link to the session. False, and the endpoint is closed, if one is attached or the bridge stopped. */
    fun attach(d: Endpoint): Boolean {
        val a = Attachment(d)
        synchronized(lock) {
            if (ended.get() || device != null) {
                closeQuietly(d)
                return false
            }
            device = a
            link.sendStatus(status(a))
        }
        Thread({ pump(a) }, "bridge-device").apply { isDaemon = true }.start()
        return true
    }

    /** Ends forwarding at once and closes the adapter link without touching the relay socket; stop() finishes. */
    fun beginStop() {
        if (!ended.compareAndSet(false, true)) return
        // Closing first ends a write blocked on the adapter, which holds the lock.
        device?.let { closeQuietly(it.endpoint) }
    }

    fun stop() {
        beginStop()
        if (!finished.compareAndSet(false, true)) return
        // A relay write that has stopped moving holds the lock, and the last STATUS can stall the same
        // way; closing the relay link after stopWaitMs ends both, so a stop always finishes.
        val sent = CountDownLatch(1)
        Thread({ if (!sent.await(stopWaitMs, TimeUnit.MILLISECONDS)) link.stop() }, "bridge-stop").apply { isDaemon = true }.start()
        synchronized(lock) {
            device = null
            link.sendStatus(status(null))
        }
        sent.countDown()
        link.stop()
        events.ended(null)
    }

    val isRunning: Boolean get() = !ended.get()

    val hasAdapter: Boolean get() = device != null

    private fun pump(a: Attachment) {
        val buf = ByteArray(BUFFER)
        try {
            while (true) {
                val n = a.endpoint.input.read(buf)
                if (n < 0) return detach(a, "Bluetooth link closed by the adapter")
                synchronized(lock) {
                    // With no relay session, or once this link or the bridge has ended, these bytes have
                    // nowhere to go; holding them would hand a stale reply on.
                    if (!ended.get() && device === a && link.sendData(buf, 0, n)) toRelay.addAndGet(n.toLong()) else discarded.addAndGet(n.toLong())
                }
                report()
            }
        } catch (e: IOException) {
            detach(a, "Bluetooth link lost: ${e.message}")
        }
    }

    /** Ends one adapter link; a stop or a later link has already replaced it when device is not a. */
    private fun detach(a: Attachment, cause: String) {
        closeQuietly(a.endpoint)
        synchronized(lock) {
            if (device !== a) return
            device = null
            link.sendStatus(status(null))
        }
        events.adapterLost(cause)
    }

    private fun status(a: Attachment?) = Messages.status(a != null, a?.endpoint?.name, TRANSPORT)

    private fun report() = events.traffic(toDevice.get(), toRelay.get(), discarded.get())

    private fun closeQuietly(c: Closeable) {
        try {
            c.close()
        } catch (e: IOException) {
        }
    }

    companion object {
        const val TRANSPORT = "bluetooth"
        const val STOP_WAIT_MS = 2_000L
        private const val BUFFER = 4096
    }
}
