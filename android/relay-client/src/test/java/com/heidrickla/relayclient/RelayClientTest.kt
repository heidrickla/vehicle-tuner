package com.heidrickla.relayclient

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.After
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import kotlin.random.Random

class RelayClientTest {
    private val relay = TestRelay()
    private val handler = RecordingHandler()
    private var client: RelayClient? = null

    @After
    fun close() {
        client?.stop()
        client?.join(WAIT_MS)
        relay.close()
    }

    private fun start(timing: Timing = FAST): RelayClient =
        RelayClient(relay.pairing(), "0.1.0", handler, timing).also { client = it; it.start() }

    private fun json(f: Frame) = Json.parseToJsonElement(f.payload.decodeToString()).jsonObject

    /** Accepts the client, checks its HELLO and welcomes it. */
    private fun welcome(session: String = "s0000001"): Peer {
        val peer = relay.accept()
        peer.recvType(FrameType.HELLO)
        peer.sendJson(FrameType.WELCOME, """{"session":"$session","relay_version":"0.1.0"}""")
        handler.await("opened $session")
        return peer
    }

    @Test
    fun hello_is_the_first_frame_with_role_token_name_and_version() {
        start()
        val peer = relay.accept()
        val hello = json(peer.recv())
        assertEquals("phone", hello["role"]!!.jsonPrimitive.content)
        assertEquals("ab".repeat(32), hello["token"]!!.jsonPrimitive.content)
        assertEquals("pixel-obd", hello["name"]!!.jsonPrimitive.content)
        assertEquals("0.1.0", hello["app_version"]!!.jsonPrimitive.content)
    }

    @Test
    fun nothing_is_sent_before_welcome() {
        val c = start()
        relay.accept().recvType(FrameType.HELLO)
        assertFalse(c.sendData(byteArrayOf(1, 2, 3)))
        assertFalse(c.sendStatus(Messages.status(true, "OBDLink MX", "bluetooth")))
    }

    @Test
    fun nothing_from_a_peer_that_has_not_welcomed_the_pairing_reaches_the_adapter() {
        start()
        val peer = relay.accept()
        peer.recvType(FrameType.HELLO)
        peer.send(FrameType.DATA, "2EDE0001\r".encodeToByteArray())
        peer.sendJson(FrameType.LINE, """{"baud":9600}""")
        peer.sendJson(FrameType.BREAK, """{"ms":300}""")
        peer.sendJson(FrameType.WELCOME, """{"session":"s1","relay_version":"0.1.0"}""")
        handler.await("opened s1")
        peer.send(FrameType.DATA, "0100\r".encodeToByteArray())
        // Only the DATA after WELCOME reaches the handler, and nothing else came first.
        assertArrayEquals("0100\r".encodeToByteArray(), handler.nextData())
        assertTrue(handler.data.isEmpty())
        assertTrue(handler.events.none { it.startsWith("line") || it.startsWith("break") })
    }

    @Test
    fun data_passes_unchanged_both_ways_after_welcome() {
        val c = start()
        val peer = welcome()
        val up = ByteArray(256) { it.toByte() } + Random(3).nextBytes(100_000)
        assertTrue(c.sendData(up))
        var got = ByteArray(0)
        while (got.size < up.size) got += peer.recvType(FrameType.DATA).payload
        assertArrayEquals(up, got)

        val down = ByteArray(256) { (255 - it).toByte() }
        peer.send(FrameType.DATA, down)
        assertArrayEquals(down, handler.nextData())
    }

    @Test
    fun status_is_framed_as_given() {
        val c = start()
        val peer = welcome()
        assertTrue(c.sendStatus(Messages.status(true, "OBDLink MX", "bluetooth")))
        val s = json(peer.recvType(FrameType.STATUS))
        assertEquals("connected", s["usb"]!!.jsonPrimitive.content)
        assertEquals("OBDLink MX", s["driver"]!!.jsonPrimitive.content)
        assertEquals("bluetooth", s["transport"]!!.jsonPrimitive.content)
        assertEquals("false", s["paused"]!!.jsonPrimitive.content)
    }

    @Test
    fun line_and_break_reach_the_handler_raw() {
        start()
        val peer = welcome()
        peer.sendJson(FrameType.LINE, """{"baud":9600,"data_bits":8,"parity":"none","stop_bits":1}""")
        peer.sendJson(FrameType.BREAK, """{"ms":300}""")
        assertEquals("""line {"baud":9600,"data_bits":8,"parity":"none","stop_bits":1}""", handler.await("line"))
        assertEquals("""break {"ms":300}""", handler.await("break"))
    }

    @Test
    fun ping_is_answered_with_pong() {
        start()
        val peer = welcome()
        peer.send(FrameType.PING)
        peer.recvType(FrameType.PONG)
    }

    @Test
    fun an_idle_link_sends_ping() {
        start(Timing(pollMs = 20, pingAfterMs = 150, deadAfterMs = 60_000, backoffMinMs = 50, backoffMaxMs = 200))
        val peer = welcome()
        peer.recvType(FrameType.PING)
    }

    @Test
    fun a_silent_relay_is_closed_and_redialled() {
        start(Timing(pollMs = 20, pingAfterMs = 60_000, deadAfterMs = 300, backoffMinMs = 50, backoffMaxMs = 200))
        welcome()
        assertTrue(handler.await("closed").startsWith("closed relay silent"))
        relay.accept().recvType(FrameType.HELLO)
    }

    @Test
    fun a_relay_error_closes_and_the_client_dials_again() {
        start()
        val peer = relay.accept()
        peer.recvType(FrameType.HELLO)
        peer.sendJson(FrameType.ERROR, """{"code":"auth","message":"bad token"}""")
        assertEquals("closed relay error auth: bad token", handler.await("closed"))
        assertTrue(peer.closed())
        relay.accept().recvType(FrameType.HELLO)
    }

    @Test
    fun a_dropped_relay_is_redialled_and_the_session_reopens() {
        val c = start()
        welcome("s1").close()
        assertEquals("closed relay closed the connection", handler.await("closed"))
        assertFalse(c.sendData(byteArrayOf(1)))
        val peer = welcome("s1")
        assertTrue(c.sendData(byteArrayOf(7, 8)))
        assertArrayEquals(byteArrayOf(7, 8), peer.recvType(FrameType.DATA).payload)
    }

    @Test
    fun an_oversize_frame_gets_too_large_and_a_close() {
        start()
        val peer = welcome()
        // A DATA header that declares 65537 bytes, one over the limit.
        peer.sendRaw(byteArrayOf(FrameType.DATA.toByte(), 0, 1, 0, 1))
        val err = json(peer.recvType(FrameType.ERROR))
        assertEquals("too_large", err["code"]!!.jsonPrimitive.content)
        assertTrue(handler.await("closed").startsWith("closed protocol error too_large"))
    }

    @Test
    fun a_second_start_opens_no_second_link() {
        val c = start()
        c.start()
        // Held until the end: once unreachable, the socket may be collected, which closes it and
        // makes the client dial again.
        relay.accept().use { peer ->
            peer.recvType(FrameType.HELLO)
            assertTrue(relay.noDialWithin(500))
        }
    }

    @Test
    fun stop_closes_the_link_and_does_not_redial() {
        val c = start()
        val peer = welcome()
        c.stop()
        assertTrue(peer.closed())
        c.join(WAIT_MS)
        relay.close()
        assertFalse(c.sendData(byteArrayOf(1)))
    }
}
