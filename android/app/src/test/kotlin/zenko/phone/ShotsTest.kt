package zenko.phone

import android.graphics.Bitmap
import android.graphics.Canvas
import android.os.Looper
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.runtime.CompositionLocalProvider
import java.time.Duration
import org.robolectric.Robolectric
import org.robolectric.Shadows.shadowOf
import androidx.test.core.app.ApplicationProvider
import androidx.test.ext.junit.runners.AndroidJUnit4
import java.io.File
import java.time.LocalDate
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import zenko.core.Crypto
import zenko.core.HealthDay
import zenko.core.Workout
import zenko.phone.ui.Bedside

/** renders the bedside clock with a made-up day into build/shots as PNGs (CI publishes them for review) */
@RunWith(AndroidJUnit4::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [34], application = android.app.Application::class)
class ShotsTest {

    private fun item(id: String, k: String, title: String, at: Long, mins: Int = 0, cat: String = "", done: Boolean = false) =
        JSONObject().put("id", id).put("k", k).put("title", title).put("at", at).put("mins", mins).put("cat", cat).put("done", done)

    @Before
    fun seed() {
        val st = Store.get(ApplicationProvider.getApplicationContext())
        val now = System.currentTimeMillis() / 1000
        val key = ByteArray(32)
        st.pair("ZENKO1:" + Crypto.b64(JSONObject().put("t", "zkTESTTESTTEST").put("k", Crypto.b64(key)).put("n", "Anoop").toString().toByteArray()))
        st.saveAgenda(JSONObject().put("t", "agenda").put("at", now).put("name", "Anoop").put("items", JSONArray(listOf(
            item("a", "block", "Bio HL: cell respiration", now - 1500, 60, "study"),
            item("b", "ema", "Call grandma", now + 3 * 3600),
            item("c", "block", "Gym: legs day", now + 5 * 3600, 45),
            item("d", "deadline", "Chem IA draft", now + 2 * 86400, 0, "IA"),
        ))).put("soon", JSONArray().put(JSONObject().put("title", "Mock exams").put("date", LocalDate.now().plusDays(40).toString()).put("kind", "Exam"))), "x")
        st.saveHealth(listOf(HealthDay(LocalDate.now(), steps = 6420, sleepMin = 431, sleepStart = now - 40000, sleepEnd = now - 14000,
            deep = 72, rem = 95, light = 240, awake = 24, rhr = 57, hrAvg = 71, hrMin = 52, hrMax = 138, kcal = 1980,
            workouts = listOf(Workout("Run", 32, 310, now - 30000)))))
    }

    private fun shot(name: String, night: Boolean, page: Int = 0, home: Boolean = false, unpaired: Boolean = false, settings: Boolean = false) {
        val st = Store.get(ApplicationProvider.getApplicationContext())
        st.update { it.copy(nightRed = night, nightFrom = 0, nightTo = 1439) }
        if (unpaired) st.unpair()
        val act = Robolectric.buildActivity(ComponentActivity::class.java).setup().get()
        act.setContent {
            CompositionLocalProvider(zenko.phone.ui.LocalStill provides true) {
                if (home) zenko.phone.ui.App(openBedside = {}, startSettings = settings) else Bedside(startPage = page)
            }
        }
        shadowOf(Looper.getMainLooper()).idleFor(Duration.ofSeconds(3))
        val v = act.window.decorView
        val bmp = Bitmap.createBitmap(v.width, v.height, Bitmap.Config.ARGB_8888)
        v.draw(Canvas(bmp))
        val out = File("build/shots").apply { mkdirs() }
        File(out, "$name.png").outputStream().use { bmp.compress(Bitmap.CompressFormat.PNG, 100, it) }
    }

    @Test @Config(qualifiers = "w892dp-h412dp-land-hdpi") fun bedside_landscape() = shot("bedside_landscape", false)
    @Test @Config(qualifiers = "w892dp-h412dp-land-hdpi") fun bedside_night() = shot("bedside_night", true)
    @Test @Config(qualifiers = "w892dp-h412dp-land-hdpi") fun bedside_health() = shot("bedside_health", false, 1)
    @Test @Config(qualifiers = "w412dp-h892dp-port-hdpi") fun bedside_portrait() = shot("bedside_portrait", false)
    @Test @Config(qualifiers = "w412dp-h892dp-port-hdpi") fun home_today() = shot("home_today", false, home = true)
    @Test @Config(qualifiers = "w412dp-h892dp-port-hdpi") fun pair_screen() = shot("pair_screen", false, home = true, unpaired = true)
    @Test @Config(qualifiers = "w412dp-h892dp-port-hdpi") fun settings() = shot("settings", false, home = true, settings = true)
}
