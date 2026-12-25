package zenko.phone

import android.content.Context
import android.content.SharedPreferences
import java.time.LocalDate
import kotlinx.coroutines.flow.MutableStateFlow
import org.json.JSONArray
import org.json.JSONObject
import zenko.core.Agenda
import zenko.core.HealthDay
import zenko.core.Pairing

/** everything the phone keeps: the pairing, the last agenda, Fitbit days, chat, settings. One place, observable. */
class Store private constructor(ctx: Context) {
    private val p: SharedPreferences = ctx.getSharedPreferences("zenko", Context.MODE_PRIVATE)

    val agenda = MutableStateFlow(loadAgenda())
    val health = MutableStateFlow(loadHealth())
    val pairing = MutableStateFlow(Pairing.parse(p.getString("pair", "") ?: ""))
    val chat = MutableStateFlow(loadChat())
    val settings = MutableStateFlow(Settings.read(p))
    val syncedAt = MutableStateFlow(p.getLong("synced_at", 0))
    val syncError = MutableStateFlow("")

    var since: String
        get() = p.getString("since", "") ?: ""
        set(v) = p.edit().putString("since", v).apply()

    fun pair(code: String): Boolean {
        val pr = Pairing.parse(code) ?: return false
        p.edit().putString("pair", code.trim()).remove("since").putBoolean("hello", false).apply()
        pairing.value = pr
        return true
    }

    fun unpair() {
        p.edit().remove("pair").remove("since").apply()
        pairing.value = null
    }

    val pairCode: String get() = p.getString("pair", "") ?: ""

    var askedNotify: Boolean
        get() = p.getBoolean("asked_notify", false)
        set(v) = p.edit().putBoolean("asked_notify", v).apply()

    private fun loadAgenda(): Agenda = p.getString("agenda", null)?.let {
        runCatching { applyDone(Agenda.parse(JSONObject(it))) }.getOrNull()
    } ?: Agenda.EMPTY

    /** ticks made on the phone stay ticked until the laptop's next agenda agrees (or forgets the item) */
    private fun applyDone(a: Agenda): Agenda {
        var out = a
        for (id in doneSet()) out = out.withDone(id, true)
        return out
    }

    fun doneSet(): Set<String> = p.getStringSet("done", emptySet()) ?: emptySet()

    /** from the page, or from the laptop while the app is closed; the newer one counts */
    @Synchronized fun saveAgenda(json: JSONObject) {
        val a = Agenda.parse(json)
        if (a.sentAt < agenda.value.sentAt) return
        // forget local ticks the laptop already knows about (or that are no longer there)
        val keep = doneSet().filter { id -> a.items.any { it.id == id && !it.done } || a.anytime.any { it.id == id && !it.done } }.toSet()
        p.edit().putString("agenda", json.toString()).putStringSet("done", keep).apply()
        agenda.value = applyDone(a)
    }

    @Synchronized fun markDone(id: String) {
        p.edit().putStringSet("done", doneSet() + id).putStringSet("ticks", ticks() + id).apply()
        agenda.value = agenda.value.withDone(id, true)
    }

    private fun ticks(): Set<String> = p.getStringSet("ticks", emptySet()) ?: emptySet()

    /** what was ticked outside the page since it last asked */
    @Synchronized fun takeTicks(): List<String> = ticks().toList().also { if (it.isNotEmpty()) p.edit().remove("ticks").apply() }

    fun touchSynced(ok: Boolean, err: String = "") {
        if (ok) {
            val t = System.currentTimeMillis() / 1000
            p.edit().putLong("synced_at", t).apply()
            syncedAt.value = t
        }
        syncError.value = err
    }

    private fun loadHealth(): List<HealthDay> = runCatching {
        val a = JSONArray(p.getString("health", "[]"))
        (0 until a.length()).mapNotNull { HealthDay.parse(a.getJSONObject(it)) }.sortedBy { it.day }
    }.getOrDefault(emptyList())

    fun saveHealth(days: List<HealthDay>) {
        val m = (health.value.associateBy { it.day } + days.associateBy { it.day })
            .filterKeys { it >= LocalDate.now().minusDays(30) }.values.sortedBy { it.day }
        p.edit().putString("health", JSONArray(m.map { it.toJson() }).toString()).apply()
        health.value = m
    }

    var healthSentAt: Long
        get() = p.getLong("health_sent", 0)
        set(v) = p.edit().putLong("health_sent", v).apply()

    var helloSent: Boolean
        get() = p.getBoolean("hello", false)
        set(v) = p.edit().putBoolean("hello", v).apply()

    data class Msg(val me: Boolean, val text: String)

    private fun loadChat(): List<Msg> = runCatching {
        val a = JSONArray(p.getString("chat", "[]"))
        (0 until a.length()).map { a.getJSONObject(it).let { o -> Msg(o.getBoolean("me"), o.getString("t")) } }
    }.getOrDefault(emptyList())

    fun addChat(m: Msg) {
        val l = (chat.value + m).takeLast(40)
        p.edit().putString("chat", JSONArray(l.map { JSONObject().put("me", it.me).put("t", it.text) }).toString()).apply()
        chat.value = l
    }

    fun clearChat() {
        p.edit().remove("chat").apply()
        chat.value = emptyList()
    }

    fun update(f: (Settings) -> Settings) {
        val s = f(settings.value)
        s.write(p)
        settings.value = s
    }

    companion object {
        @Volatile private var inst: Store? = null
        fun get(ctx: Context): Store = inst ?: synchronized(this) { inst ?: Store(ctx.applicationContext).also { inst = it } }
    }
}

data class Settings(
    val h24: Boolean = true,
    val nightFrom: Int = 22 * 60 + 30, // minutes past midnight
    val nightTo: Int = 6 * 60 + 30,
    val autoBedside: Boolean = false, // opening the app while charging goes straight to the bedside clock
    val nightRed: Boolean = true,
    val stepGoal: Int = 8000,
    val rings: Boolean = true, // notifications for blocks, reminders and deadlines
) {
    fun isNight(minuteOfDay: Int) =
        if (nightFrom <= nightTo) minuteOfDay in nightFrom until nightTo else minuteOfDay >= nightFrom || minuteOfDay < nightTo

    fun write(p: SharedPreferences) = p.edit().putBoolean("s_h24", h24).putInt("s_nf", nightFrom).putInt("s_nt", nightTo)
        .putBoolean("s_auto", autoBedside).putBoolean("s_red", nightRed).putInt("s_goal", stepGoal).putBoolean("s_rings", rings).apply()

    companion object {
        fun read(p: SharedPreferences) = Settings(
            p.getBoolean("s_h24", true), p.getInt("s_nf", 22 * 60 + 30), p.getInt("s_nt", 6 * 60 + 30),
            p.getBoolean("s_auto", false), p.getBoolean("s_red", true), p.getInt("s_goal", 8000), p.getBoolean("s_rings", true),
        )
    }
}
