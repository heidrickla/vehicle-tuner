package com.heidrickla.vehicletuner.bridge

import android.Manifest
import android.annotation.SuppressLint
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.bluetooth.BluetoothManager
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.content.pm.ServiceInfo
import android.net.wifi.WifiManager
import android.os.Handler
import android.os.HandlerThread
import android.os.IBinder
import android.os.PowerManager
import com.heidrickla.relayclient.Pairing
import com.heidrickla.relayclient.RelayClient
import com.heidrickla.relayclient.RelayHandler
import com.heidrickla.relayclient.RelayLink
import java.io.Closeable
import java.io.IOException

/**
 * Holds the relay session from start to stop, as console-bridge does, and keeps an RFCOMM link
 * to the chosen adapter joined to it, reconnecting when the adapter is out of reach or drops.
 * It is a connectedDevice foreground service so Android keeps both while the screen is off, and
 * a location one too once location is allowed, so GNSS keeps recording with the screen off.
 * Its state lives in a BridgeController on one owner thread, off the main thread because
 * stopping a bridge writes its last STATUS to the relay socket.
 */
class BridgeService : Service() {
    private val ownerThread = HandlerThread("bridge-owner").apply { start() }
    private val owner = Handler(ownerThread.looper)
    private var wakeLock: PowerManager.WakeLock? = null
    private var wifiLock: WifiManager.WifiLock? = null

    private val host = object : BridgeHost {
        override fun post(block: () -> Unit) {
            owner.post(block)
        }

        override fun wakeLock(hold: Boolean) {
            val wl = wakeLock ?: getSystemService(PowerManager::class.java)
                .newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "obdbridge:session").also {
                    it.setReferenceCounted(false)
                    wakeLock = it
                }
            // The phone's Wi-Fi can go quiet for seconds with the CPU awake. Not yet shown that this lock
            // prevents it; Android honours it while the screen is on.
            val wifi = wifiLock ?: getSystemService(WifiManager::class.java)
                .createWifiLock(WifiManager.WIFI_MODE_FULL_LOW_LATENCY, "obdbridge:relay").also {
                    it.setReferenceCounted(false)
                    wifiLock = it
                }
            if (hold && !wl.isHeld) wl.acquire() else if (!hold && wl.isHeld) wl.release()
            if (hold && !wifi.isHeld) wifi.acquire() else if (!hold && wifi.isHeld) wifi.release()
        }

        override fun leave(startId: Int) {
            // A start that arrived after this stop keeps the service, and its foreground, running.
            if (stopSelfResult(startId)) stopForeground(STOP_FOREGROUND_REMOVE)
        }

        override fun relay(pairing: Pairing?, handler: RelayHandler): RelayLink =
            if (pairing == null) NoRelay else RelayClient(pairing, version, handler)

        override fun dial(address: String, scope: DialScope): Attempt = dialAdapter(address, scope)

        override fun background(name: String, block: () -> Unit) {
            Thread(block, name).apply { isDaemon = true }.start()
        }

        override fun sensors(pairing: Pairing?, events: SensorEvents): SensorSession =
            if (pairing == null) NoSensors else PhoneSensorSession(this@BridgeService, pairing, version, events)
    }

    private val controller = BridgeController(host)
    private val version by lazy { packageManager.getPackageInfo(packageName, 0).versionName ?: "0" }

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        when (intent?.action) {
            ACTION_START -> start(intent.getStringExtra(EXTRA_ADDRESS), startId)
            // A stop, or a restart Android made with no intent, ends the service.
            else -> owner.post { controller.stop(startId) }
        }
        return START_NOT_STICKY
    }

    override fun onDestroy() {
        owner.post { controller.destroy() }
        ownerThread.quitSafely()
        super.onDestroy()
    }

    private fun start(chosen: String?, startId: Int) {
        // Pairing with a relay is optional: without it the adapter link comes up for use on the phone only.
        val store = PairingStore(this)
        val pairing = store.load()
        val sensorPairing = store.loadSensors()
        val print = listOfNotNull(pairing, sensorPairing).takeIf { it.isNotEmpty() }
            ?.joinToString("/") { BuiltInPairing.fingerprint(it) }
        // Android refuses a location service type before location is allowed; a later start adds it.
        val located = checkSelfPermission(Manifest.permission.ACCESS_FINE_LOCATION) == PackageManager.PERMISSION_GRANTED ||
            checkSelfPermission(Manifest.permission.ACCESS_COARSE_LOCATION) == PackageManager.PERMISSION_GRANTED
        val types = ServiceInfo.FOREGROUND_SERVICE_TYPE_CONNECTED_DEVICE or
            (if (located) ServiceInfo.FOREGROUND_SERVICE_TYPE_LOCATION else 0)
        try {
            // Every startForegroundService needs its startForeground, and the text follows the pairing.
            startForeground(NOTIFICATION_ID, notification(pairing), types)
        } catch (e: RuntimeException) {
            val cause = "Android refused the foreground service: ${e.message}"
            owner.post { controller.stop(startId, cause) }
            return
        }
        val allowed = checkSelfPermission(Manifest.permission.BLUETOOTH_CONNECT) == PackageManager.PERMISSION_GRANTED
        owner.post { controller.start(pairing, sensorPairing, print, chosen, allowed) }
    }

    // BLUETOOTH_CONNECT was checked before the run's adapter thread began.
    @SuppressLint("MissingPermission")
    private fun dialAdapter(target: String, scope: DialScope): Attempt {
        val adapter = getSystemService(BluetoothManager::class.java)?.adapter
        if (adapter == null || !adapter.isEnabled) return Attempt.NotConnected("Bluetooth is off")
        val device = try {
            adapter.getRemoteDevice(target)
        } catch (e: IllegalArgumentException) {
            return Attempt.NotConnected("Not a Bluetooth address: $target")
        }
        val name = device.name ?: target
        // The address was chosen from the bonded devices, but the bond can be removed since.
        bondProblem(name, device.bondState)?.let { return Attempt.NotConnected(it) }
        scope.connecting(name)
        val socket = try {
            device.createRfcommSocketToServiceRecord(BluetoothEndpoint.SPP)
        } catch (e: IOException) {
            return Attempt.NotConnected("Could not open an RFCOMM socket: ${e.message}")
        }
        if (!scope.hold(socket)) return Attempt.NotConnected("Stopped")
        try {
            socket.connect()
        } catch (e: IOException) {
            closeQuietly(socket)
            return Attempt.NotConnected("Bluetooth connect to $name failed: ${e.message}")
        } finally {
            scope.release(socket)
        }
        return Attempt.Connected(BluetoothEndpoint(socket, name))
    }

    private fun notification(pairing: Pairing?): Notification {
        val manager = getSystemService(NotificationManager::class.java)
        manager.createNotificationChannel(
            NotificationChannel(CHANNEL, "Bridge", NotificationManager.IMPORTANCE_LOW),
        )
        val open = PendingIntent.getActivity(
            this, 0, Intent(this, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE,
        )
        return Notification.Builder(this, CHANNEL)
            .setSmallIcon(R.drawable.ic_stat)
            .setContentTitle("OBD Bridge")
            .setContentText(
                if (pairing == null) "Adapter link on the phone only, not relayed" else "Relayed as ${pairing.name} to ${pairing.relayLabel}",
            )
            .setContentIntent(open)
            .setOngoing(true)
            .build()
    }

    private fun closeQuietly(c: Closeable) {
        try {
            c.close()
        } catch (e: IOException) {
        }
    }

    companion object {
        private const val ACTION_START = "com.heidrickla.vehicletuner.bridge.START"
        private const val ACTION_STOP = "com.heidrickla.vehicletuner.bridge.STOP"
        private const val EXTRA_ADDRESS = "address"
        private const val CHANNEL = "bridge"
        private const val NOTIFICATION_ID = 1

        /** Starts the bridge, or, if it runs, sets the adapter to keep joined; address may be null. */
        fun start(context: Context, address: String?) {
            context.startForegroundService(
                Intent(context, BridgeService::class.java).setAction(ACTION_START).putExtra(EXTRA_ADDRESS, address),
            )
        }

        fun stop(context: Context) {
            context.startService(Intent(context, BridgeService::class.java).setAction(ACTION_STOP))
        }
    }
}
