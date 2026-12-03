package com.heidrickla.vehicletuner.bridge

import com.heidrickla.relayclient.Frame
import com.heidrickla.relayclient.FrameCodec
import com.heidrickla.relayclient.FrameReader
import com.heidrickla.relayclient.FrameType
import com.heidrickla.relayclient.Pairing
import com.heidrickla.relayclient.RelayClient
import com.heidrickla.relayclient.Timing
import org.junit.After
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.net.InetAddress
import java.net.ServerSocket
import kotlin.random.Random

class BridgeTest {
    private val device = FakeEndpoint("OBDLink MX")
    private val events = RecordingEvents()
    private lateinit var link: FakeRelayLink
    private val bridge = Bridge(events, stopWaitMs = 300) { FakeRelayLink(it).also { l -> link = l } }.also { it.start() }

    @After
    fun stop() = bridge.stop()

    private fun open() {
        link.openSession("s1")
        events.await("opened s1")
    }

    private fun attach() = assertTrue(bridge.attach(device))

    /** Every byte value, then a long pseudo-random run, so no value or length is special. */
    private fun payload(seed: Int) = ByteArray(256) { it.toByte() } + Random(seed).nextBytes(65_536)

    @Test
    fun the_relay_link_starts_with_the_bridge_and_no_adapter() {
        assertTrue(link.started)
        assertFalse(bridge.hasAdapter)
        open()
        assertEquals(NONE, link.nextStatus())
    }

    @Test
    fun bytes_pass_unchanged_both_ways() {
        attach()
        open()
        val up = payload(1)
        val down = payload(2)
        device.send(up)
        assertArrayEquals(up, link.drain(up.size))
        link.fromRelay(down)
        assertArrayEquals(down, device.fromRelay.drain(down.size))
        events.eventually("counters") { events.toRelay == up.size.toLong() && events.toDevice == down.size.toLong() }
        assertEquals(0L, events.discarded)
    }

    @Test
    fun an_opened_session_gets_a_connected_bluetooth_status() {
        attach()
        open()
        assertEquals(CONNECTED, link.nextStatus())
    }

    @Test
    fun an_adapter_attached_to_an_open_session_is_announced() {
        open()
        assertEquals(NONE, link.nextStatus())
        attach()
        assertEquals(CONNECTED, link.nextStatus())
    }

    @Test
    fun relay_data_with_no_adapter_is_counted_and_goes_nowhere() {
        open()
        link.fromRelay(byteArrayOf(0x30, 0x31, 0x0d))
        events.eventually("discard count") { events.discarded == 3L }
        assertTrue(bridge.isRunning)
    }

    @Test
    fun line_and_break_are_ignored_and_nothing_reaches_the_adapter() {
        attach()
        open()
        link.line("""{"baud":115200,"data_bits":8,"parity":"none","stop_bits":1}""")
        link.breakSignal("""{"ms":300}""")
        assertTrue(events.await("ignored LINE").contains("Bluetooth has no line settings"))
        assertTrue(events.await("ignored BREAK").contains("Bluetooth has no break signal"))
        assertArrayEquals(ByteArray(0), device.fromRelay.quietBytes())
        assertTrue(bridge.isRunning)
    }

    @Test
    fun a_relay_drop_keeps_the_bluetooth_link_and_counts_what_could_not_go() {
        attach()
        open()
        link.drop("relay closed the connection")
        assertEquals("relay closed: relay closed the connection", events.await("relay closed"))
        device.send(byteArrayOf(0x3e, 0x0d))
        events.eventually("discard count") { events.discarded == 2L }
        assertFalse(device.closed)
        assertTrue(bridge.isRunning)

        link.openSession("s1")
        device.send(byteArrayOf(0x41))
        assertArrayEquals(byteArrayOf(0x41), link.drain(1))
    }

    @Test
    fun the_adapter_closing_the_link_keeps_the_relay_session() {
        attach()
        open()
        link.nextStatus()
        device.toRelay.eof()
        assertEquals("adapter lost: Bluetooth link closed by the adapter", events.await("adapter lost"))
        assertEquals(NONE, link.nextStatus())
        assertTrue(device.closed)
        assertFalse(link.stopped)
        assertTrue(bridge.isRunning)
        assertFalse(bridge.hasAdapter)
    }

    @Test
    fun a_bluetooth_read_failure_reports_none_and_a_new_adapter_link_joins() {
        attach()
        open()
        link.nextStatus()
        device.toRelay.fail()
        assertTrue(events.await("adapter lost").startsWith("adapter lost: Bluetooth link lost"))
        assertEquals(NONE, link.nextStatus())
        assertFalse(link.stopped)

        val again = FakeEndpoint("OBDLink MX")
        assertTrue(bridge.attach(again))
        assertEquals(CONNECTED, link.nextStatus())
        again.send(byteArrayOf(0x41))
        assertArrayEquals(byteArrayOf(0x41), link.drain(1))
    }

    @Test
    fun a_bluetooth_write_failure_drops_only_the_adapter() {
        attach()
        open()
        device.fromRelay.closeWrites()
        link.fromRelay(byteArrayOf(0x30, 0x31))
        assertTrue(events.await("adapter lost").startsWith("adapter lost: Bluetooth write failed"))
        assertTrue(device.closed)
        assertFalse(link.stopped)
        assertTrue(bridge.isRunning)
    }

    @Test
    fun a_second_adapter_link_is_refused_and_closed() {
        attach()
        val other = FakeEndpoint("other")
        assertFalse(bridge.attach(other))
        assertTrue(other.closed)
        assertFalse(device.closed)
    }

    @Test
    fun a_requested_stop_closes_both_links_and_refuses_later_ones() {
        attach()
        open()
        link.nextStatus()
        bridge.stop()
        assertEquals("ended by request", events.await("ended"))
        assertEquals(NONE, link.nextStatus())
        assertTrue(link.stopped)
        assertTrue(device.closed)
        val late = FakeEndpoint("late")
        assertFalse(bridge.attach(late))
        assertTrue(late.closed)
    }

    @Test
    fun adapter_bytes_before_a_session_are_dropped_not_held() {
        attach()
        device.send(byteArrayOf(9, 9, 9))
        events.eventually("discard count") { events.discarded == 3L }
        open()
        device.send(byteArrayOf(7))
        assertArrayEquals(byteArrayOf(7), link.drain(1))
        assertTrue(link.sent.isEmpty())
    }

    @Test
    fun the_status_for_an_attach_cannot_follow_the_detach_after_it() {
        open()
        assertEquals(NONE, link.nextStatus())
        val gate = link.holdNextStatus()
        val attaching = thread { bridge.attach(device) }
        gate.awaitEntered()
        // A relay write that fails on the new link ends it while its connected STATUS is still going out.
        device.fromRelay.closeWrites()
        val writing = thread { link.fromRelay(byteArrayOf(0x30)) }
        Thread.sleep(200)
        gate.release()
        attaching.join(WAIT_MS)
        writing.join(WAIT_MS)
        assertEquals(CONNECTED, link.nextStatus())
        assertEquals(NONE, link.nextStatus())
        assertFalse(bridge.hasAdapter)
    }

    @Test
    fun bytes_read_from_an_adapter_never_follow_the_status_that_ended_it() {
        attach()
        open()
        assertEquals(CONNECTED, link.nextStatus())
        val gate = link.holdNextData()
        device.send(byteArrayOf(0x41))
        gate.awaitEntered()
        device.fromRelay.closeWrites()
        val writing = thread { link.fromRelay(byteArrayOf(0x30)) }
        Thread.sleep(200)
        gate.release()
        writing.join(WAIT_MS)
        events.await("adapter lost")
        assertEquals(listOf("data 1", "status $NONE"), link.order.takeLast(2))
    }

    @Test
    fun nothing_is_forwarded_either_way_once_a_stop_has_begun() {
        attach()
        open()
        assertEquals(CONNECTED, link.nextStatus())
        val gate = FakeRelayLink.Gate().also { device.closeGate = it }
        val stopping = thread { bridge.stop() }
        gate.awaitEntered()
        // The stop has begun and not yet cleared the adapter.
        link.fromRelay(byteArrayOf(0x30, 0x31))
        device.send(byteArrayOf(0x41))
        events.eventually("discard count") { events.discarded == 3L }
        gate.release()
        stopping.join(WAIT_MS)
        assertArrayEquals(ByteArray(0), device.fromRelay.quietBytes())
        assertTrue(link.sent.isEmpty())
    }

    @Test
    fun a_stop_finishes_while_a_relay_write_is_stuck() {
        attach()
        open()
        assertEquals(CONNECTED, link.nextStatus())
        val gate = link.holdNextData()
        device.send(byteArrayOf(0x41))
        gate.awaitEntered()
        val started = System.currentTimeMillis()
        val stopping = thread { bridge.stop() }
        stopping.join(WAIT_MS)
        assertFalse(stopping.isAlive)
        assertTrue("stop took ${System.currentTimeMillis() - started} ms", System.currentTimeMillis() - started < 1_500)
        assertTrue(link.stopped)
    }

    @Test
    fun a_stop_finishes_while_its_last_status_is_stuck() {
        attach()
        open()
        assertEquals(CONNECTED, link.nextStatus())
        link.holdNextStatus()
        val started = System.currentTimeMillis()
        val stopping = thread { bridge.stop() }
        stopping.join(WAIT_MS)
        assertFalse(stopping.isAlive)
        assertTrue("stop took ${System.currentTimeMillis() - started} ms", System.currentTimeMillis() - started < 1_500)
        assertTrue(link.stopped)
        assertEquals("ended by request", events.await("ended"))
    }

    private fun thread(block: () -> Unit) = Thread(block).apply { isDaemon = true; start() }

    private companion object {
        const val CONNECTED = """{"usb":"connected","driver":"OBDLink MX","transport":"bluetooth","paused":false}"""
        const val NONE = """{"usb":"none","transport":"bluetooth","paused":false}"""
    }
}

/** With no relay pairing the adapter link still comes up and stays up; its bytes go nowhere. */
class BridgeWithoutRelayTest {
    @Test
    fun the_adapter_link_runs_unpaired_and_ends_on_request() {
        val device = FakeEndpoint("OBDLink MX")
        val events = RecordingEvents()
        val bridge = Bridge(events) { NoRelay }
        bridge.start()
        assertTrue(bridge.attach(device))
        device.send(byteArrayOf(0x3e, 0x0d))
        events.eventually("discard count") { events.discarded == 2L }
        assertTrue(bridge.isRunning)
        assertFalse(device.closed)
        bridge.stop()
        assertEquals("ended by request", events.await("ended"))
        assertTrue(device.closed)
    }
}

/** The bridge with the real relay client against a stand-in relay on loopback, frames on a real socket. */
class BridgeOverSocketTest {
    @Test
    fun hello_status_and_data_cross_a_real_socket_unchanged() {
        ServerSocket(0, 1, InetAddress.getByName("127.0.0.1")).use { server ->
            server.soTimeout = WAIT_MS.toInt()
            val device = FakeEndpoint("OBDLink MX")
            val events = RecordingEvents()
            val pairing = Pairing("127.0.0.1", server.localPort, "cd".repeat(32), "pixel-obd")
            val timing = Timing(pollMs = 20, backoffMinMs = 50, backoffMaxMs = 200)
            val bridge = Bridge(events) { RelayClient(pairing, "test", it, timing) }
            bridge.start()
            bridge.attach(device)
            server.accept().use { s ->
                s.soTimeout = WAIT_MS.toInt()
                val reader = FrameReader()
                val pending = ArrayDeque<Frame>()
                fun next(): Frame {
                    val buf = ByteArray(8192)
                    while (pending.isEmpty()) {
                        val n = s.getInputStream().read(buf)
                        check(n > 0) { "relay link closed" }
                        pending.addAll(reader.feed(buf, n))
                    }
                    return pending.removeFirst()
                }
                fun send(type: Int, payload: ByteArray) {
                    s.getOutputStream().write(FrameCodec.encode(type, payload))
                    s.getOutputStream().flush()
                }

                val hello = next()
                assertEquals(FrameType.HELLO, hello.type)
                assertTrue(hello.payload.decodeToString().contains(""""name":"pixel-obd""""))
                send(FrameType.WELCOME, """{"session":"abcd1234","relay_version":"0.1.0"}""".encodeToByteArray())
                events.await("opened abcd1234")
                val status = next()
                assertEquals(FrameType.STATUS, status.type)
                assertTrue(status.payload.decodeToString().startsWith("""{"usb":"connected""""))

                val command = "0100\r".encodeToByteArray()
                send(FrameType.DATA, command)
                assertArrayEquals(command, device.fromRelay.drain(command.size))
                val reply = ByteArray(256) { it.toByte() }
                device.send(reply)
                var got = ByteArray(0)
                while (got.size < reply.size) got += next().also { assertEquals(FrameType.DATA, it.type) }.payload
                assertArrayEquals(reply, got)

                device.toRelay.eof()
                events.await("adapter lost")
                val last = next()
                assertEquals(FrameType.STATUS, last.type)
                assertTrue(last.payload.decodeToString().startsWith("""{"usb":"none""""))
                assertTrue(bridge.isRunning)
                bridge.stop()
            }
        }
    }
}
