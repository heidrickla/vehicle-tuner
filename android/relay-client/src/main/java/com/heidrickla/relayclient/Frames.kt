package com.heidrickla.relayclient

import java.io.IOException
import java.io.OutputStream

/** Frame types of the console-bridge wire protocol (console-bridge docs/protocol.md). */
object FrameType {
    const val HELLO = 0x01
    const val WELCOME = 0x02
    const val ERROR = 0x03
    const val DATA = 0x10
    const val LINE = 0x11
    const val BREAK = 0x12
    const val STATUS = 0x20
    const val LIST = 0x30
    const val SESSIONS = 0x31
    const val ATTACH = 0x32
    const val ATTACHED = 0x33
    const val DETACH = 0x34
    const val PING = 0x40
    const val PONG = 0x41
    const val PAIR = 0x50
    const val PAIRED = 0x51

    val known: Set<Int> = setOf(
        HELLO, WELCOME, ERROR, DATA, LINE, BREAK, STATUS, LIST, SESSIONS, ATTACH, ATTACHED, DETACH,
        PING, PONG, PAIR, PAIRED,
    )
}

class Frame(val type: Int, val payload: ByteArray)

/** A malformed stream; code is the protocol error code sent before closing. */
class ProtocolException(val code: String, message: String) : IOException(message)

/** One frame: type byte, 4-byte big-endian length, payload of at most 65536 bytes. */
object FrameCodec {
    const val MAX_PAYLOAD = 65536
    const val HEADER = 5

    fun encode(type: Int, payload: ByteArray, offset: Int = 0, length: Int = payload.size): ByteArray {
        require(length <= MAX_PAYLOAD) { "payload over $MAX_PAYLOAD" }
        val out = ByteArray(HEADER + length)
        out[0] = type.toByte()
        out[1] = (length ushr 24).toByte()
        out[2] = (length ushr 16).toByte()
        out[3] = (length ushr 8).toByte()
        out[4] = length.toByte()
        System.arraycopy(payload, offset, out, HEADER, length)
        return out
    }
}

/** Reassembles frames from stream chunks of any size. */
class FrameReader {
    private var pending = ByteArray(0)

    fun feed(chunk: ByteArray, length: Int = chunk.size): List<Frame> {
        pending = pending + chunk.copyOf(length)
        val frames = ArrayList<Frame>()
        var pos = 0
        while (pending.size - pos >= FrameCodec.HEADER) {
            val type = pending[pos].toInt() and 0xff
            val len = ((pending[pos + 1].toInt() and 0xff) shl 24) or
                ((pending[pos + 2].toInt() and 0xff) shl 16) or
                ((pending[pos + 3].toInt() and 0xff) shl 8) or
                (pending[pos + 4].toInt() and 0xff)
            if (type !in FrameType.known) throw ProtocolException("unknown_type", "unknown frame type 0x%02x".format(type))
            if (len < 0 || len > FrameCodec.MAX_PAYLOAD) throw ProtocolException("too_large", "frame length $len")
            if (pending.size - pos - FrameCodec.HEADER < len) break
            frames += Frame(type, pending.copyOfRange(pos + FrameCodec.HEADER, pos + FrameCodec.HEADER + len))
            pos += FrameCodec.HEADER + len
        }
        if (pos > 0) pending = pending.copyOfRange(pos, pending.size)
        return frames
    }
}

/** Writes whole frames; one lock so frames from different threads never interleave. */
class FrameWriter(private val out: OutputStream) {
    @Volatile var lastWriteMs: Long = 0
        private set

    fun send(type: Int, payload: ByteArray = ByteArray(0), offset: Int = 0, length: Int = payload.size): Boolean =
        synchronized(this) {
            try {
                out.write(FrameCodec.encode(type, payload, offset, length))
                out.flush()
                lastWriteMs = System.currentTimeMillis()
                true
            } catch (e: IOException) {
                false
            }
        }
}
