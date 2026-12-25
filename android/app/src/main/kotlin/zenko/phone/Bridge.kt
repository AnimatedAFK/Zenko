package zenko.phone

import android.webkit.JavascriptInterface
import androidx.core.app.NotificationManagerCompat
import androidx.health.connect.client.HealthConnectClient
import java.lang.ref.WeakReference
import java.time.ZoneId
import kotlinx.coroutines.launch
import org.json.JSONArray
import org.json.JSONObject
import zenko.core.Agenda
import zenko.core.Answers
import zenko.phone.ui.MainActivity

/**
 * window.ZenkoApp: what the phone itself does for the page (website/js/phone.js). Called on the WebView's own
 * thread, so nothing here waits for the network or for Health Connect; answers that take time come back through
 * ZenkoPhone.on(). The page keeps the plan and talks to the laptop; it hands the next days over as an agenda.
 */
class Bridge(a: MainActivity) {
    private val ref = WeakReference(a)
    private val ctx = a.applicationContext
    private val st = Store.get(ctx)
    @Volatile private var health = "none"

    /** looks again at what is allowed (after a permission question, or coming back to the app) */
    fun refresh() {
        Sync.scope.launch {
            val now = when (HealthRepo.status(ctx)) {
                HealthConnectClient.SDK_AVAILABLE -> if (HealthRepo.granted(ctx).any { it in HealthRepo.PERMS }) "ok" else "ask"
                HealthConnectClient.SDK_UNAVAILABLE_PROVIDER_UPDATE_REQUIRED -> "install"
                else -> "none"
            }
            if (now != health) {
                health = now
                ref.get()?.tell("health", now)
            }
        }
    }

    @JavascriptInterface fun info(): String {
        val s = st.settings.value
        val p = st.pairing.value
        val bars = ref.get()?.bars ?: (0 to 0)
        return JSONObject().put("version", BuildConfig.VERSION_NAME).put("code", BuildConfig.VERSION_CODE)
            .put("health", health).put("notify", s.rings && NotificationManagerCompat.from(ctx).areNotificationsEnabled())
            .put("h24", s.h24).put("auto", s.autoBedside).put("red", s.nightRed).put("stepGoal", s.stepGoal)
            .put("top", bars.first).put("bottom", bars.second)
            .put("brain", p != null && p.geminiKey.isNotBlank()).put("pair", st.pairCode).toString()
    }

    @JavascriptInterface fun health(): String = JSONArray(st.health.value.map { it.toJson() }).toString()
    @JavascriptInterface fun askHealth() { ref.get()?.askHealth() }

    @JavascriptInterface fun chat(): String =
        JSONArray(st.chat.value.map { JSONObject().put("me", it.me).put("t", it.text) }).toString()
    @JavascriptInterface fun clearChat() = st.clearChat()

    @JavascriptInterface fun ask(q: String) {
        val t = q.trim().take(2000)
        if (t.isEmpty()) return
        val history = st.chat.value
        st.addChat(Store.Msg(true, t))
        Sync.scope.launch {
            val now = System.currentTimeMillis() / 1000
            val agenda = st.agenda.value
            val known = Answers(agenda, st.health.value, ZoneId.systemDefault(), st.settings.value.h24)
            val p = st.pairing.value
            val a = known.local(t, now)
                ?: if (p == null || p.geminiKey.isBlank()) "I can answer about your plan, sleep, steps and heart here. For anything else, turn on my online brain on the laptop (Settings) and link this phone again~"
                else Net.gemini(p.geminiKey, p.model, Answers.system(agenda.name) + "\n\n" + known.context(now), history, t)
            st.addChat(Store.Msg(false, a))
            ref.get()?.tell("answer", a)
        }
    }

    @JavascriptInterface fun scan() { ref.get()?.scan() }

    @JavascriptInterface fun setPair(code: String) {
        if (code.isBlank()) st.unpair() else if (code != st.pairCode && st.pair(code)) Sync.now(ctx)
    }

    /** the page's plan for the next days: the alarms, the bedside clock and Ask work from it with the app closed */
    @JavascriptInterface fun agenda(json: String) {
        val j = runCatching { JSONObject(json) }.getOrNull() ?: return
        st.saveAgenda(j)
        Alarms.reschedule(ctx)
        if (st.settings.value.rings && Agenda.parse(j).items.any { !it.done && !it.allDay }) ref.get()?.askNotify(false)
    }

    /** ids ticked on a notification or at the bedside since the page last asked */
    @JavascriptInterface fun takeDone(): String = JSONArray(st.takeTicks()).toString()

    @JavascriptInterface fun set(key: String, value: String) {
        val on = value == "1"
        when (key) {
            "notify" -> {
                st.update { it.copy(rings = on) }
                Alarms.reschedule(ctx)
                if (on) ref.get()?.askNotify(true)
            }
            "h24" -> { st.update { it.copy(h24 = on) }; Alarms.reschedule(ctx) }
            "auto" -> st.update { it.copy(autoBedside = on) }
            "red" -> st.update { it.copy(nightRed = on) }
            "steps" -> value.toIntOrNull()?.let { n -> st.update { it.copy(stepGoal = n.coerceIn(1000, 50000)) } }
        }
    }

    @JavascriptInterface fun bedside() { ref.get()?.openBedside() }
    @JavascriptInterface fun open(url: String) { ref.get()?.openUrl(url) }
    @JavascriptInterface fun save(name: String, text: String) { ref.get()?.save(name, text) }
    @JavascriptInterface fun haptic() { ref.get()?.haptic() }
}
