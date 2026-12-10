package zenko.core

import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.util.Locale
import org.json.JSONArray
import org.json.JSONObject

/** one thing on the plan: a timetable block, an ema (reminder) or a deadline */
data class Item(
    val id: String,
    val kind: String, // block | ema | deadline
    val title: String,
    val at: Long, // unix seconds (local midnight for all-day deadlines)
    val mins: Int,
    val cat: String,
    val allDay: Boolean,
    val done: Boolean,
    val late: Boolean,
) {
    val end get() = at + mins * 60L
    fun day(zone: ZoneId): LocalDate = Instant.ofEpochSecond(at).atZone(zone).toLocalDate()
    val isStudy get() = cat.equals("study", true) || kind == "block" && Regex("^(study|review|revise|revision)\\b", RegexOption.IGNORE_CASE).containsMatchIn(title)
}

data class Soon(val title: String, val date: LocalDate, val kind: String)

data class Agenda(
    val sentAt: Long,
    val name: String,
    val items: List<Item>,
    val anytime: List<Item>,
    val soon: List<Soon>,
) {
    fun on(day: LocalDate, zone: ZoneId) = items.filter { it.day(zone) == day || (it.late && day == LocalDate.now(zone)) }

    /** the item happening now (a block in progress) or the next one still to come today or later */
    fun current(now: Long): Item? = items.firstOrNull { !it.done && !it.allDay && it.kind == "block" && it.at <= now && now < it.end }

    fun next(now: Long): Item? = items.firstOrNull { !it.done && !it.allDay && it.at > now }

    fun upcomingToday(now: Long, zone: ZoneId): List<Item> {
        val today = Instant.ofEpochSecond(now).atZone(zone).toLocalDate()
        return items.filter { (it.day(zone) == today && (it.allDay || maxOf(it.end, it.at + 60) > now)) || (it.late && !it.done) }
    }

    fun withDone(id: String, done: Boolean) = copy(items = items.map { if (it.id == id) it.copy(done = done) else it },
        anytime = anytime.map { if (it.id == id) it.copy(done = done) else it })

    companion object {
        val EMPTY = Agenda(0, "", emptyList(), emptyList(), emptyList())

        fun item(o: JSONObject) = Item(
            id = o.optString("id"), kind = o.optString("k", "ema"), title = o.optString("title", "Reminder"),
            at = o.optLong("at", 0), mins = o.optInt("mins", 0), cat = o.optString("cat", ""),
            allDay = o.optBoolean("allday", false), done = o.optBoolean("done", false), late = o.optBoolean("late", false),
        )

        fun parse(j: JSONObject): Agenda {
            fun list(a: JSONArray?) = (0 until (a?.length() ?: 0)).mapNotNull { a!!.optJSONObject(it) }
            return Agenda(
                sentAt = j.optLong("at", 0), name = j.optString("name", ""),
                items = list(j.optJSONArray("items")).map(::item).sortedWith(compareBy({ it.at }, { !it.allDay })),
                anytime = list(j.optJSONArray("anytime")).map(::item),
                soon = list(j.optJSONArray("soon")).mapNotNull { o ->
                    runCatching { Soon(o.optString("title"), LocalDate.parse(o.optString("date")), o.optString("kind")) }.getOrNull()
                },
            )
        }
    }
}

object Fmt {
    private val hm24 = DateTimeFormatter.ofPattern("HH:mm", Locale.ENGLISH)
    private val hm12 = DateTimeFormatter.ofPattern("h:mm a", Locale.ENGLISH)
    fun time(at: Long, zone: ZoneId, h24: Boolean = true): String =
        Instant.ofEpochSecond(at).atZone(zone).format(if (h24) hm24 else hm12)

    /** "in 5 min", "in 1 h 20 min", "now" */
    fun until(secs: Long): String {
        if (secs < 60) return "now"
        val m = (secs + 59) / 60
        if (m < 60) return "in $m min"
        val h = m / 60
        val r = m % 60
        if (h < 24) return if (r == 0L) "in $h h" else "in $h h $r min"
        val d = (h + 12) / 24
        return if (d == 1L) "tomorrow" else "in $d days"
    }

    fun dayWord(day: LocalDate, today: LocalDate): String = when (day.toEpochDay() - today.toEpochDay()) {
        0L -> "today"
        1L -> "tomorrow"
        -1L -> "yesterday"
        in 2..6 -> day.dayOfWeek.getDisplayName(java.time.format.TextStyle.FULL, Locale.ENGLISH)
        else -> day.format(DateTimeFormatter.ofPattern("d MMM", Locale.ENGLISH))
    }

    fun daysLeft(day: LocalDate, today: LocalDate): String {
        val n = day.toEpochDay() - today.toEpochDay()
        return when {
            n <= 0 -> "today"
            n == 1L -> "tomorrow"
            else -> "in $n days"
        }
    }

    fun mins(m: Int): String = if (m < 60) "${m}m" else if (m % 60 == 0) "${m / 60}h" else "${m / 60}h ${m % 60}m"

    fun group(n: Long): String = String.format(Locale.ENGLISH, "%,d", n)
}
