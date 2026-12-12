package zenko.phone

import android.content.Context
import android.content.SharedPreferences
import java.time.LocalDate
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import org.json.JSONArray
import org.json.JSONObject
import zenko.core.Agenda
import zenko.core.HealthDay
import zenko.core.Pairing
import zenko.core.Remote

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

    /** the laptop's focus/break/lock-in state as last confirmed (or, for a few seconds after a tap, as predicted) */
    val remote = MutableStateFlow(loadRemote())
    /** phone clock (unix s) when the laptop last answered: a status means Zenko is running there */
    val laptopSeen = MutableStateFlow(p.getLong("laptop_seen", 0))
    /** a remote command on its way: (what, sent at); cleared when the laptop's answer arrives */
    val pending = MutableStateFlow<Pair<String, Long>?>(null)
    /** a short message for the remote ("Laptop didn't answer…"), shown as a toast */
    val toast = MutableStateFlow<String?>(null)
    private var confirmed: Remote = remote.value

    private fun loadRemote(): Remote = p.getString("remote", null)?.let { runCatching { Remote.parse(JSONObject(it)) }.getOrNull() } ?: Remote.IDLE

    /** a status from the laptop: the truth, replacing any prediction */
    fun saveRemote(json: JSONObject) {
        val r = Remote.parse(json)
        if (r.at < confirmed.at) return // an older message arriving late
        val seen = System.currentTimeMillis() / 1000
        p.edit().putString("remote", json.toString()).putLong("laptop_seen", seen).apply()
        confirmed = r
        remote.value = r
        laptopSeen.value = seen
        pending.value?.let { (_, at) -> if (r.at >= at - 2) pending.value = null }
    }

    /** what the screen shows right after a tap, before the laptop confirms */
    fun predict(r: Remote, what: String) {
        remote.value = r
        pending.value = what to System.currentTimeMillis() / 1000
    }

    /** the laptop never answered: back to what it last said */
    fun revert(msg: String) {
        remote.value = confirmed
        pending.value = null
        toast.value = msg
    }

    var since: String
        get() = p.getString("since", "") ?: ""
        set(v) = p.edit().putString("since", v).apply()

    fun pair(code: String): Boolean {
        val pr = Pairing.parse(code) ?: return false
        p.edit().putString("pair", code.trim()).remove("agenda").remove("since").putStringSet("done", emptySet()).apply()
        pairing.value = pr
        agenda.value = Agenda.EMPTY
        p.edit().remove("remote").remove("laptop_seen").apply()
        confirmed = Remote.IDLE
        remote.value = Remote.IDLE
        laptopSeen.value = 0
        return true
    }

    fun unpair() {
        p.edit().remove("pair").remove("agenda").remove("since").apply()
        pairing.value = null
        agenda.value = Agenda.EMPTY
    }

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

    fun saveAgenda(json: JSONObject, msgId: String) {
        val a = Agenda.parse(json)
        // forget local ticks the laptop already knows about (or that are no longer there)
        val keep = doneSet().filter { id -> a.items.any { it.id == id && !it.done } || a.anytime.any { it.id == id && !it.done } }.toSet()
        p.edit().putString("agenda", json.toString()).putString("since", msgId).putStringSet("done", keep).apply()
        agenda.value = applyDone(a)
    }

    fun markDone(id: String) {
        p.edit().putStringSet("done", doneSet() + id).apply()
        agenda.value = agenda.value.withDone(id, true)
    }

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
    val autoBedside: Boolean = true, // opening the app while charging goes straight to the bedside clock
    val nightRed: Boolean = true,
    val stepGoal: Int = 8000,
    val chime: Boolean = true,
) {
    fun isNight(minuteOfDay: Int) =
        if (nightFrom <= nightTo) minuteOfDay in nightFrom until nightTo else minuteOfDay >= nightFrom || minuteOfDay < nightTo

    fun write(p: SharedPreferences) = p.edit().putBoolean("s_h24", h24).putInt("s_nf", nightFrom).putInt("s_nt", nightTo)
        .putBoolean("s_auto", autoBedside).putBoolean("s_red", nightRed).putInt("s_goal", stepGoal).putBoolean("s_chime", chime).apply()

    companion object {
        fun read(p: SharedPreferences) = Settings(
            p.getBoolean("s_h24", true), p.getInt("s_nf", 22 * 60 + 30), p.getInt("s_nt", 6 * 60 + 30),
            p.getBoolean("s_auto", true), p.getBoolean("s_red", true), p.getInt("s_goal", 8000), p.getBoolean("s_chime", true),
        )
    }
}
