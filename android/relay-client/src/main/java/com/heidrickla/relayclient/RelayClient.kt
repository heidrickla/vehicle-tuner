package com.heidrickla.relayclient

import java.io.IOException
import java.net.InetSocketAddress
import java.net.Socket
import java.net.SocketTimeoutException
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicBoolean

/** A phone's link to the relay, as the bridge uses it. */
interface RelayLink {
    fun start()
    fun stop()

    /** Sends source bytes as DATA; false when no relay session is open, so the caller can count them as dropped. */
    fun sendData(bytes: ByteArray, offset: Int = 0, length: Int = bytes.size): Boolean

    fun sendStatus(payload: ByteArray): Boolean
}

/** What the relay link reports, on the link's own thread. */
interface RelayHandler {
    /** WELCOME arrived; the session is open and frames flow. */
    fun opened(session: String?)

    /** DATA from the relay: bytes for the device. */
    fun data(bytes: ByteArray)

    /** LINE from the relay, raw JSON. */
    fun line(payload: ByteArray)

    /** BREAK from the relay, raw JSON. */
    fun breakRequested(payload: ByteArray)

    /** The link ended; the client dials again after retryInMs unless stopped. */
    fun closed(reason: String, retryInMs: Long)
}

class Timing(
    val connectMs: Int = 5_000,
    val pollMs: Int = 1_000,
    val pingAfterMs: Long = 15_000,
    val deadAfterMs: Long = 45_000,
    val backoffMinMs: Long = 1_000,
    val backoffMaxMs: Long = 30_000,
)

/**
 * Dials the relay's phone port, sends HELLO, and keeps the session up: PING after 15 s idle,
 * close after 45 s of silence, redial with backoff from 1 s to 30 s.
 */
class RelayClient(
    private val pairing: Pairing,
    private val appVersion: String,
    private val handler: RelayHandler,
    private val timing: Timing = Timing(),
) : RelayLink {
    private val started = AtomicBoolean(false)
    private val stopped = CountDownLatch(1)
    @Volatile private var socket: Socket? = null
    @Volatile private var open: FrameWriter? = null
    @Volatile private var thread: Thread? = null

    /** Starts the one dial loop; later calls do nothing, so one socket at most is ever open. */
    override fun start() {
        if (!started.compareAndSet(false, true)) return
        thread = Thread({ run() }, "relay-client").apply { isDaemon = true; start() }
    }

    override fun stop() {
        stopped.countDown()
        socket?.let { closeQuietly(it) }
    }

    /** Waits for the link thread to finish after stop(); for tests and orderly shutdown. */
    fun join(ms: Long) = thread?.join(ms)

    override fun sendData(bytes: ByteArray, offset: Int, length: Int): Boolean {
        val w = open ?: return false
        var pos = offset
        val end = offset + length
        while (pos < end) {
            val n = minOf(FrameCodec.MAX_PAYLOAD, end - pos)
            if (!w.send(FrameType.DATA, bytes, pos, n)) return false
            pos += n
        }
        return true
    }

    override fun sendStatus(payload: ByteArray): Boolean = open?.send(FrameType.STATUS, payload) ?: false

    private fun run() {
        var backoff = timing.backoffMinMs
        while (stopped.count > 0) {
            var welcomed = false
            val reason = try {
                serve { welcomed = true }
            } catch (e: IOException) {
                e.message ?: e.javaClass.simpleName
            }
            open = null
            if (stopped.count == 0L) break
            if (welcomed) backoff = timing.backoffMinMs
            handler.closed(reason, backoff)
            if (stopped.await(backoff, TimeUnit.MILLISECONDS)) break
            backoff = (backoff * 2).coerceIn(timing.backoffMinMs, timing.backoffMaxMs)
        }
    }

    /** One connection, until it ends; returns why it ended. */
    private fun serve(onWelcome: () -> Unit): String {
        Socket().use { s ->
            socket = s
            if (stopped.count == 0L) return "stopped"
            s.tcpNoDelay = true
            try {
                s.connect(InetSocketAddress(pairing.host, pairing.port), timing.connectMs)
            } catch (e: IOException) {
                return "cannot reach ${pairing.relayLabel}: ${e.message}"
            }
            s.soTimeout = timing.pollMs
            val writer = FrameWriter(s.getOutputStream())
            val input = s.getInputStream()
            val reader = FrameReader()
            val buf = ByteArray(16 * 1024)
            if (!writer.send(FrameType.HELLO, Messages.hello(pairing, appVersion))) return "write failed"
            var lastRx = System.currentTimeMillis()
            var welcomed = false
            try {
                while (true) {
                    val now = System.currentTimeMillis()
                    if (now - lastRx >= timing.deadAfterMs) return "relay silent for ${timing.deadAfterMs / 1000} s"
                    if (now - writer.lastWriteMs >= timing.pingAfterMs && !writer.send(FrameType.PING)) return "write failed"
                    val n = try {
                        input.read(buf)
                    } catch (e: SocketTimeoutException) {
                        continue
                    }
                    if (n < 0) return "relay closed the connection"
                    lastRx = System.currentTimeMillis()
                    for (f in reader.feed(buf, n)) {
                        // After stop() no frame reaches the handler, whatever the socket still held.
                        if (stopped.count == 0L) return "stopped"
                        when (f.type) {
                            FrameType.WELCOME -> if (!welcomed) {
                                welcomed = true
                                onWelcome()
                                open = writer
                                handler.opened(Messages.field(f.payload, "session"))
                            }
                            FrameType.PING -> writer.send(FrameType.PONG)
                            FrameType.PONG -> Unit
                            FrameType.ERROR -> {
                                val code = Messages.field(f.payload, "code") ?: "unknown"
                                val message = Messages.field(f.payload, "message").orEmpty()
                                return "relay error $code: $message"
                            }
                            FrameType.DATA -> if (welcomed) handler.data(f.payload)
                            FrameType.LINE -> if (welcomed) handler.line(f.payload)
                            FrameType.BREAK -> if (welcomed) handler.breakRequested(f.payload)
                            // Other types are for CLI clients; a phone has no use for them.
                            else -> Unit
                        }
                    }
                }
            } catch (e: ProtocolException) {
                writer.send(FrameType.ERROR, Messages.error(e.code, e.message ?: e.code))
                return "protocol error ${e.code}: ${e.message}"
            } finally {
                open = null
            }
        }
    }

    private fun closeQuietly(s: Socket) {
        try {
            s.close()
        } catch (e: IOException) {
        }
    }
}
