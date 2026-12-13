package zenko.core

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue
import org.json.JSONArray
import org.json.JSONObject

class RemoteTest {
    /** exactly what ZenkoRust's phone::status makes (see RUST_REWRITE/crates/zenko-desktop/tests/phone.rs) */
    private val running = JSONObject("""{"t":"status","v":1,"at":1800000000,
        "s":{"task":"Bio HL","planned":1500,"elapsed":61,"paused":false,"dist":3,"ref":"tt:abc:2026-12-12"},
        "brk":null,"lock":1800000500,"today":3600}""")

    @Test
    fun parsesTheLaptopsStatus() {
        val r = Remote.parse(running)
        assertTrue(r.focusing)
        assertEquals("Bio HL", r.task)
        assertEquals("tt:abc:2026-12-12", r.ref)
        assertEquals(1500 - 61, r.left(1800000000))
        assertEquals(1500 - 71, r.left(1800000010), "counts on by itself")
        assertEquals(0, r.left(1800009999))
        assertEquals(3600 + 71, r.todayNow(1800000010))
        assertTrue(r.locked(1800000100))
        assertFalse(r.onBreak)
        val paused = Remote.parse(JSONObject(running.toString()).also { it.getJSONObject("s").put("paused", true) })
        assertEquals(1500 - 61, paused.left(1800000999), "a paused session stands still")
        val idle = Remote.parse(JSONObject("""{"t":"status","at":5,"s":null,"brk":{"planned":300,"elapsed":10},"lock":null,"today":0}"""))
        assertFalse(idle.focusing)
        assertTrue(idle.onBreak)
        assertEquals(280, idle.breakLeft(15))
        assertFalse(idle.locked(6))
        assertEquals("25:00", Remote.clock(1500))
        assertEquals("1:04:09", Remote.clock(3849))
    }

    @Test
    fun commands() {
        val s = Remote.cmd("start", ref = "tt:z9:2026-12-12", mins = 45)
        assertEquals(listOf("cmd", "start", "tt:z9:2026-12-12", "45"), listOf("t", "c", "ref", "mins").map { s.get(it).toString() })
        assertEquals(setOf("t", "c"), Remote.cmd("pause").keySet())
    }

    @Test
    fun theBigButton() {
        val now = 1_000_000L
        fun item(id: String, k: String, at: Long, mins: Int) = JSONObject().put("id", id).put("k", k).put("title", id).put("at", at).put("mins", mins)
        val a = Agenda.parse(JSONObject().put("items", JSONArray(listOf(item("tt:a", "block", now - 600, 60), item("tt:b", "block", now + 7200, 30)))))
        assertEquals(Primary.Start("tt:a", "tt:a", 50), Primary.of(Remote.IDLE, a, now))
        val soon = Agenda.parse(JSONObject().put("items", JSONArray(listOf(item("tt:b", "block", now + 600, 30)))))
        assertEquals(Primary.Start("tt:b", "tt:b", 30), Primary.of(Remote.IDLE, soon, now))
        val later = Agenda.parse(JSONObject().put("items", JSONArray(listOf(item("ema:x", "ema", now + 60, 0)))))
        assertEquals(Primary.Start(null, "Focus", 25), Primary.of(Remote.IDLE, later, now))
        val r = Remote.parse(running)
        assertEquals(Primary.Pause, Primary.of(r, a, now))
        assertEquals(Primary.Resume, Primary.of(r.copy(paused = true), a, now))
        assertEquals(Primary.EndBreak, Primary.of(r.copy(brkPlanned = 300), a, now))
    }
}
