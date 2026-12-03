package com.heidrickla.relayclient

/**
 * Where the phone dials and how it proves itself. The token never appears in toString, logs or the UI.
 * The pairing QR carries `console-relay:pair?relay=<host:port>&name=<name>&token=<hex>`.
 */
class Pairing(val host: String, val port: Int, val token: String, val name: String) {
    val relayLabel: String get() = "$host:$port"
    override fun toString() = "Pairing($name@$relayLabel)"

    companion object {
        const val QR_PREFIX = "console-relay:pair?"
        private val HEX = Regex("^[0-9a-fA-F]{16,128}$")
        private val NAME = Regex("^[A-Za-z0-9][A-Za-z0-9._-]{0,31}$")
        private val HOST = Regex("^[A-Za-z0-9.-]{1,253}$")

        /** Null when any field is malformed. Names follow the relay's rule: up to 32 of letters, digits, _ . - */
        fun parse(relay: String?, token: String?, name: String?): Pairing? {
            val r = relay?.trim() ?: return null
            val colon = r.lastIndexOf(':')
            if (colon <= 0) return null
            val host = r.substring(0, colon)
            val port = r.substring(colon + 1).toIntOrNull() ?: return null
            if (port !in 1..65535 || !HOST.matches(host)) return null
            val t = token?.trim() ?: return null
            val n = name?.trim() ?: return null
            if (!HEX.matches(t) || !NAME.matches(n)) return null
            return Pairing(host, port, t, n)
        }

        /** Reads a scanned pairing QR; null for anything that is not one. */
        fun fromQr(text: String): Pairing? {
            if (!text.startsWith(QR_PREFIX)) return null
            val fields = text.removePrefix(QR_PREFIX).split('&').mapNotNull {
                val eq = it.indexOf('=')
                if (eq <= 0) null else it.substring(0, eq) to it.substring(eq + 1)
            }.toMap()
            return parse(fields["relay"], fields["token"], fields["name"])
        }
    }
}
