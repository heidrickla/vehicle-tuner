package com.heidrickla.vehicletuner.bridge

import com.heidrickla.relayclient.Pairing
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class PairingSlotTest {
    private class Memory : PairingSlot.Values {
        val map = HashMap<String, String>()
        var writes = 0

        override fun get(key: String) = map[key]

        override fun put(entries: Map<String, String>) {
            writes++
            map.putAll(entries)
        }
    }

    private val obd = Pairing("192.0.2.10", 7300, "ab".repeat(32), "pixel-obd")
    private val sensors = Pairing("192.0.2.10", 7300, "cd".repeat(32), "pixel-sensors")
    private val scanned = Pairing("192.0.2.10", 7300, "ef".repeat(32), "pixel-obd")

    /** What a build made without the relay's tokens carries: BuildConfig fields left empty. */
    private val unpaired: Pairing? = Pairing.parse("", "", "")

    @Test
    fun a_build_without_tokens_carries_no_pairing() {
        assertNull(unpaired)
        assertNull(Pairing.parse("192.0.2.10:7300", "", "pixel-sensors"))
    }

    @Test
    fun an_unpaired_build_installed_over_a_paired_one_keeps_both_pairings_untouched() {
        val m = Memory()
        val adapterSlot = PairingSlot(m, PairingSlot.ADAPTER)
        val sensorSlot = PairingSlot(m, PairingSlot.SENSORS)
        // The paired build's first run.
        assertEquals(obd.token, adapterSlot.load(obd)?.token)
        assertEquals(sensors.token, sensorSlot.load(sensors)?.token)
        val before = HashMap(m.map)
        val writes = m.writes
        // The unpaired build, the same app updated in place.
        assertEquals(obd.token, adapterSlot.load(unpaired)?.token)
        assertEquals("pixel-sensors", sensorSlot.load(unpaired)?.name)
        assertEquals(sensors.token, sensorSlot.load(unpaired)?.token)
        assertEquals(before, m.map)
        assertEquals(writes, m.writes)
    }

    @Test
    fun a_scanned_pairing_survives_an_unpaired_build_and_the_two_slots_stay_apart() {
        val m = Memory()
        val adapterSlot = PairingSlot(m, PairingSlot.ADAPTER)
        val sensorSlot = PairingSlot(m, PairingSlot.SENSORS)
        sensorSlot.load(sensors)
        adapterSlot.save(scanned)
        assertEquals(scanned.token, adapterSlot.load(unpaired)?.token)
        assertEquals(sensors.token, sensorSlot.load(unpaired)?.token)
        // The adapter's slot keeps the first release's keys, so an update keeps the phone's pairing.
        assertEquals(scanned.token, m.map["token"])
        assertEquals(sensors.token, m.map["sensors.token"])
    }

    @Test
    fun a_paired_build_installs_its_pairing_once_and_again_only_when_its_token_changes() {
        val m = Memory()
        val slot = PairingSlot(m, PairingSlot.SENSORS)
        slot.load(sensors)
        val writes = m.writes
        slot.load(sensors)
        assertEquals(writes, m.writes)
        val reminted = Pairing("192.0.2.10", 7300, "99".repeat(32), "pixel-sensors")
        assertEquals(reminted.token, slot.load(reminted)?.token)
    }
}
