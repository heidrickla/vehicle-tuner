package com.heidrickla.relayclient

import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class FramesAndPairingTest {
    @Test
    fun a_frame_is_type_length_payload() {
        assertArrayEquals(byteArrayOf(0x10, 0, 0, 0, 3, 7, 8, 9), FrameCodec.encode(FrameType.DATA, byteArrayOf(7, 8, 9)))
    }

    @Test
    fun frames_reassemble_from_any_split() {
        val stream = FrameCodec.encode(FrameType.DATA, ByteArray(300) { it.toByte() }) +
            FrameCodec.encode(FrameType.PING, ByteArray(0)) +
            FrameCodec.encode(FrameType.STATUS, """{"usb":"none"}""".encodeToByteArray())
        for (chunk in listOf(1, 2, 5, 7, 64, stream.size)) {
            val reader = FrameReader()
            val frames = stream.toList().chunked(chunk).flatMap { reader.feed(it.toByteArray()) }
            assertEquals(listOf(FrameType.DATA, FrameType.PING, FrameType.STATUS), frames.map { it.type })
            assertArrayEquals(ByteArray(300) { it.toByte() }, frames[0].payload)
        }
    }

    @Test(expected = ProtocolException::class)
    fun an_unknown_type_is_refused() {
        FrameReader().feed(byteArrayOf(0x7f, 0, 0, 0, 0))
    }

    @Test
    fun a_length_over_65536_is_refused_before_its_payload() {
        val e = runCatching { FrameReader().feed(byteArrayOf(0x10, 0, 1, 0, 1)) }.exceptionOrNull()
        assertEquals("too_large", (e as ProtocolException).code)
    }

    @Test
    fun the_pairing_qr_gives_relay_name_and_token() {
        val token = "ab".repeat(32)
        val p = Pairing.fromQr("console-relay:pair?relay=192.0.2.10:7300&name=pixel-obd&token=$token")!!
        assertEquals("192.0.2.10", p.host)
        assertEquals(7300, p.port)
        assertEquals("pixel-obd", p.name)
        assertEquals(token, p.token)
        assertFalse(p.toString().contains(token))
    }

    @Test
    fun field_order_in_the_qr_does_not_matter() {
        val token = "ab".repeat(32)
        assertEquals("pixel-obd", Pairing.fromQr("console-relay:pair?token=$token&name=pixel-obd&relay=relay.example.com:7300")?.name)
    }

    @Test
    fun anything_else_is_not_a_pairing() {
        val token = "ab".repeat(32)
        for (text in listOf(
            "https://example.com/?relay=192.0.2.10:7300&name=pixel-obd&token=$token",
            "WIFI:T:ADB;S:x;P:123456;;",
            "console-relay:pair?relay=192.0.2.10:7300&name=pixel-obd",
            "console-relay:pair?relay=192.0.2.10&name=pixel-obd&token=$token",
            "console-relay:pair?relay=192.0.2.10:70000&name=pixel-obd&token=$token",
            "console-relay:pair?relay=192.0.2.10:7300&name=-pixel&token=$token",
            "console-relay:pair?relay=192.0.2.10:7300&name=pixel obd&token=$token",
            "console-relay:pair?relay=192.0.2.10:7300&name=pixel-obd&token=xyz",
            "console-relay:pair?relay=192.0.2.10:7300&name=${"n".repeat(33)}&token=$token",
        )) assertNull(text, Pairing.fromQr(text))
    }

    @Test
    fun status_reports_the_link_in_the_field_the_relay_requires() {
        val up = Messages.status(true, "OBDLink MX", "bluetooth").decodeToString()
        val down = Messages.status(false, "OBDLink MX", "bluetooth").decodeToString()
        assertEquals("""{"usb":"connected","driver":"OBDLink MX","transport":"bluetooth","paused":false}""", up)
        assertEquals("""{"usb":"none","transport":"bluetooth","paused":false}""", down)
        assertTrue(Messages.field(Messages.error("auth", "bad token"), "code") == "auth")
    }
}
