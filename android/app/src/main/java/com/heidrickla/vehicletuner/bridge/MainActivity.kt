package com.heidrickla.vehicletuner.bridge

import android.Manifest
import android.annotation.SuppressLint
import android.bluetooth.BluetoothManager
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Bundle
import android.provider.Settings
import android.service.quicksettings.TileService
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.RadioButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.content.edit
import com.heidrickla.relayclient.Pairing

data class Paired(val name: String, val address: String)

class MainActivity : ComponentActivity() {
    private val prefs by lazy { getSharedPreferences("bridge", Context.MODE_PRIVATE) }

    private var granted by mutableStateOf(false)
    private var devices by mutableStateOf(emptyList<Paired>())
    private var chosen by mutableStateOf<String?>(null)
    private var dark by mutableStateOf(true)
    private var pairing by mutableStateOf<Pairing?>(null)
    private var sensorPairing by mutableStateOf<Pairing?>(null)
    private var precise by mutableStateOf(false)
    private var approximate by mutableStateOf(false)

    private val scanPairing = registerForActivityResult(ActivityResultContracts.StartActivityForResult()) {
        pairing = PairingStore(this).load()
        // A running bridge takes up a new pairing at once.
        if (BridgeStatus.state.value.running) BridgeService.start(this, null)
    }

    private val askConnect = registerForActivityResult(ActivityResultContracts.RequestPermission()) { ok ->
        granted = ok
        if (ok) {
            loadDevices()
            autoConnect()
        }
        askLocationOnce()
    }

    // A running bridge is started again so its service adds the location type and GNSS starts.
    private val askLocation = registerForActivityResult(ActivityResultContracts.RequestMultiplePermissions()) {
        readLocation()
        if (BridgeStatus.state.value.running) BridgeService.start(this, null)
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        chosen = prefs.getString(KEY_DEVICE, null)
        dark = prefs.getBoolean(KEY_DARK, true)
        PairingStore(this).also {
            pairing = it.load()
            sensorPairing = it.loadSensors()
        }
        granted = hasConnect()
        readLocation()
        if (granted) loadDevices()
        // A launch connects by itself, the relay at once and the adapter once Bluetooth may be used;
        // a rotation or other re-creation does not.
        if (savedInstanceState == null) {
            autoConnect()
            if (!granted) askConnect.launch(Manifest.permission.BLUETOOTH_CONNECT) else askLocationOnce()
        }
        setContent { Screen() }
    }

    /**
     * Starts the bridge: the relay session when paired, and the remembered adapter, or the only
     * bonded OBDLink when none is remembered. The desktop still attaches only when told to.
     */
    private fun autoConnect() {
        if (granted && chosen == null) {
            devices.singleOrNull { it.name.startsWith("OBDLink", ignoreCase = true) }?.let { choose(it.address) }
        }
        BridgeService.start(this, if (granted) chosen else null)
    }

    override fun onResume() {
        super.onResume()
        granted = hasConnect()
        readLocation()
        if (granted) loadDevices()
    }

    private fun readLocation() {
        precise = checkSelfPermission(Manifest.permission.ACCESS_FINE_LOCATION) == PackageManager.PERMISSION_GRANTED
        approximate = checkSelfPermission(Manifest.permission.ACCESS_COARSE_LOCATION) == PackageManager.PERMISSION_GRANTED
    }

    /** At the first launch only, after Bluetooth; the Sensors card says why and can ask again. */
    private fun askLocationOnce() {
        if (precise || prefs.getBoolean(KEY_ASKED_LOCATION, false)) return
        prefs.edit { putBoolean(KEY_ASKED_LOCATION, true) }
        askLocationNow()
    }

    private fun askLocationNow() =
        askLocation.launch(arrayOf(Manifest.permission.ACCESS_FINE_LOCATION, Manifest.permission.ACCESS_COARSE_LOCATION))

    private fun hasConnect() =
        checkSelfPermission(Manifest.permission.BLUETOOTH_CONNECT) == PackageManager.PERMISSION_GRANTED

    // Only called once hasConnect() is true.
    @SuppressLint("MissingPermission")
    private fun loadDevices() {
        val adapter = getSystemService(BluetoothManager::class.java)?.adapter
        devices = adapter?.bondedDevices.orEmpty()
            .map { Paired(it.name ?: it.address, it.address) }
            .sortedBy { it.name.lowercase() }
    }

    private fun choose(address: String) {
        chosen = address
        prefs.edit { putString(KEY_DEVICE, address) }
    }

    private fun toggleTheme() {
        dark = !dark
        prefs.edit { putBoolean(KEY_DARK, dark) }
    }

    private fun openAppSettings() {
        startActivity(Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.fromParts("package", packageName, null)))
    }

    /**
     * Opens Wireless debugging, where adb's pairing QR is scanned. Settings has no public action for
     * that screen; its quick settings tile's long press reaches it, and Developer options is the fallback.
     */
    private fun openWirelessDebugging() {
        val tile = Intent(TileService.ACTION_QS_TILE_PREFERENCES)
            .setComponent(ComponentName(SETTINGS, "$SETTINGS.qstile.QSTileLongPressGatewayActivity"))
            .putExtra(Intent.EXTRA_COMPONENT_NAME, ComponentName(SETTINGS, "$SETTINGS.development.qstile.AdbWirelessDebuggingDevelopmentTile"))
        try {
            startActivity(tile)
        } catch (e: RuntimeException) {
            // ActivityNotFoundException or SecurityException on a build without that route.
            startActivity(Intent(Settings.ACTION_APPLICATION_DEVELOPMENT_SETTINGS))
        }
    }

    @Composable
    private fun Screen() {
        val state by BridgeStatus.state.collectAsState()
        MaterialTheme(colorScheme = if (dark) darkColorScheme() else lightColorScheme()) {
            Surface(Modifier.fillMaxSize()) {
                Column(
                    Modifier.safeDrawingPadding().padding(16.dp).verticalScroll(rememberScrollState()),
                    verticalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Text("OBD Bridge", style = MaterialTheme.typography.headlineSmall, modifier = Modifier.weight(1f))
                        TextButton(onClick = ::toggleTheme) { Text(if (dark) "Light" else "Dark") }
                    }
                    RelayCard(state)
                    if (granted) DevicePicker(state) else PermissionCard()
                    Controls(state)
                    StatusCard(state)
                    SensorsCard(state)
                    LogCard(state)
                }
            }
        }
    }

    @Composable
    private fun RelayCard(state: BridgeState) {
        val p = pairing
        Card(Modifier.fillMaxWidth()) {
            Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Text("Relay", fontWeight = FontWeight.SemiBold)
                Text(
                    if (p == null) {
                        "Not paired. Scan the relay's pairing QR, or install a build made by tools/install-phone-app.sh."
                    } else {
                        "Paired as ${p.name} with ${p.relayLabel}"
                    },
                )
                Row {
                    OutlinedButton(
                        onClick = { scanPairing.launch(Intent(this@MainActivity, PairScanActivity::class.java)) },
                    ) { Text(if (p == null) "Scan pairing QR" else "Pair again") }
                    Spacer(Modifier.width(8.dp))
                    OutlinedButton(onClick = ::openWirelessDebugging) { Text("Wireless debugging") }
                }
            }
        }
    }

    @Composable
    private fun PermissionCard() {
        Card(Modifier.fillMaxWidth()) {
            Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Text("The bridge needs the Nearby devices permission to use the paired adapter.")
                Row {
                    Button(onClick = { askConnect.launch(Manifest.permission.BLUETOOTH_CONNECT) }) { Text("Allow") }
                    Spacer(Modifier.width(8.dp))
                    OutlinedButton(onClick = ::openAppSettings) { Text("App settings") }
                }
            }
        }
    }

    @Composable
    private fun DevicePicker(state: BridgeState) {
        Card(Modifier.fillMaxWidth()) {
            Column(Modifier.padding(vertical = 8.dp)) {
                Text("Paired devices", fontWeight = FontWeight.SemiBold, modifier = Modifier.padding(horizontal = 16.dp))
                if (devices.isEmpty()) {
                    Text(
                        "None. Pair the OBDLink MX in Android's Bluetooth settings first.",
                        modifier = Modifier.padding(16.dp),
                    )
                }
                devices.forEach { d ->
                    Row(
                        Modifier.fillMaxWidth().clickable(enabled = !state.adapterBusy) { choose(d.address) }.padding(horizontal = 8.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        RadioButton(selected = d.address == chosen, onClick = { choose(d.address) }, enabled = !state.adapterBusy)
                        Column {
                            Text(d.name)
                            Text(d.address, style = MaterialTheme.typography.bodySmall)
                        }
                    }
                }
                TextButton(onClick = ::loadDevices, modifier = Modifier.padding(horizontal = 8.dp)) { Text("Refresh") }
            }
        }
    }

    @Composable
    private fun Controls(state: BridgeState) {
        val address = chosen
        Row {
            Button(
                onClick = { if (address != null) BridgeService.start(this@MainActivity, address) },
                enabled = granted && address != null && !state.adapterBusy,
            ) { Text("Connect") }
            Spacer(Modifier.width(8.dp))
            OutlinedButton(onClick = { BridgeService.stop(this@MainActivity) }, enabled = state.running) { Text("Disconnect") }
        }
    }

    @Composable
    private fun StatusCard(state: BridgeState) {
        val link = buildString {
            append(state.link.label)
            state.device?.let { append(" ($it)") }
            if (state.linkDetail.isNotEmpty()) append(": ").append(state.linkDetail)
        }
        Card(Modifier.fillMaxWidth()) {
            Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                Field("Bluetooth link", link)
                Field("Relay session", buildString {
                    append(state.relay.label)
                    state.session?.let { append(" ($it)") }
                    if (state.relayDetail.isNotEmpty()) append(": ").append(state.relayDetail)
                })
                Field("Desktop to adapter", "${state.toDevice} bytes")
                Field("Adapter to desktop", "${state.toRelay} bytes")
                Field("Discarded", "${state.discarded} bytes")
            }
        }
    }

    @Composable
    private fun Field(label: String, value: String) {
        Row {
            Text(label, fontWeight = FontWeight.SemiBold, modifier = Modifier.width(150.dp))
            Text(value)
        }
    }

    @Composable
    private fun SensorsCard(state: BridgeState) {
        Card(Modifier.fillMaxWidth()) {
            Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                Text("Phone sensors", fontWeight = FontWeight.SemiBold)
                val session = sensorPairing
                if (session == null) {
                    Text("No sensor session in this build, so nothing is recorded. A build from tools/install-phone-app.sh carries it.")
                } else {
                    Field("Sensor session", buildString {
                        append(state.sensorRelay.label)
                        append(" (").append(session.name).append(')')
                        if (state.sensorRelayDetail.isNotEmpty()) append(": ").append(state.sensorRelayDetail)
                    })
                    Field("Recording", if (state.sensorsRecording) "yes" else "no; recorded while the adapter link is up")
                    Field("Lines sent", "${state.sensorLinesSent}, ${state.sensorLinesDropped} dropped")
                    state.sensors.forEach { Field(it.id, it.label) }
                }
                if (!precise) {
                    Text(
                        if (approximate) {
                            "GNSS needs precise location. Speed and position from GNSS are recorded beside the truck's data for speedometer and tire checks; the bridge and the other sensors work without it."
                        } else {
                            "Location gives GNSS speed and position, recorded beside the truck's data for speedometer and tire checks. Without it the bridge and the other sensors carry on."
                        },
                    )
                    Row {
                        Button(onClick = ::askLocationNow) { Text("Allow location") }
                        Spacer(Modifier.width(8.dp))
                        OutlinedButton(onClick = ::openAppSettings) { Text("App settings") }
                    }
                }
            }
        }
    }

    @Composable
    private fun LogCard(state: BridgeState) {
        Card(Modifier.fillMaxWidth()) {
            Column(Modifier.padding(16.dp)) {
                Text("Log", fontWeight = FontWeight.SemiBold)
                if (state.log.isEmpty()) Text("Nothing yet.")
                state.log.asReversed().take(LOG_SHOWN).forEach {
                    Text(it, fontFamily = FontFamily.Monospace, fontSize = 12.sp)
                }
            }
        }
    }

    companion object {
        private const val KEY_DEVICE = "device"
        private const val KEY_DARK = "dark"
        private const val KEY_ASKED_LOCATION = "asked_location"
        private const val LOG_SHOWN = 20
        private const val SETTINGS = "com.android.settings"
    }
}
