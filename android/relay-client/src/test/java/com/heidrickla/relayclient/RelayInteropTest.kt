package com.heidrickla.relayclient

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assume.assumeTrue
import org.junit.Test
import java.io.File
import java.net.Socket

/**
 * Against a real console-relay on loopback, started by hand with a scratch data directory:
 * CONSOLE_RELAY_E2E=<data dir>|<phone port>|<cli port>. Skipped otherwise.
 * It checks that a second phone name runs its own session beside "pixel".
 */
class RelayInteropTest {
    private val config = System.getenv("CONSOLE_RELAY_E2E")?.split('|')

    private fun cli(cliPort: Int, cliToken: String): Peer {
        val peer = Peer(Socket("127.0.0.1", cliPort))
        peer.sendJson(FrameType.HELLO, """{"role":"cli","token":"$cliToken","client":"interop-test"}""")
        peer.recvType(FrameType.WELCOME)
        return peer
    }

    private fun json(f: Frame) = Json.parseToJsonElement(f.payload.decodeToString()).jsonObject

    private fun pair(cli: Peer, name: String): String {
        cli.sendJson(FrameType.PAIR, """{"name":"$name"}""")
        return json(cli.recvType(FrameType.PAIRED))["token"]!!.jsonPrimitive.content
    }

    @Test
    fun a_second_phone_name_gets_its_own_session_beside_pixel() {
        assumeTrue("CONSOLE_RELAY_E2E not set", config != null)
        val (dir, phonePort, cliPort) = config!!
        val cliToken = File(dir, "cli-token").readText().trim()
        val cli = cli(cliPort.toInt(), cliToken)
        val pixelToken = pair(cli, "pixel")
        val obdToken = pair(cli, "pixel-obd")

        val pixelHandler = RecordingHandler()
        val obdHandler = RecordingHandler()
        val pixel = RelayClient(Pairing("127.0.0.1", phonePort.toInt(), pixelToken, "pixel"), "test", pixelHandler, FAST)
        val obd = RelayClient(Pairing("127.0.0.1", phonePort.toInt(), obdToken, "pixel-obd"), "test", obdHandler, FAST)
        try {
            pixel.start()
            obd.start()
            val pixelSession = pixelHandler.await("opened").removePrefix("opened ")
            val obdSession = obdHandler.await("opened").removePrefix("opened ")
            assertNotEquals(pixelSession, obdSession)
            obd.sendStatus(Messages.status(true, "OBDLink MX", "bluetooth"))

            cli.send(FrameType.LIST)
            val sessions = json(cli.recvType(FrameType.SESSIONS))["sessions"]!!.jsonArray.map { it.jsonObject }
            val byName = sessions.associateBy { it["name"]!!.jsonPrimitive.content }
            assertEquals("true", byName["pixel"]!!["phone_connected"]!!.jsonPrimitive.content)
            assertEquals("true", byName["pixel-obd"]!!["phone_connected"]!!.jsonPrimitive.content)

            cli.sendJson(FrameType.ATTACH, """{"session":"pixel-obd","write":true,"replay":false}""")
            assertEquals(obdSession, json(cli.recvType(FrameType.ATTACHED))["session"]!!.jsonPrimitive.content)
            assertEquals("connected", json(cli.recvType(FrameType.STATUS))["usb"]!!.jsonPrimitive.content)

            val command = "ATZ\r0100\r".encodeToByteArray()
            cli.send(FrameType.DATA, command)
            assertArrayEquals(command, obdHandler.nextData())
            val reply = ByteArray(256) { it.toByte() }
            obd.sendData(reply)
            var got = ByteArray(0)
            while (got.size < reply.size) got += cli.recvType(FrameType.DATA).payload
            assertArrayEquals(reply, got)
            assertEquals("pixel got nothing", null, pixelHandler.data.poll())

            // The OBD phone reconnecting takes over its own session id and leaves pixel's alone.
            obd.stop()
            obd.join(WAIT_MS)
            val again = RelayClient(Pairing("127.0.0.1", phonePort.toInt(), obdToken, "pixel-obd"), "test", obdHandler, FAST)
            again.start()
            assertEquals("opened $obdSession", obdHandler.await("opened"))
            again.stop()
            cli.send(FrameType.LIST)
            // The attached CLI is told each time the OBD phone goes; those ERRORs come first.
            var listed = cli.recv()
            while (listed.type == FrameType.ERROR) {
                assertEquals("phone_gone", json(listed)["code"]!!.jsonPrimitive.content)
                listed = cli.recv()
            }
            assertEquals(FrameType.SESSIONS, listed.type)
            val after = json(listed)["sessions"]!!.jsonArray.map { it.jsonObject }
            assertEquals(pixelSession, after.first { it["name"]!!.jsonPrimitive.content == "pixel" }["session"]!!.jsonPrimitive.content)
        } finally {
            pixel.stop()
            obd.stop()
            cli.close()
        }
    }
}
