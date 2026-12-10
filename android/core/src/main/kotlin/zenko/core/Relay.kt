package zenko.core

import java.time.Instant
import java.time.ZoneId
import org.json.JSONObject

/** one message from the ntfy poll answer (newline-separated JSON) */
data class NtfyMsg(val id: String, val time: Long, val message: String)

object Ntfy {
    const val SERVER = "https://ntfy.sh"

    fun pollUrl(topic: String, since: String) = "$SERVER/$topic/json?poll=1&since=$since"
    fun postUrl(topic: String) = "$SERVER/$topic"

    fun parse(body: String): List<NtfyMsg> = body.lineSequence().mapNotNull { line ->
        if (line.isBlank()) null else runCatching {
            val o = JSONObject(line)
            if (o.optString("event") != "message") null else NtfyMsg(o.getString("id"), o.optLong("time"), o.optString("message"))
        }.getOrNull()
    }.toList()

    /** the newest agenda among the messages that open with our key */
    fun latestAgenda(key: ByteArray, msgs: List<NtfyMsg>): Pair<NtfyMsg, Agenda>? =
        msgs.sortedBy { it.time }.mapNotNull { m ->
            Crypto.open(key, m.message)?.takeIf { it.optString("t") == "agenda" }?.let { m to Agenda.parse(it) }
        }.maxByOrNull { it.second.sentAt }
}

/** a notification to ring at `at` */
data class Ring(val key: String, val at: Long, val title: String, val text: String, val itemId: String, val kind: String)

object Rings {
    /**
     * What should ring, from now on: emas at their time, timetable blocks as they start, deadlines with a time an
     * hour before and on time, all-day deadlines at 07:30 that morning. Done things stay quiet.
     */
    fun plan(a: Agenda, now: Long, zone: ZoneId, h24: Boolean = true, horizonDays: Long = 3): List<Ring> {
        val until = now + horizonDays * 86400
        val out = mutableListOf<Ring>()
        for (i in a.items) {
            if (i.done) continue
            val t = Fmt.time(i.at, zone, h24)
            when {
                i.kind == "ema" -> out += Ring(i.id, i.at, "Ema · ${i.title}", "It's time, kon~ ($t)", i.id, i.kind)
                i.kind == "block" -> out += Ring(i.id, i.at, i.title, "Starts now, until ${Fmt.time(i.end, zone, h24)} (${Fmt.mins(i.mins)})", i.id, i.kind)
                i.allDay -> {
                    val morning = Instant.ofEpochSecond(i.at).atZone(zone).toLocalDate().atTime(7, 30).atZone(zone).toEpochSecond()
                    out += Ring(i.id + "#am", morning, "${i.cat.ifBlank { "Due" }} today · ${i.title}", "Due today. You've got this~", i.id, i.kind)
                }
                else -> {
                    out += Ring(i.id + "#1h", i.at - 3600, "${i.cat.ifBlank { "Due" }} in 1 hour · ${i.title}", "At $t", i.id, i.kind)
                    out += Ring(i.id, i.at, "${i.cat.ifBlank { "Due" }} now · ${i.title}", "At $t", i.id, i.kind)
                }
            }
        }
        return out.filter { it.at > now && it.at <= until }.sortedBy { it.at }
    }
}
