package com.heidrickla.vehicletuner.bridge

import com.heidrickla.relayclient.Pairing
import org.junit.After
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class BridgeControllerTest {
    private val host = FakeHost()
    private val controller = BridgeController(host, retryMinMs = 50, retryMaxMs = 100)

    @After
    fun end() {
        controller.destroy()
        repeat(4) { host.answers.put(Attempt.NotConnected("test over")) }
    }

    private fun state() = BridgeStatus.state.value

    @Test
    fun a_start_after_a_stop_gets_its_own_adapter_thread_while_the_old_one_still_dials() {
        controller.start(null, null, null, ADDRESS, true)
        assertEquals(ADDRESS, host.nextDial())
        controller.stop(2)
        assertFalse(state().running)
        controller.start(null, null, null, ADDRESS, true)
        assertEquals(ADDRESS, host.nextDial())
        assertTrue(state().running)
        assertEquals(listOf(2), host.left)
    }

    @Test
    fun a_replaced_runs_late_reports_change_nothing() {
        controller.start(P1, null, "p1", null, true)
        val old = host.nextLink()
        controller.start(P2, null, "p2", null, true)
        val new = host.nextLink()
        host.runUntil("old link stopped") { old.stopped }
        new.openSession("s2")
        host.runUntil("s2 open") { state().session == "s2" }
        old.drop("late close from the old link")
        host.runPending()
        assertEquals(RelayState.Open, state().relay)
        assertEquals("s2", state().session)
    }

    @Test
    fun the_wake_lock_is_held_only_while_the_current_run_has_both_links() {
        controller.start(P1, null, "p1", ADDRESS, true)
        val l1 = host.nextLink()
        host.answers.put(Attempt.Connected(FakeEndpoint("first")))
        l1.openSession("s1")
        host.runUntil("held for the first run") { host.wakeLock }
        l1.drop("relay restarted")
        host.runUntil("released when the relay closed") { !host.wakeLock }

        // Reports the first run makes but the owner has not yet taken, then a new pairing.
        l1.drop("late close")
        l1.openSession("late")
        controller.start(P2, null, "p2", ADDRESS, true)
        val l2 = host.nextLink()
        host.answers.put(Attempt.Connected(FakeEndpoint("second")))
        host.runUntil("second adapter up") { state().link == LinkState.Up && state().device == "second" }
        host.runPending()
        assertFalse(host.wakeLock)

        l2.openSession("s2")
        host.runUntil("held for the second run") { host.wakeLock }
        controller.destroy()
        assertFalse(host.wakeLock)
    }

    @Test
    fun a_stop_returns_at_once_while_the_relay_write_is_stuck() {
        controller.start(P1, null, "p1", ADDRESS, true)
        val link = host.nextLink()
        val adapter = FakeEndpoint("OBDLink MX")
        host.answers.put(Attempt.Connected(adapter))
        link.openSession("s1")
        host.runUntil("held") { host.wakeLock }
        val gate = link.holdNextData()
        adapter.send(byteArrayOf(0x41))
        gate.awaitEntered()
        val started = System.currentTimeMillis()
        controller.stop(3)
        assertTrue("stop took ${System.currentTimeMillis() - started} ms", System.currentTimeMillis() - started < 500)
        assertFalse(host.wakeLock)
        assertEquals(listOf(3), host.left)
        host.runUntil("the retired bridge stopped") { link.stopped }
    }

    @Test
    fun a_retired_run_has_let_the_adapter_go_and_forwards_nothing_before_retire_returns() {
        host.holdBackground = true
        controller.start(P1, null, "p1", ADDRESS, true)
        val link = host.nextLink()
        val adapter = FakeEndpoint("OBDLink MX")
        host.answers.put(Attempt.Connected(adapter))
        link.openSession("s1")
        host.runUntil("adapter up") { state().link == LinkState.Up }
        controller.stop(4)
        // The bridge-retire work has not run yet.
        assertTrue(adapter.closed)
        link.fromRelay(byteArrayOf(0x30))
        assertArrayEquals(ByteArray(0), adapter.fromRelay.quietBytes())
        assertFalse(link.stopped)
        host.runBackground()
        assertTrue(link.stopped)
    }

    @Test
    fun the_sensors_record_only_while_the_adapter_link_is_up() {
        controller.start(P1, S1, "p1+s1", ADDRESS, true)
        val sensors = host.nextSensors()
        assertEquals(S1, sensors.pairing)
        assertEquals(listOf("start"), sensors.calls.toList())
        val adapter = FakeEndpoint("OBDLink MX")
        host.answers.put(Attempt.Connected(adapter))
        host.runUntil("recording") { "record true" in sensors.calls }
        adapter.toRelay.eof()
        host.runUntil("stopped with the adapter") { "record false" in sensors.calls }
        controller.stop(5)
        assertEquals(listOf("start", "record true", "record false", "stop"), sensors.calls.toList())
    }

    @Test
    fun the_sensor_session_carries_the_wake_lock_with_the_adapter_and_a_replaced_ones_reports_are_dropped() {
        controller.start(P1, S1, "p1+s1", ADDRESS, true)
        val old = host.nextSensors()
        host.answers.put(Attempt.Connected(FakeEndpoint("first")))
        host.runUntil("first adapter up") { state().link == LinkState.Up }
        // The adapter's relay session is not open; the sensor session alone keeps the CPU awake.
        old.events.sensorRelayOpened("sensors-1")
        host.runUntil("held") { host.wakeLock }
        assertEquals(RelayState.Open, state().sensorRelay)

        controller.start(P1, S2, "p1+s2", ADDRESS, true)
        val new = host.nextSensors()
        assertEquals("stop", old.calls.last())
        assertFalse(host.wakeLock)
        old.events.sensorRelayOpened("late")
        old.events.sensorStates(listOf(SensorState("accel", on = true, hz = 100)), recording = true)
        host.runPending()
        assertEquals(RelayState.Dialling, state().sensorRelay)
        assertTrue(state().sensors.isEmpty())
        assertEquals(listOf("start"), new.calls.toList())
    }

    @Test
    fun a_start_on_a_running_bridge_has_the_sensors_look_at_their_permissions_again() {
        controller.start(P1, S1, "p1+s1", null, true)
        val sensors = host.nextSensors()
        controller.start(P1, S1, "p1+s1", null, true)
        assertEquals(listOf("start", "refresh"), sensors.calls.toList())
    }

    private companion object {
        val S1 = Pairing("192.0.2.1", 7300, "ef".repeat(32), "pixel-sensors")
        val S2 = Pairing("192.0.2.1", 7300, "12".repeat(32), "pixel-sensors")
        const val ADDRESS = "00:00:5E:00:53:01"
        val P1 = Pairing("192.0.2.1", 7300, "ab".repeat(32), "pixel-obd")
        val P2 = Pairing("192.0.2.2", 7300, "cd".repeat(32), "pixel-obd")
    }
}
