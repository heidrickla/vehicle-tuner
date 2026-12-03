package com.heidrickla.vehicletuner.bridge

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class RegistrationsTest {
    /** LocationManager as the recorder uses it: what is registered now, and how often each call ran. */
    private class FakeLocation(val status: () -> Boolean) : LocationPort {
        val active = mutableSetOf<String>()
        val calls = mutableListOf<String>()

        override fun requestFixes() {
            calls += "request"
            active += "fixes"
        }

        override fun removeFixes() {
            calls += "remove"
            active -= "fixes"
        }

        override fun registerStatus(): Boolean {
            calls += "register"
            return status().also { if (it) active += "status" }
        }

        override fun unregisterStatus() {
            calls += "unregister"
            active -= "status"
        }
    }

    @Test
    fun a_status_registration_that_throws_undoes_the_fix_registration() {
        val lm = FakeLocation { throw SecurityException("location permission revoked") }
        val held = Registrations()
        val why = held.take(gnssRegistrations(lm))
        assertTrue(why!!.contains("location permission revoked"))
        assertEquals(emptySet<String>(), lm.active)
        assertFalse(held.holds(Gnss.FIX))
        held.releaseAll()
        assertEquals(listOf("request", "register", "remove"), lm.calls)
    }

    @Test
    fun a_status_callback_android_declines_undoes_the_fixes_too() {
        val lm = FakeLocation { false }
        val held = Registrations()
        assertEquals(SensorState.NOT_STARTED, held.take(gnssRegistrations(lm)))
        assertEquals(emptySet<String>(), lm.active)
    }

    @Test
    fun both_held_are_released_at_stop_once_each_and_taken_once() {
        val lm = FakeLocation { true }
        val gnss = gnssRegistrations(lm)
        val held = Registrations()
        assertNull(held.take(gnss))
        assertNull(held.take(gnss))
        assertEquals(setOf("fixes", "status"), lm.active)
        held.releaseAll()
        held.releaseAll()
        assertEquals(emptySet<String>(), lm.active)
        assertEquals(listOf("request", "register", "unregister", "remove"), lm.calls)
    }

    @Test
    fun every_sensor_that_registered_is_undone_at_stop_whatever_failed_beside_it() {
        val active = mutableSetOf<String>()
        fun sensor(id: String, on: () -> Boolean) = Registration(id, { on().also { if (it) active += id } }, { active -= id })
        val held = Registrations()
        assertNull(held.take(listOf(sensor("accel") { true })))
        assertTrue(held.take(listOf(sensor("gyro") { throw IllegalStateException("hub busy") }))!!.contains("hub busy"))
        assertEquals(SensorState.NOT_STARTED, held.take(listOf(sensor("gravity") { false })))
        assertNull(held.take(listOf(sensor("pressure") { true })))
        assertEquals(setOf("accel", "pressure"), active)
        held.releaseAll()
        assertEquals(emptySet<String>(), active)
    }

    @Test
    fun an_undo_that_throws_does_not_keep_the_others_registered() {
        val active = mutableSetOf("a", "b")
        val held = Registrations()
        held.take(listOf(Registration("a", { true }, { active -= "a" })))
        held.take(listOf(Registration("b", { true }, { throw IllegalStateException("gone") })))
        held.releaseAll()
        assertEquals(setOf("b"), active)
        assertFalse(held.holds("a") || held.holds("b"))
    }
}
