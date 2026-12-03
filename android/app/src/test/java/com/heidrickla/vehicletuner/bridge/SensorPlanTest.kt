package com.heidrickla.vehicletuner.bridge

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class SensorPlanTest {
    @Test
    fun gnss_says_why_it_is_off() {
        assertNull(Gnss.blocked(precise = true, approximate = true, providerOn = true))
        assertEquals("location permission refused", Gnss.blocked(precise = false, approximate = false, providerOn = true))
        assertEquals("only approximate location is allowed; GNSS needs precise location", Gnss.blocked(false, true, true))
        assertEquals("location is turned off in Android's settings", Gnss.blocked(true, true, false))
    }

    @Test
    fun motion_rates_suit_shift_timing_and_need_no_high_rate_permission() {
        // Android asks for HIGH_SAMPLING_RATE_SENSORS above 200 Hz.
        assertTrue(Motion.entries.all { it.hz <= 200 })
        assertEquals(100, Motion.Accel.hz)
        assertEquals(10_000, Motion.Accel.periodUs)
        assertEquals(Motion.entries.size, Motion.entries.map { it.id }.toSet().size)
    }
}
