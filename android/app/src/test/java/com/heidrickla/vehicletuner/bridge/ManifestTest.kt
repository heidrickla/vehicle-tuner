package com.heidrickla.vehicletuner.bridge

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

class ManifestTest {
    private val manifest = File("src/main/AndroidManifest.xml").readText()

    @Test
    fun the_permissions_are_exactly_the_ones_the_bridge_needs() {
        val asked = Regex("""<uses-permission android:name="android\.permission\.([A-Z_]+)"""").findAll(manifest)
            .map { it.groupValues[1] }.toSet()
        assertEquals(
            setOf(
                "BLUETOOTH_CONNECT", "INTERNET", "CAMERA", "WAKE_LOCK", "FOREGROUND_SERVICE", "FOREGROUND_SERVICE_CONNECTED_DEVICE",
                "ACCESS_FINE_LOCATION", "ACCESS_COARSE_LOCATION", "FOREGROUND_SERVICE_LOCATION",
            ),
            asked,
        )
        // GNSS runs only in the foreground service, the motion sensors at 200 Hz or less.
        for (p in listOf("BLUETOOTH_SCAN", "ACCESS_BACKGROUND_LOCATION", "HIGH_SAMPLING_RATE_SENSORS")) {
            assertFalse(p, manifest.contains("android.permission.$p"))
        }
    }

    @Test
    fun the_service_is_a_private_connected_device_service() {
        val service = Regex("""<service[^>]*\.BridgeService[^>]*/>""").find(manifest)?.value.orEmpty()
        assertTrue(service.contains("""android:foregroundServiceType="connectedDevice|location""""))
        assertTrue(service.contains("""android:exported="false""""))
    }

    @Test
    fun the_scanner_is_not_exported() {
        val scan = Regex("""<activity[^>]*\.PairScanActivity[^>]*/>""").find(manifest)?.value.orEmpty()
        assertTrue(scan.contains("""android:exported="false""""))
    }
}
