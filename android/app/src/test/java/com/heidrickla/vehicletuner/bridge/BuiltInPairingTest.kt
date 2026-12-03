package com.heidrickla.vehicletuner.bridge

import com.heidrickla.relayclient.Pairing
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class BuiltInPairingTest {
    private val first = Pairing("192.0.2.10", 7300, "ab".repeat(32), "pixel-obd")
    private val reminted = Pairing("192.0.2.10", 7300, "cd".repeat(32), "pixel-obd")

    @Test
    fun a_build_pairing_is_installed_once_and_again_only_when_it_changes() {
        assertTrue(BuiltInPairing.adopt(first, null))
        val seen = BuiltInPairing.fingerprint(first)
        // Same build again, or after a QR scan replaced it: the scanned pairing stays.
        assertFalse(BuiltInPairing.adopt(first, seen))
        // A build with a newly minted token replaces whatever is stored.
        assertTrue(BuiltInPairing.adopt(reminted, seen))
        assertFalse(BuiltInPairing.adopt(null, seen))
        assertFalse(BuiltInPairing.adopt(null, null))
    }

    @Test
    fun the_fingerprint_hides_the_token() {
        val f = BuiltInPairing.fingerprint(first)
        assertEquals(64, f.length)
        assertFalse(f.contains(first.token))
        assertNotEquals(f, BuiltInPairing.fingerprint(reminted))
    }
}
