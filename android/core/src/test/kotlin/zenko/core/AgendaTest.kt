package zenko.core

import java.time.LocalDate
import java.time.ZoneId
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue
import org.json.JSONArray
import org.json.JSONObject

class AgendaTest {
    private val zone = ZoneId.of("Asia/Kolkata")
    private val off = 19800L
    private fun local(day: Long, h: Int, m: Int) = (20797 + day) * 86400 + h * 3600 + m * 60 - off
    private val now = local(0, 14, 30) // Thu 2026-12-10 14:30 IST

    private fun item(id: String, k: String, title: String, at: Long, mins: Int = 0, cat: String = "", done: Boolean = false, allday: Boolean = false) =
        JSONObject().put("id", id).put("k", k).put("title", title).put("at", at).put("mins", mins).put("cat", cat).put("done", done).put("allday", allday)

    private val agenda = Agenda.parse(JSONObject().put("t", "agenda").put("at", now).put("name", "Anya")
        .put("items", JSONArray(listOf(
            item("tt:b:2026-12-10", "block", "Bio HL revision", local(0, 14, 0), 60, "study"),
            item("ema:e1", "ema", "Call mum", local(0, 19, 0)),
            item("tt:x:2026-12-10", "block", "Breakfast", local(0, 8, 0), 20, done = true),
            item("dl:c", "deadline", "Chem IA draft", local(2, 0, 0), cat = "IA", allday = true),
            item("dl:m", "deadline", "Maths test", local(5, 8, 30), cat = "Test"),
            item("tt:g:2026-12-11", "block", "Gym", local(1, 18, 0), 45),
        )))
        .put("anytime", JSONArray().put(JSONObject().put("id", "ema:w").put("k", "ema").put("title", "Water plants")))
        .put("soon", JSONArray().put(JSONObject().put("title", "Mock exams").put("date", "2027-01-20").put("kind", "Exam"))))

    @Test
    fun parsesAndFinds() {
        assertEquals(6, agenda.items.size)
        assertEquals("Anya", agenda.name)
        assertEquals("Bio HL revision", agenda.current(now)?.title)
        assertEquals("Call mum", agenda.next(now)?.title)
        assertEquals(listOf("Bio HL revision", "Call mum"), agenda.upcomingToday(now, zone).map { it.title })
        assertEquals(LocalDate.parse("2027-01-20"), agenda.soon[0].date)
        assertTrue(agenda.withDone("ema:e1", true).items.first { it.id == "ema:e1" }.done)
        assertEquals("in 4 h 30 min", Fmt.until(local(0, 19, 0) - now))
        assertEquals("now", Fmt.until(30))
        assertEquals("tomorrow", Fmt.until(86400 + 3000))
        assertEquals("1h 30m", Fmt.mins(90))
    }

    @Test
    fun rings() {
        val r = Rings.plan(agenda, now, zone)
        assertEquals(listOf("ema:e1", "tt:g:2026-12-11", "dl:c#am"), r.map { it.key })
        assertEquals(local(2, 7, 30), r.last().at)
        val far = Rings.plan(agenda, now, zone, horizonDays = 6)
        assertEquals(listOf("dl:m#1h", "dl:m"), far.takeLast(2).map { it.key })
        assertEquals(local(5, 7, 30), far[far.size - 2].at)
    }

    @Test
    fun answers() {
        val health = listOf(
            HealthDay(LocalDate.parse("2026-12-10"), steps = 8241, sleepMin = 432, sleepStart = local(-1, 23, 10), sleepEnd = local(0, 6, 22),
                deep = 70, rem = 90, light = 250, awake = 22, rhr = 58, hrAvg = 72, hrMin = 52, hrMax = 141, kcal = 2140,
                workouts = listOf(Workout("Running", 32, 310, local(0, 7, 0)))),
        )
        val a = Answers(agenda, health, zone)
        assertEquals("Right now it's Bio HL revision until 15:00. Next: Call mum at 19:00 (in 4 h 30 min).", a.local("what's next?", now))
        assertEquals("Still today: 14:00 Bio HL revision (1h); 19:00 Call mum", a.local("what's left today", now))
        assertEquals("Tomorrow: 18:00 Gym (45m)", a.local("What do I have tomorrow?", now))
        assertEquals("Maths test: Tuesday at 08:30.", a.local("when is my maths test", now))
        assertEquals("Chem IA draft: Saturday.", a.local("when's the chem IA due", now))
        assertEquals("Mock exams: 20 Jan (in 41 days).", a.local("when are mock exams", now))
        assertEquals("Last night you slept 7h 12m: a good night, 37% deep and REM, from 23:10 to 06:22.", a.local("how did I sleep", now))
        assertEquals("8,241 steps today. Ganbatte!", a.local("steps", now))
        assertTrue(a.local("heart rate?", now)!!.startsWith("Resting heart rate 58 bpm"))
        assertNull(a.local("explain photosynthesis", now))
        assertNull(a.local("when is the heat death of the universe", now))
        val ctx = a.context(now)
        assertTrue("Today's plan: 08:00 Breakfast (20m) [done]" in ctx, ctx)
        assertTrue("Mock exams (Exam) 2027-01-20" in ctx, ctx)
    }

    @Test
    fun ntfyAndHealthMessage() {
        val key = ByteArray(32) { 3 }
        val old = Crypto.seal(key, JSONObject().put("t", "agenda").put("at", 5).put("name", "old"))
        val new = Crypto.seal(key, JSONObject().put("t", "agenda").put("at", 9).put("name", "new"))
        val body = listOf(
            JSONObject().put("event", "open").put("id", "o"),
            JSONObject().put("event", "message").put("id", "a").put("time", 100).put("message", new),
            JSONObject().put("event", "message").put("id", "b").put("time", 200).put("message", old),
            JSONObject().put("event", "message").put("id", "c").put("time", 300).put("message", "spam"),
        ).joinToString("\n")
        val msgs = Ntfy.parse(body)
        assertEquals(3, msgs.size)
        val (m, a) = assertNotNull(Ntfy.latestAgenda(key, msgs))
        assertEquals("new", a.name)
        assertEquals("a", m.id)
        val h = HealthDay.message(listOf(HealthDay(LocalDate.parse("2026-12-10"), steps = 5), HealthDay(LocalDate.parse("2026-12-09"))))
        assertEquals("""{"t":"health","days":[{"d":"2026-12-10","steps":5}]}""", h.toString())
        assertEquals(5L, HealthDay.parse(h.getJSONArray("days").getJSONObject(0))!!.steps)
    }
}
