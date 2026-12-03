package com.heidrickla.vehicletuner.bridge

import android.bluetooth.BluetoothDevice
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class BondTest {
    @Test
    fun a_bonded_adapter_is_dialled() {
        assertNull(bondProblem("OBDLink MX", BluetoothDevice.BOND_BONDED))
    }

    @Test
    fun an_adapter_whose_bond_was_removed_is_not_dialled() {
        for (state in listOf(BluetoothDevice.BOND_NONE, BluetoothDevice.BOND_BONDING)) {
            assertEquals(
                "OBDLink MX is no longer paired with the phone; pair it in Bluetooth settings",
                bondProblem("OBDLink MX", state),
            )
        }
    }
}
