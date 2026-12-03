package com.heidrickla.vehicletuner.bridge

/** One Android registration: `on` registers and says whether Android took it, `off` undoes it. */
class Registration(val id: String, internal val on: () -> Boolean, internal val off: () -> Unit)

/**
 * The registrations a recording holds, each owned on its own, so whatever succeeded is undone
 * when a later step fails and at stop. Used from one thread.
 */
class Registrations {
    private val held = LinkedHashMap<String, Registration>()

    fun holds(id: String) = id in held

    /**
     * Registers each of `group` not yet held, all or none: on the first failure every one of the
     * group is undone. Returns null when all are on, else why not.
     */
    fun take(group: List<Registration>): String? {
        for (r in group) {
            if (r.id in held) continue
            val why = try {
                if (r.on()) null else SensorState.NOT_STARTED
            } catch (e: SecurityException) {
                "Android refused it: ${e.message}"
            } catch (e: IllegalArgumentException) {
                SensorState.NOT_PRESENT
            } catch (e: RuntimeException) {
                "${SensorState.NOT_STARTED}: ${e.message}"
            }
            if (why != null) {
                group.forEach { release(it.id) }
                return why
            }
            held[r.id] = r
        }
        return null
    }

    /** Undoes one registration if it is held; a failure to undo one does not stop the others. */
    fun release(id: String) {
        val r = held.remove(id) ?: return
        try {
            r.off()
        } catch (e: RuntimeException) {
            // Android already dropped it (a revoked permission, a dead service): nothing to undo.
        }
    }

    /** Undoes every registration held, newest first. */
    fun releaseAll() = held.keys.reversed().forEach(::release)
}

/** LocationManager's two GNSS registrations, behind an interface so their ownership runs in JVM tests. */
interface LocationPort {
    fun requestFixes()
    fun removeFixes()

    /** False when Android did not take the callback. */
    fun registerStatus(): Boolean
    fun unregisterStatus()
}

/** The fix listener and the status callback, taken and released together. */
fun gnssRegistrations(port: LocationPort) = listOf(
    Registration(Gnss.FIX, { port.requestFixes(); true }, port::removeFixes),
    Registration(Gnss.STATUS, port::registerStatus, port::unregisterStatus),
)
