package com.heidrickla.relayclient

import java.io.Closeable
import java.net.InetAddress
import java.net.ServerSocket
import java.net.Socket
import java.net.SocketTimeoutException
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.TimeUnit

const val WAIT_MS = 5_000L

/** A stand-in relay on loopback that a test drives frame by frame. */
class TestRelay : Closeable {
    private val server = ServerSocket(0, 5, InetAddress.getByName("127.0.0.1")).apply { soTimeout = WAIT_MS.toInt() }
    val port: Int get() = server.localPort

    fun pairing(name: String = "pixel-obd") = Pairing("127.0.0.1", port, "ab".repeat(32), name)

    fun accept(): Peer = Peer(server.accept())

    /** True when no client dials in within ms. */
    fun noDialWithin(ms: Int): Boolean {
        server.soTimeout = ms
        return try {
            server.accept().close()
            false
        } catch (e: SocketTimeoutException) {
            true
        } finally {
            server.soTimeout = WAIT_MS.toInt()
        }
    }

    override fun close() = server.close()
}

/** One side of a frame connection, for tests: the fake relay's end, or a CLI client of a real relay. */
class Peer(private val socket: Socket) : Closeable {
    private val writer = FrameWriter(socket.getOutputStream())
    private val reader = FrameReader()
    private val queue = LinkedBlockingQueue<Frame>()

    init {
        socket.soTimeout = 100
    }

    fun send(type: Int, payload: ByteArray = ByteArray(0)) = check(writer.send(type, payload))

    fun sendJson(type: Int, json: String) = send(type, json.encodeToByteArray())

    /** Bytes written as they are, for frames the codec would refuse to build. */
    fun sendRaw(bytes: ByteArray) {
        socket.getOutputStream().write(bytes)
        socket.getOutputStream().flush()
    }

    /** Next frame, skipping keepalive frames unless asked for. */
    fun recv(keepalive: Boolean = false): Frame {
        val deadline = System.currentTimeMillis() + WAIT_MS
        while (true) {
            val f = next(deadline) ?: throw AssertionError("no frame within ${WAIT_MS} ms")
            if (keepalive || (f.type != FrameType.PING && f.type != FrameType.PONG)) return f
        }
    }

    fun recvType(type: Int): Frame {
        val f = recv(keepalive = type == FrameType.PING || type == FrameType.PONG)
        if (f.type != type) throw AssertionError("expected type 0x%02x, got 0x%02x".format(type, f.type))
        return f
    }

    /** True when the far side closes within the wait; frames before the close are skipped. */
    fun closed(): Boolean {
        val deadline = System.currentTimeMillis() + WAIT_MS
        while (System.currentTimeMillis() < deadline) {
            queue.clear()
            if (!pump()) return true
        }
        return false
    }

    /** No frame other than keepalive arrives within ms. */
    fun silentFor(ms: Long): Boolean {
        val deadline = System.currentTimeMillis() + ms
        while (System.currentTimeMillis() < deadline) {
            val f = next(deadline) ?: return true
            if (f.type != FrameType.PING && f.type != FrameType.PONG) return false
        }
        return true
    }

    private fun next(deadline: Long): Frame? {
        while (queue.isEmpty()) {
            if (System.currentTimeMillis() > deadline) return null
            if (!pump()) return queue.poll()
        }
        return queue.poll(0, TimeUnit.MILLISECONDS)
    }

    /** Reads what is available; false at end of stream. */
    private fun pump(): Boolean {
        val buf = ByteArray(8192)
        val n = try {
            socket.getInputStream().read(buf)
        } catch (e: SocketTimeoutException) {
            return true
        } catch (e: java.io.IOException) {
            return false
        }
        if (n < 0) return false
        queue.addAll(reader.feed(buf, n))
        return true
    }

    override fun close() = socket.close()
}

/** Records handler calls in order. */
class RecordingHandler : RelayHandler {
    val events = LinkedBlockingQueue<String>()
    val data = LinkedBlockingQueue<ByteArray>()

    override fun opened(session: String?) = events.put("opened $session")
    override fun data(bytes: ByteArray) = data.put(bytes)
    override fun line(payload: ByteArray) = events.put("line ${payload.decodeToString()}")
    override fun breakRequested(payload: ByteArray) = events.put("break ${payload.decodeToString()}")
    override fun closed(reason: String, retryInMs: Long) = events.put("closed $reason")

    fun await(prefix: String): String {
        val deadline = System.currentTimeMillis() + WAIT_MS
        while (true) {
            val e = events.poll(deadline - System.currentTimeMillis(), TimeUnit.MILLISECONDS)
                ?: throw AssertionError("no event starting with '$prefix'")
            if (e.startsWith(prefix)) return e
        }
    }

    fun nextData(): ByteArray = data.poll(WAIT_MS, TimeUnit.MILLISECONDS) ?: throw AssertionError("no data")
}

val FAST = Timing(connectMs = 2_000, pollMs = 20, pingAfterMs = 60_000, deadAfterMs = 60_000, backoffMinMs = 50, backoffMaxMs = 200)
