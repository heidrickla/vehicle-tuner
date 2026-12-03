package com.heidrickla.vehicletuner.bridge

import com.heidrickla.relayclient.RelayHandler
import com.heidrickla.relayclient.RelayLink
import java.io.ByteArrayOutputStream
import java.io.IOException
import java.io.InputStream
import java.io.OutputStream
import java.util.concurrent.CountDownLatch
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.TimeUnit

const val WAIT_MS = 5_000L

/** A one-way byte channel. The relay uses one side as a stream; the test drives or drains the other side. */
class Pipe {
    private val queue = LinkedBlockingQueue<ByteArray>()
    @Volatile private var writesClosed = false

    /** Ends the stream: the reader sees -1. */
    fun eof() = queue.put(EOF)

    /** Breaks the stream: the reader gets an IOException, as a dropped socket gives. */
    fun fail() = queue.put(FAIL)

    fun closeWrites() {
        writesClosed = true
        queue.put(EOF)
    }

    val input: InputStream = object : InputStream() {
        private var chunk = ByteArray(0)
        private var pos = 0

        override fun read(): Int {
            val one = ByteArray(1)
            return if (read(one, 0, 1) < 0) -1 else one[0].toInt() and 0xff
        }

        override fun read(b: ByteArray, off: Int, len: Int): Int {
            if (pos == chunk.size) {
                val next = queue.take()
                if (next === EOF) {
                    queue.put(EOF)
                    return -1
                }
                if (next === FAIL) {
                    queue.put(FAIL)
                    throw IOException("fake stream broken")
                }
                chunk = next
                pos = 0
            }
            val n = minOf(len, chunk.size - pos)
            System.arraycopy(chunk, pos, b, off, n)
            pos += n
            return n
        }
    }

    val output: OutputStream = object : OutputStream() {
        override fun write(b: Int) = write(byteArrayOf(b.toByte()), 0, 1)

        override fun write(b: ByteArray, off: Int, len: Int) {
            if (writesClosed) throw IOException("fake stream closed")
            queue.put(b.copyOfRange(off, off + len))
        }
    }

    /** Test side: collects exactly n bytes, failing on timeout or an early end. */
    fun drain(n: Int): ByteArray {
        val out = ByteArrayOutputStream()
        val deadline = System.currentTimeMillis() + WAIT_MS
        while (out.size() < n) {
            val next = queue.poll(deadline - System.currentTimeMillis(), TimeUnit.MILLISECONDS)
                ?: throw AssertionError("timed out with ${out.size()} of $n bytes")
            if (next === EOF || next === FAIL) throw AssertionError("stream ended with ${out.size()} of $n bytes")
            out.write(next)
        }
        return out.toByteArray()
    }

    /** Test side: true once the stream has ended, skipping any bytes before the end. */
    fun ended(): Boolean {
        val deadline = System.currentTimeMillis() + WAIT_MS
        while (true) {
            val next = queue.poll(deadline - System.currentTimeMillis(), TimeUnit.MILLISECONDS) ?: return false
            if (next === EOF || next === FAIL) return true
        }
    }

    /** Test side: whatever bytes arrive within a short quiet period. */
    fun quietBytes(ms: Long = 200): ByteArray {
        val out = ByteArrayOutputStream()
        while (true) {
            val next = queue.poll(ms, TimeUnit.MILLISECONDS) ?: return out.toByteArray()
            if (next === EOF || next === FAIL) return out.toByteArray()
            out.write(next)
        }
    }

    private companion object {
        val EOF = ByteArray(0)
        val FAIL = ByteArray(0)
    }
}

/** An endpoint built from two pipes: toRelay is what the far side sends, fromRelay what the relay sends it. */
class FakeEndpoint(override val name: String) : Endpoint {
    val toRelay = Pipe()
    val fromRelay = Pipe()
    private val closedLatch = CountDownLatch(1)

    /** When set, the next close waits here first, as a close that has begun but not finished. */
    @Volatile var closeGate: FakeRelayLink.Gate? = null

    override val input: InputStream = toRelay.input
    override val output: OutputStream = fromRelay.output

    val closed: Boolean get() = closedLatch.count == 0L

    fun awaitClosed(): Boolean = closedLatch.await(WAIT_MS, TimeUnit.MILLISECONDS)

    fun send(bytes: ByteArray) = toRelay.output.write(bytes)

    override fun close() {
        closeGate?.also { closeGate = null }?.pass()
        if (closed) return
        closedLatch.countDown()
        toRelay.fail()
        fromRelay.closeWrites()
    }
}

/** A relay link the test opens, closes and feeds by hand; it records what the bridge sends. */
class FakeRelayLink(private val handler: RelayHandler) : RelayLink {
    @Volatile var open = false
    @Volatile var started = false
    @Volatile var stopped = false
    val sent = LinkedBlockingQueue<ByteArray>()
    val statuses = LinkedBlockingQueue<String>()

    /** Every DATA and STATUS the bridge sent, in the order the link took them. */
    val order: MutableList<String> = java.util.Collections.synchronizedList(mutableListOf())

    @Volatile private var statusGate: Gate? = null
    @Volatile private var dataGate: Gate? = null
    private val held = java.util.concurrent.CopyOnWriteArrayList<Gate>()

    /** Holds a sender inside the call until release, so a test can race another thread against it. */
    class Gate {
        val entered = CountDownLatch(1)
        private val released = CountDownLatch(1)

        fun awaitEntered() = check(entered.await(WAIT_MS, TimeUnit.MILLISECONDS)) { "nothing reached the gate" }
        fun release() = released.countDown()
        fun pass() {
            entered.countDown()
            released.await(WAIT_MS, TimeUnit.MILLISECONDS)
        }
    }

    /** The next sendStatus waits at the returned gate. */
    fun holdNextStatus() = Gate().also { statusGate = it; held.add(it) }

    /** The next sendData waits at the returned gate. */
    fun holdNextData() = Gate().also { dataGate = it; held.add(it) }

    override fun start() {
        started = true
    }

    override fun stop() {
        stopped = true
        open = false
        // Closing a socket ends a write blocked on it.
        statusGate?.release()
        dataGate?.release()
        held.forEach { it.release() }
    }

    override fun sendData(bytes: ByteArray, offset: Int, length: Int): Boolean {
        if (!open) return false
        dataGate?.also { dataGate = null }?.pass()
        // A write that was blocked when the link closed fails, as on a closed socket.
        if (stopped) return false
        sent.put(bytes.copyOfRange(offset, offset + length))
        order.add("data $length")
        return true
    }

    override fun sendStatus(payload: ByteArray): Boolean {
        if (!open) return false
        statusGate?.also { statusGate = null }?.pass()
        if (stopped) return false
        statuses.put(payload.decodeToString())
        order.add("status ${payload.decodeToString()}")
        return true
    }

    fun openSession(id: String) {
        open = true
        handler.opened(id)
    }

    fun drop(reason: String) {
        open = false
        handler.closed(reason, 1000)
    }

    fun fromRelay(bytes: ByteArray) = handler.data(bytes)
    fun line(json: String) = handler.line(json.encodeToByteArray())
    fun breakSignal(json: String) = handler.breakRequested(json.encodeToByteArray())

    /** Collects exactly n bytes of DATA sent to the relay. */
    fun drain(n: Int): ByteArray {
        val out = java.io.ByteArrayOutputStream()
        while (out.size() < n) out.write(sent.poll(WAIT_MS, TimeUnit.MILLISECONDS) ?: throw AssertionError("timed out with ${out.size()} of $n bytes"))
        return out.toByteArray()
    }

    fun nextStatus(): String = statuses.poll(WAIT_MS, TimeUnit.MILLISECONDS) ?: throw AssertionError("no STATUS sent")
}

/** Keeps every bridge event in order so a test can wait for the one it expects. */
class RecordingEvents : BridgeEvents {
    private val queue = LinkedBlockingQueue<String>()
    @Volatile var toDevice = 0L
    @Volatile var toRelay = 0L
    @Volatile var discarded = 0L

    override fun relayOpened(session: String?) = queue.put("opened $session")
    override fun relayClosed(reason: String, retryInMs: Long) = queue.put("relay closed: $reason")
    override fun ignored(what: String) = queue.put("ignored $what")
    override fun adapterLost(cause: String) = queue.put("adapter lost: $cause")
    override fun ended(cause: String?) = queue.put("ended ${cause ?: "by request"}")

    override fun traffic(toDevice: Long, toRelay: Long, discarded: Long) {
        this.toDevice = toDevice
        this.toRelay = toRelay
        this.discarded = discarded
    }

    /** Waits for the next event starting with prefix and returns it; other events on the way are skipped. */
    fun await(prefix: String): String {
        val deadline = System.currentTimeMillis() + WAIT_MS
        while (true) {
            val next = queue.poll(deadline - System.currentTimeMillis(), TimeUnit.MILLISECONDS)
                ?: throw AssertionError("no event starting with '$prefix'")
            if (next.startsWith(prefix)) return next
        }
    }

    fun eventually(what: String, check: () -> Boolean) {
        val deadline = System.currentTimeMillis() + WAIT_MS
        while (!check()) {
            if (System.currentTimeMillis() > deadline) throw AssertionError("timed out waiting for $what")
            Thread.sleep(5)
        }
    }
}

/** A sensor session that records what the run asked of it; the test fires its events by hand. */
class FakeSensorSession(val pairing: com.heidrickla.relayclient.Pairing?, val events: SensorEvents) : SensorSession {
    val calls: MutableList<String> = java.util.Collections.synchronizedList(mutableListOf())

    override fun start() {
        calls.add("start")
    }

    override fun record(on: Boolean) {
        calls.add("record $on")
    }

    override fun refresh() {
        calls.add("refresh")
    }

    override fun stop() {
        calls.add("stop")
    }
}

/** A host whose owner thread is the test's own: posted blocks run only inside runUntil and runPending. */
class FakeHost : BridgeHost {
    private val queue = LinkedBlockingQueue<() -> Unit>()
    val links = LinkedBlockingQueue<FakeRelayLink>()
    val dials = LinkedBlockingQueue<String>()
    val answers = LinkedBlockingQueue<Attempt>()
    val sensorSessions = LinkedBlockingQueue<FakeSensorSession>()
    val left: MutableList<Int> = java.util.Collections.synchronizedList(mutableListOf())
    var wakeLock = false
        private set

    /** When set, background work waits in a queue until runBackground. */
    @Volatile var holdBackground = false
    private val background = LinkedBlockingQueue<() -> Unit>()

    override fun post(block: () -> Unit) = queue.put(block)
    override fun wakeLock(hold: Boolean) {
        wakeLock = hold
    }

    override fun leave(startId: Int) {
        left.add(startId)
    }

    override fun relay(pairing: com.heidrickla.relayclient.Pairing?, handler: RelayHandler): RelayLink =
        FakeRelayLink(handler).also { links.put(it) }

    override fun dial(address: String, scope: DialScope): Attempt {
        dials.put(address)
        return answers.poll(WAIT_MS, TimeUnit.MILLISECONDS) ?: Attempt.NotConnected("no answer")
    }

    override fun sensors(pairing: com.heidrickla.relayclient.Pairing?, events: SensorEvents): SensorSession =
        FakeSensorSession(pairing, events).also { sensorSessions.put(it) }

    fun nextSensors(): FakeSensorSession = sensorSessions.poll(WAIT_MS, TimeUnit.MILLISECONDS) ?: throw AssertionError("no sensor session made")

    override fun background(name: String, block: () -> Unit) {
        if (holdBackground) background.put(block) else Thread(block, name).apply { isDaemon = true }.start()
    }

    /** Runs the held background work on the test thread. */
    fun runBackground() {
        while (true) (background.poll() ?: return).invoke()
    }

    fun nextLink(): FakeRelayLink = links.poll(WAIT_MS, TimeUnit.MILLISECONDS) ?: throw AssertionError("no relay link made")

    fun nextDial(): String? = dials.poll(WAIT_MS, TimeUnit.MILLISECONDS)

    /** Runs posted blocks until check holds. */
    fun runUntil(what: String, check: () -> Boolean) {
        val deadline = System.currentTimeMillis() + WAIT_MS
        while (!check()) {
            if (System.currentTimeMillis() > deadline) throw AssertionError("timed out waiting for $what")
            queue.poll(10, TimeUnit.MILLISECONDS)?.invoke()
        }
    }

    /** Runs what is posted already. */
    fun runPending() {
        while (true) (queue.poll() ?: return).invoke()
    }
}
