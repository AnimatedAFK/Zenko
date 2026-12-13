package zenko.core

import org.json.JSONObject

/**
 * The laptop's "now", as ZenkoRust sends it (phone.rs `status`): a focus session, a break, lock-in, and today's
 * focused time. Times are whole seconds; the phone counts on from [at] by itself between messages.
 */
data class Remote(
    val at: Long,
    val task: String?,
    val planned: Long,
    val elapsed: Long,
    val paused: Boolean,
    val dist: Long,
    val ref: String?,
    val brkPlanned: Long,
    val brkElapsed: Long,
    val lockUntil: Long,
    val today: Long,
) {
    val focusing get() = task != null
    val onBreak get() = brkPlanned > 0

    /** seconds of the session done at wall time [now] (only running sessions move on) */
    fun done(now: Long): Long = if (!focusing) 0 else (elapsed + if (paused) 0 else (now - at).coerceAtLeast(0)).coerceAtMost(planned)

    fun left(now: Long): Long = (planned - done(now)).coerceAtLeast(0)

    /** 0..1 through the session */
    fun progress(now: Long): Float = if (planned <= 0) 0f else done(now).toFloat() / planned

    fun breakLeft(now: Long): Long = (brkPlanned - brkElapsed - (now - at).coerceAtLeast(0)).coerceAtLeast(0)

    fun locked(now: Long) = lockUntil > now

    /** focused today: the laptop adds a session to today's total when it ends, so the running one counts on top */
    fun todayNow(now: Long): Long = today + if (focusing) done(now) else 0

    companion object {
        val IDLE = Remote(0, null, 0, 0, false, 0, null, 0, 0, 0, 0)

        fun parse(j: JSONObject): Remote {
            val s = j.optJSONObject("s")
            val b = j.optJSONObject("brk")
            return Remote(
                at = j.optLong("at", 0),
                task = s?.optString("task", "Focus"),
                planned = s?.optLong("planned", 0) ?: 0,
                elapsed = s?.optLong("elapsed", 0) ?: 0,
                paused = s?.optBoolean("paused", false) ?: false,
                dist = s?.optLong("dist", 0) ?: 0,
                ref = s?.optString("ref", "")?.takeIf { it.isNotEmpty() },
                brkPlanned = b?.optLong("planned", 0) ?: 0,
                brkElapsed = b?.optLong("elapsed", 0) ?: 0,
                lockUntil = if (j.isNull("lock")) 0 else j.optLong("lock", 0),
                today = j.optLong("today", 0),
            )
        }

        /** the phone -> laptop command (phone.rs REMOTE_CMDS) */
        fun cmd(c: String, ref: String? = null, task: String? = null, mins: Int? = null): JSONObject {
            val o = JSONObject().put("t", "cmd").put("c", c)
            if (ref != null) o.put("ref", ref)
            if (task != null) o.put("task", task)
            if (mins != null) o.put("mins", mins)
            return o
        }

        /** "25:00", "1:04:09" */
        fun clock(secs: Long): String {
            val s = secs.coerceAtLeast(0)
            val h = s / 3600
            val m = s % 3600 / 60
            val r = s % 60
            return if (h > 0) "%d:%02d:%02d".format(h, m, r) else "%d:%02d".format(m, r)
        }
    }
}

/** what the one big button on the remote does right now */
sealed class Primary {
    /** nothing running: start the block that's on now (or next up within 15 minutes), else a plain focus */
    data class Start(val ref: String?, val task: String, val mins: Int) : Primary()
    object Pause : Primary()
    object Resume : Primary()
    object EndBreak : Primary()

    companion object {
        fun of(r: Remote, a: Agenda, now: Long, defaultMins: Int = 25): Primary = when {
            r.onBreak -> EndBreak
            r.focusing && r.paused -> Resume
            r.focusing -> Pause
            else -> {
                val cur = a.current(now)
                val nx = a.next(now)?.takeIf { it.kind == "block" && it.at - now <= 15 * 60 }
                val b = cur ?: nx
                if (b != null && b.kind == "block") {
                    // the rest of the block that's on now, or the whole of the one about to start
                    val m = if (b === cur) ((b.end - now + 59) / 60).toInt() else b.mins
                    Start(b.id, b.title, m.coerceIn(5, 240))
                } else Start(null, "Focus", defaultMins)
            }
        }
    }
}
