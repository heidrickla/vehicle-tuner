package com.heidrickla.vehicletuner.bridge

import android.bluetooth.BluetoothDevice
import android.bluetooth.BluetoothSocket
import java.io.InputStream
import java.io.OutputStream
import java.util.UUID

/** The RFCOMM link to the adapter as a relay endpoint. */
class BluetoothEndpoint(private val socket: BluetoothSocket, override val name: String) : Endpoint {
    override val input: InputStream = socket.inputStream
    override val output: OutputStream = socket.outputStream
    override fun close() = socket.close()

    companion object {
        /** Serial Port Profile; the OBDLink MX offers its serial channel under it. */
        val SPP: UUID = UUID.fromString("00001101-0000-1000-8000-00805F9B34FB")
    }
}

/** Why the adapter cannot be dialled given its bond state, or null when it is paired with the phone. */
fun bondProblem(name: String, bondState: Int): String? =
    if (bondState == BluetoothDevice.BOND_BONDED) null else "$name is no longer paired with the phone; pair it in Bluetooth settings"
