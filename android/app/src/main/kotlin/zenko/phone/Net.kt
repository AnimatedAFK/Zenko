package zenko.phone

import java.net.HttpURLConnection
import java.net.URL
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject
import zenko.core.Crypto
import zenko.core.Ntfy
import zenko.core.Pairing

object Net {
    private fun http(url: String, method: String = "GET", body: String? = null, headers: Map<String, String> = emptyMap(), timeout: Int = 20000): Pair<Int, String> {
        val c = URL(url).openConnection() as HttpURLConnection
        c.requestMethod = method
        c.connectTimeout = timeout
        c.readTimeout = timeout
        c.setRequestProperty("User-Agent", "Zenko-phone")
        headers.forEach { (k, v) -> c.setRequestProperty(k, v) }
        if (body != null) {
            c.doOutput = true
            c.outputStream.use { it.write(body.toByteArray()) }
        }
        val code = c.responseCode
        val text = (if (code < 400) c.inputStream else c.errorStream)?.bufferedReader()?.use { it.readText() } ?: ""
        c.disconnect()
        return code to text
    }

    /** what the laptop sent since the last message we saw: the newest agenda and newest status (each may be null) */
    class Pulled(val last: String?, val agenda: JSONObject?, val status: JSONObject?)

    suspend fun pull(p: Pairing, since: String): Pulled = withContext(Dispatchers.IO) {
        val (code, body) = http(Ntfy.pollUrl(p.toPhone, since.ifBlank { "12h" }))
        if (code >= 300) throw IllegalStateException("sync server said $code")
        val msgs = Ntfy.parse(body).sortedBy { it.time }
        val opened = msgs.mapNotNull { m -> Crypto.open(p.key, m.message) }
        Pulled(msgs.lastOrNull()?.id, opened.lastOrNull { it.optString("t") == "agenda" }, opened.lastOrNull { it.optString("t") == "status" })
    }

    /**
     * the live line while the app is open: ntfy's JSON stream of the laptop's topic. Each sealed message is handed
     * to [onMsg] with its id as it arrives (about a second after the laptop sends it). Returns when the line drops.
     */
    suspend fun stream(p: Pairing, since: String, onMsg: (String, JSONObject) -> Unit) = withContext(Dispatchers.IO) {
        val c = URL("${Ntfy.SERVER}/${p.toPhone}/json?since=${since.ifBlank { "1h" }}").openConnection() as HttpURLConnection
        c.connectTimeout = 15000
        c.readTimeout = 100_000 // ntfy sends a keepalive every 45 s
        c.setRequestProperty("User-Agent", "Zenko-phone")
        try {
            if (c.responseCode >= 300) throw IllegalStateException("sync server said ${c.responseCode}")
            c.inputStream.bufferedReader().use { r ->
                while (true) {
                    ensureActive()
                    val line = r.readLine() ?: break
                    val m = Ntfy.parse(line).firstOrNull() ?: continue
                    Crypto.open(p.key, m.message)?.let { onMsg(m.id, it) }
                }
            }
        } finally {
            c.disconnect()
        }
    }

    suspend fun send(p: Pairing, msg: JSONObject): Boolean = withContext(Dispatchers.IO) {
        runCatching { http(Ntfy.postUrl(p.fromPhone), "POST", Crypto.seal(p.key, msg), mapOf("Content-Type" to "text/plain")).first < 300 }
            .getOrDefault(false)
    }

    private val MODELS = listOf("gemini-flash-latest", "gemini-2.5-flash", "gemini-2.0-flash")

    /** one Gemini answer; the key came in the pairing code (Zenko's online brain on the laptop) */
    suspend fun gemini(key: String, model: String, system: String, history: List<Store.Msg>, q: String): String = withContext(Dispatchers.IO) {
        val contents = JSONArray()
        for (m in history.takeLast(8)) contents.put(JSONObject().put("role", if (m.me) "user" else "model").put("parts", JSONArray().put(JSONObject().put("text", m.text))))
        contents.put(JSONObject().put("role", "user").put("parts", JSONArray().put(JSONObject().put("text", q))))
        val body = JSONObject().put("contents", contents)
            .put("system_instruction", JSONObject().put("parts", JSONArray().put(JSONObject().put("text", system))))
            .put("generationConfig", JSONObject().put("temperature", 0.6).put("maxOutputTokens", 400))
        var last = "no model answered"
        for (mdl in (listOfNotNull(model.takeIf { it.isNotBlank() }) + MODELS).distinct()) {
            val (code, text) = runCatching {
                http("https://generativelanguage.googleapis.com/v1beta/models/$mdl:generateContent", "POST", body.toString(),
                    mapOf("Content-Type" to "application/json", "x-goog-api-key" to key), 30000)
            }.getOrElse { return@withContext "I couldn't reach the internet just now~ (${it.message})" }
            if (code == 404) { last = "model $mdl not found"; continue }
            if (code == 429) return@withContext "I've asked too many questions for now. Try again in a minute, kon~"
            if (code >= 300) { last = "HTTP $code"; continue }
            val parts = JSONObject(text).optJSONArray("candidates")?.optJSONObject(0)?.optJSONObject("content")?.optJSONArray("parts")
            val out = (0 until (parts?.length() ?: 0)).joinToString("") { parts!!.getJSONObject(it).optString("text") }.trim()
            if (out.isNotEmpty()) return@withContext out
        }
        "My online brain didn't answer ($last)."
    }
}
