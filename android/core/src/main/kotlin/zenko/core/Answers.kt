package zenko.core

import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId

/**
 * Small questions answered on the phone from what it already knows (the plan and the Fitbit data). Anything else
 * goes to the online brain (Gemini) with this same knowledge as context, see [context].
 */
class Answers(private val agenda: Agenda, private val health: List<HealthDay>, private val zone: ZoneId, private val h24: Boolean = true) {

    private fun t(at: Long) = Fmt.time(at, zone, h24)
    private fun today(now: Long) = Instant.ofEpochSecond(now).atZone(zone).toLocalDate()

    private fun line(i: Item, now: Long): String = when {
        i.allDay -> "${i.title} (${i.cat.ifBlank { "due" }}, all day)"
        i.kind == "block" -> "${t(i.at)} ${i.title} (${Fmt.mins(i.mins)})"
        else -> "${t(i.at)} ${i.title}"
    }

    private fun dayList(day: LocalDate, now: Long, onlyLeft: Boolean): List<Item> =
        agenda.items.filter { it.day(zone) == day && !it.done && (!onlyLeft || it.allDay || maxOf(it.end, it.at + 60) > now) }

    fun local(q: String, now: Long): String? {
        val s = q.lowercase().trim().trimEnd('?', '!', '.').trim()
        if (s.isEmpty()) return "Kon? Ask me what's next, what's on today, or how you slept~"
        val today = today(now)
        if (Regex("^(hi|hello|hey|kon|konnichiwa|ohayo|good (morning|night|evening))\\b").containsMatchIn(s)) {
            val nx = agenda.next(now)
            return "Kon kon~ " + (nx?.let { "Next up: ${it.title} at ${t(it.at)}." } ?: "Nothing else is planned today. Rest well!")
        }
        if (Regex("\\b(what time is it|time now|current time)\\b").containsMatchIn(s)) return "It's ${t(now)}~"
        if (Regex("\\b(what'?s|whats|what is) next\\b|^next\\b|\\bwhat now\\b|\\bwhat should i do( now)?\\b|\\bup next\\b").containsMatchIn(s)) {
            val cur = agenda.current(now)
            val nx = agenda.next(now)
            val parts = mutableListOf<String>()
            if (cur != null) parts += "Right now it's ${cur.title} until ${t(cur.end)}."
            if (nx != null) parts += "Next: ${nx.title} at ${t(nx.at)} (${Fmt.until(nx.at - now)})."
            return if (parts.isEmpty()) "Nothing else is planned. A good time to rest, kon~" else parts.joinToString(" ")
        }
        val tomorrow = Regex("\\btomorrow\\b").containsMatchIn(s)
        if (Regex("\\b(today|tonight|tomorrow|my day|schedule|plan|agenda|left to do|to ?do)\\b").containsMatchIn(s) &&
            !Regex("^when\\b").containsMatchIn(s)
        ) {
            val day = if (tomorrow) today.plusDays(1) else today
            val l = dayList(day, now, !tomorrow)
            val word = if (tomorrow) "Tomorrow" else "Still today"
            return if (l.isEmpty()) (if (tomorrow) "Tomorrow is free so far~" else "That's everything for today. Otsukare!")
            else "$word: " + l.take(8).joinToString("; ") { line(it, now) } + if (l.size > 8) " (+${l.size - 8} more)" else ""
        }
        if (Regex("\\b(sleep|slept|bed ?time|woke)\\b").containsMatchIn(s)) {
            val d = health.filter { it.sleepMin > 0 }.maxByOrNull { it.day } ?: return "I don't have any sleep from your Fitbit yet. Open the Health tab to let me read it~"
            val w = if (d.day == today) "Last night" else "On ${Fmt.dayWord(d.day, today)}"
            return "$w you slept ${Fmt.mins(d.sleepMin)}: ${sleepWords(d)}" +
                (if (d.sleepStart > 0) ", from ${t(d.sleepStart)} to ${t(d.sleepEnd)}." else ".")
        }
        if (Regex("\\b(steps?|walked|walk)\\b").containsMatchIn(s)) {
            val d = health.firstOrNull { it.day == today }
            return if (d == null || d.steps == 0L) "No steps from your Fitbit yet today~" else "${Fmt.group(d.steps)} steps today. Ganbatte!"
        }
        if (Regex("\\b(heart|pulse|bpm|resting)\\b").containsMatchIn(s)) {
            val d = health.filter { it.rhr > 0 || it.hrAvg > 0 }.maxByOrNull { it.day } ?: return "No heart rate from your Fitbit yet~"
            return buildString {
                append("Resting heart rate ")
                append(if (d.rhr > 0) "${d.rhr} bpm" else "not measured")
                if (d.hrAvg > 0) append(", average ${d.hrAvg} bpm (${d.hrMin}-${d.hrMax})")
                append(" ${Fmt.dayWord(d.day, today)}.")
            }
        }
        if (Regex("\\b(workout|exercise|gym|trained|calories|kcal)\\b").containsMatchIn(s)) {
            val d = health.firstOrNull { it.day == today }
            val w = health.flatMap { h -> h.workouts.map { h.day to it } }.maxByOrNull { it.second.start }
            val parts = mutableListOf<String>()
            if (d != null && d.kcal > 0) parts += "${Fmt.group(d.kcal.toLong())} kcal burned today"
            if (w != null) parts += "last workout: ${w.second.type}, ${Fmt.mins(w.second.mins)} ${Fmt.dayWord(w.first, today)}"
            if (parts.isNotEmpty()) return parts.joinToString("; ").replaceFirstChar { it.uppercase() } + "."
        }
        Regex("^(when(?:'s| is| are| do i have| does)?|what time(?:'s| is)?)\\s+(?:my |the |a )?(.+)$").find(s)?.let { m ->
            val words = m.groupValues[2].split(Regex("\\W+")).filter { it.length > 2 && it !in STOP }
            if (words.isEmpty()) return null
            fun score(title: String) = words.count { w -> title.lowercase().contains(w) }
            val hit = agenda.items.filter { !it.done && (it.allDay || it.end > now) }.maxByOrNull { score(it.title) * 100000L - (it.at - now) / 60 }
                ?.takeIf { score(it.title) > 0 }
            val far = agenda.soon.maxByOrNull { score(it.title) }?.takeIf { score(it.title) > 0 }
            if (hit != null) {
                val d = hit.day(zone)
                return "${hit.title}: ${Fmt.dayWord(d, today)}" + (if (hit.allDay) "" else " at ${t(hit.at)}") +
                    if (d == today && !hit.allDay) " (${Fmt.until(hit.at - now)})." else "."
            }
            if (far != null) return "${far.title}: ${Fmt.dayWord(far.date, today)} (${Fmt.daysLeft(far.date, today)})."
            return null
        }
        return null
    }

    /** what Gemini is told before the question */
    fun context(now: Long): String {
        val today = today(now)
        val sb = StringBuilder()
        sb.append("Now: ${today.dayOfWeek} $today ${t(now)}.\n")
        for (k in 0..1) {
            val day = today.plusDays(k.toLong())
            val l = agenda.items.filter { it.day(zone) == day }
            sb.append(if (k == 0) "Today's plan: " else "Tomorrow's plan: ")
            sb.append(if (l.isEmpty()) "nothing" else l.joinToString("; ") { line(it, now) + if (it.done) " [done]" else "" }).append('\n')
        }
        if (agenda.anytime.isNotEmpty()) sb.append("Anytime reminders: ").append(agenda.anytime.joinToString("; ") { it.title }).append('\n')
        val soon = agenda.items.filter { it.kind == "deadline" && it.day(zone) > today.plusDays(1) }.map { "${it.title} (${it.cat}) ${it.day(zone)}" } +
            agenda.soon.map { "${it.title} (${it.kind}) ${it.date}" }
        if (soon.isNotEmpty()) sb.append("Coming deadlines/exams: ").append(soon.joinToString("; ")).append('\n')
        health.sortedByDescending { it.day }.take(3).forEach { d ->
            sb.append("Health ${d.day}: ")
            val p = mutableListOf<String>()
            if (d.steps > 0) p += "${d.steps} steps"
            if (d.sleepMin > 0) p += "slept ${Fmt.mins(d.sleepMin)} (deep ${d.deep}m, REM ${d.rem}m)"
            if (d.rhr > 0) p += "resting HR ${d.rhr}"
            if (d.kcal > 0) p += "${d.kcal} kcal"
            d.workouts.forEach { p += "${it.type} ${it.mins}m" }
            sb.append(if (p.isEmpty()) "no data" else p.joinToString(", ")).append('\n')
        }
        return sb.toString()
    }

    companion object {
        private val STOP = setOf("the", "my", "next", "have", "does", "due", "and", "for", "about")

        fun system(name: String): String =
            "You are Zenko, a gentle fox spirit (a zenko who serves Inari) living on ${name.ifBlank { "your friend" }}'s phone as their " +
                "bedside clock companion. The phone is only for sleep, exercise and reminders, so keep study talk brief and " +
                "point them to the laptop for real study. Answer in 1 to 3 short sentences, warm and clear, in your own " +
                "cute voice (an occasional 'Kon!'), never copying the user's slang. The user is an IB Diploma student: " +
                "use official IB terms (IA, EE, TOK, Paper 1/2/3, HL/SL) correctly. Use the facts below; if something isn't " +
                "in them, say you don't know rather than guessing."
    }
}
