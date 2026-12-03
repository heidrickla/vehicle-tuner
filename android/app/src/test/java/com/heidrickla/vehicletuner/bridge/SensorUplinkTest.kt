package com.heidrickla.vehicletuner.bridge

import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.util.concurrent.TimeUnit

class SensorUplinkTest {
    private val clock = object : PhoneClock {
        override fun monoNs() = 5L
        override fun utcMs() = 6L
    }

    private val events = object : SensorEvents {
        override fun sensorRelayOpened(session: String?) = Unit
        override fun sensorRelayClosed(reason: String, retryInMs: Long) = Unit
        override fun sensorTraffic(sentLines: Long, droppedLines: Long) = Unit
        override fun sensorStates(states: List<SensorState>, recording: Boolean) = Unit
    }

    private lateinit var link: FakeRelayLink
    private fun uplink(capacity: Int = 240) =
        SensorUplink({ FakeRelayLink(it).also { l -> link = l } }, events, clock, { "{\"type\":\"start\"}\n" }, capacity, retryMs = 20)

    private var made: SensorUplink? = null

    @After
    fun end() {
        made?.stop()
    }

    private fun next(): String = link.sent.poll(WAIT_MS, TimeUnit.MILLISECONDS)?.decodeToString() ?: throw AssertionError("nothing sent")

    @Test
    fun each_session_opens_with_the_greeting_and_the_status_then_the_lines() {
        val u = uplink().also { made = it; it.start() }
        u.offer("{\"type\":\"batch\"}\n")
        assertTrue(link.started)
        link.openSession("sensors")
        assertEquals("{\"type\":\"start\"}\n", next())
        assertTrue(link.nextStatus().contains("\"usb\":\"none\""))
        assertEquals("{\"type\":\"batch\"}\n", next())
        u.recording(true)
        val status = link.nextStatus()
        assertTrue(status, status.contains("\"usb\":\"connected\"") && status.contains("\"driver\":\"phone sensors\""))
        // A new session greets again.
        link.drop("relay restarted")
        link.openSession("sensors")
        assertEquals("{\"type\":\"start\"}\n", next())
    }

    @Test
    fun lines_wait_through_an_outage_and_the_oldest_go_when_full_with_a_count() {
        val u = uplink(capacity = 3).also { made = it; it.start() }
        for (i in 1..5) u.offer("{\"n\":$i}\n")
        assertEquals(3, u.queued)
        link.openSession("sensors")
        assertEquals("{\"type\":\"start\"}\n", next())
        // Lines 1 and 2 were dropped; the first line sent says so.
        assertEquals("{\"type\":\"dropped\",\"mono_ns\":5,\"utc_ms\":6,\"lines\":2}\n{\"n\":3}\n", next())
        assertEquals("{\"n\":4}\n", next())
        assertEquals("{\"n\":5}\n", next())
    }

    @Test
    fun nothing_is_sent_after_stop_and_stop_returns_while_a_write_is_stuck() {
        val u = uplink().also { made = it; it.start() }
        link.openSession("sensors")
        assertEquals("{\"type\":\"start\"}\n", next())
        link.nextStatus()
        val gate = link.holdNextData()
        u.offer("{\"n\":1}\n")
        gate.awaitEntered()
        val t = System.currentTimeMillis()
        u.stop()
        assertTrue(System.currentTimeMillis() - t < 500)
        assertTrue(link.stopped)
        u.offer("{\"n\":2}\n")
        assertEquals(null, link.sent.poll(200, TimeUnit.MILLISECONDS))
        assertFalse(link.open)
    }
}
