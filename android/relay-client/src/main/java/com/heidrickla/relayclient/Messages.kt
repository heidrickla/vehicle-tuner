package com.heidrickla.relayclient

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put

/** The JSON payloads a phone sends and reads. */
object Messages {
    fun hello(pairing: Pairing, appVersion: String): ByteArray = buildJsonObject {
        put("role", "phone")
        put("token", pairing.token)
        put("name", pairing.name)
        put("app_version", appVersion)
    }.toString().encodeToByteArray()

    /**
     * STATUS. The relay requires "usb" (connected or none) and ignores fields it does not know, so a
     * Bluetooth source reports its link there and names itself in driver and transport.
     */
    fun status(connected: Boolean, driver: String?, transport: String, paused: Boolean = false): ByteArray =
        buildJsonObject {
            put("usb", if (connected) "connected" else "none")
            if (connected && driver != null) put("driver", driver)
            put("transport", transport)
            put("paused", paused)
        }.toString().encodeToByteArray()

    fun error(code: String, message: String): ByteArray = buildJsonObject {
        put("code", code)
        put("message", message)
    }.toString().encodeToByteArray()

    fun field(payload: ByteArray, name: String): String? = parse(payload)?.get(name)?.let {
        try {
            it.jsonPrimitive.content
        } catch (e: IllegalArgumentException) {
            null
        }
    }

    private fun parse(payload: ByteArray): JsonObject? = try {
        Json.parseToJsonElement(payload.decodeToString()).jsonObject
    } catch (e: IllegalArgumentException) {
        null
    }
}
