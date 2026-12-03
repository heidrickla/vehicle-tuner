package com.heidrickla.vehicletuner.bridge

import android.content.Context
import androidx.core.content.edit
import androidx.security.crypto.EncryptedSharedPreferences
import androidx.security.crypto.MasterKey
import com.heidrickla.relayclient.Pairing
import java.security.MessageDigest

/**
 * The relay pairings, encrypted at rest as console-bridge keeps them: the adapter's session and
 * the sensor stream's session. The tokens are never shown or logged.
 */
@Suppress("DEPRECATION")
class PairingStore(context: Context) {
    private val prefs = EncryptedSharedPreferences.create(
        context,
        "pairing",
        MasterKey.Builder(context).setKeyScheme(MasterKey.KeyScheme.AES256_GCM).build(),
        EncryptedSharedPreferences.PrefKeyEncryptionScheme.AES256_SIV,
        EncryptedSharedPreferences.PrefValueEncryptionScheme.AES256_GCM,
    )

    private val values = object : PairingSlot.Values {
        override fun get(key: String): String? = prefs.getString(key, null)

        override fun put(entries: Map<String, String>) = prefs.edit { entries.forEach { (k, v) -> putString(k, v) } }
    }

    private val adapter = PairingSlot(values, PairingSlot.ADAPTER)
    private val sensors = PairingSlot(values, PairingSlot.SENSORS)

    /** A scanned QR pairs the adapter's session; the sensor session comes only with a build. */
    fun save(p: Pairing) = adapter.save(p)

    fun load(): Pairing? = adapter.load(BuiltIn.adapter())

    fun loadSensors(): Pairing? = sensors.load(BuiltIn.sensors())
}

/** The pairings a build carries; null for both in a build made without the relay's tokens. */
object BuiltIn {
    fun adapter(): Pairing? = Pairing.parse(BuildConfig.RELAY, BuildConfig.RELAY_TOKEN, BuildConfig.RELAY_NAME)

    fun sensors(): Pairing? = Pairing.parse(BuildConfig.RELAY, BuildConfig.SENSOR_RELAY_TOKEN, BuildConfig.SENSOR_RELAY_NAME)
}

/**
 * One stored pairing under a key prefix. The adapter's slot keeps the unprefixed keys of the
 * first release, so an update keeps the phone's pairing. Free of Android types for JVM tests.
 */
class PairingSlot(private val values: Values, private val prefix: String) {
    interface Values {
        fun get(key: String): String?
        fun put(entries: Map<String, String>)
    }

    fun save(p: Pairing) = values.put(entries(p))

    /**
     * The stored pairing. A build that carries one installs it the first time it runs, and again
     * whenever its token changes; a build that carries none changes nothing that is stored.
     */
    fun load(builtIn: Pairing?): Pairing? {
        if (builtIn != null && BuiltInPairing.adopt(builtIn, values.get(prefix + KEY_BUILT_IN))) {
            values.put(entries(builtIn) + (prefix + KEY_BUILT_IN to BuiltInPairing.fingerprint(builtIn)))
        }
        return Pairing.parse(values.get(prefix + "relay"), values.get(prefix + "token"), values.get(prefix + "name"))
    }

    private fun entries(p: Pairing) = mapOf(prefix + "relay" to p.relayLabel, prefix + "token" to p.token, prefix + "name" to p.name)

    companion object {
        /** The first release's keys, so an update keeps the phone's pairing. */
        const val ADAPTER = ""
        const val SENSORS = "sensors."
        private const val KEY_BUILT_IN = "built_in"
    }
}

/** When a build's own pairing is installed, decided without Android types so it runs in unit tests. */
object BuiltInPairing {
    /** True when the build's pairing has not been installed yet: none seen, or a different one. */
    fun adopt(builtIn: Pairing?, seenFingerprint: String?): Boolean =
        builtIn != null && fingerprint(builtIn) != seenFingerprint

    /** SHA-256 of the pairing, so the token itself is never kept twice. */
    fun fingerprint(p: Pairing): String =
        MessageDigest.getInstance("SHA-256")
            .digest("${p.relayLabel}\n${p.name}\n${p.token}".encodeToByteArray())
            .joinToString("") { "%02x".format(it) }
}
