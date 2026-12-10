package zenko.phone.ui

import android.content.Context
import android.graphics.BitmapFactory
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.CutCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameMillis
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ColorFilter
import androidx.compose.ui.graphics.FilterQuality
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import org.json.JSONObject
import zenko.phone.R

/** the website's night-shrine palette (website/css/zenko.css) */
object Z {
    val obsidian = Color(0xFF06070B)
    val ink = Color(0xFF0B0D15)
    val ink2 = Color(0xFF10131F)
    val indigo = Color(0xFF161C38)
    val indigo2 = Color(0xFF222A52)
    val moon = Color(0xFFECE7DA)
    val moon2 = Color(0xFFC9C4B8)
    val silver = Color(0xFF8F97A8)
    val silver2 = Color(0xFF5D6476)
    val gold = Color(0xFFD4B16A)
    val goldHi = Color(0xFFF4E4B4)
    val goldLo = Color(0xFF8A6A2F)
    val crimson = Color(0xFF9B3034)
    val crimsonHi = Color(0xFFC4555A)
    val jade = Color(0xFF5E9E88)
    val jadeHi = Color(0xFF8FD0B8)
    val foxfire = Color(0xFF6FB8FF)
    val line = Color(0x47D4B16A)
    val line2 = Color(0x24D4B16A)
    val glass = Color(0x9E0C0E18)
    val nightRed = Color(0xFFB3262B)

    val metal = Brush.linearGradient(
        0f to Color(0xFF7D5E27), 0.18f to Color(0xFFC9A45C), 0.31f to Color(0xFFF6E6B5), 0.45f to Color(0xFFB48C42),
        0.62f to Color(0xFFE7CF8F), 0.8f to Color(0xFF8A6A2F), 1f to Color(0xFFD6B874),
        start = Offset(0f, 0f), end = Offset(900f, 420f),
    )

    val display = FontFamily(Font(R.font.zenko_display), Font(R.font.zenko_display_italic, style = FontStyle.Italic))
    val sans = FontFamily(
        Font(R.font.zenko_sans_light, FontWeight.Light), Font(R.font.zenko_sans, FontWeight.Normal),
        Font(R.font.zenko_sans_medium, FontWeight.Medium),
    )

    fun label(c: Color = gold) = TextStyle(fontFamily = sans, fontSize = 11.sp, letterSpacing = 2.6.sp, color = c, fontWeight = FontWeight.Medium)
    fun body(c: Color = moon) = TextStyle(fontFamily = sans, fontSize = 15.sp, lineHeight = 22.sp, color = c)
    fun title(c: Color = moon, size: Int = 26) = TextStyle(fontFamily = display, fontSize = size.sp, lineHeight = (size * 1.15).sp, color = c)
}

val CardShape = CutCornerShape(10.dp)

/** true in screenshot tests: no endless animation or sync loops, so the screen can settle */
val LocalStill = androidx.compose.runtime.staticCompositionLocalOf { false }

/** a lacquer card: glass, a hairline of gold, chamfered corners like the website's */
@Composable
fun Card(modifier: Modifier = Modifier, accent: Boolean = false, content: @Composable BoxScope.() -> Unit) {
    Box(
        modifier
            .background(Brush.verticalGradient(listOf(Color(0xE6141831), Color(0xE60D101C))), CardShape)
            .border(1.dp, if (accent) Z.gold.copy(alpha = .55f) else Z.line2, CardShape)
            .padding(18.dp),
        content = content,
    )
}

// ------------------------------------------------------------------------------------------------ Zenko's sprite

/** her real frames, exported from the desktop sprite engine (examples/phone_art.rs) */
class FoxStrip(val bmp: ImageBitmap, val w: Int, val h: Int, val frames: Int, val ms: Int, val dot: Int, val ink: Color, val plaque: List<IntArray?>)

object FoxArt {
    private val cache = HashMap<String, FoxStrip>()
    // FONT35 from the desktop app (lib.rs): the plaque clock's 3x5 glyphs
    private val GLYPHS = mapOf(
        '0' to listOf("###", "#.#", "#.#", "#.#", "###"), '1' to listOf(".#.", "##.", ".#.", ".#.", "###"),
        '2' to listOf("###", "..#", "###", "#..", "###"), '3' to listOf("###", "..#", "###", "..#", "###"),
        '4' to listOf("#.#", "#.#", "###", "..#", "..#"), '5' to listOf("###", "#..", "###", "..#", "###"),
        '6' to listOf("###", "#..", "###", "#.#", "###"), '7' to listOf("###", "..#", "..#", "..#", "..#"),
        '8' to listOf("###", "#.#", "###", "#.#", "###"), '9' to listOf("###", "#.#", "###", "..#", "###"),
        ':' to listOf(".", "#", ".", "#", "."),
    )

    fun load(ctx: Context, name: String): FoxStrip = cache.getOrPut(name) {
        val meta = JSONObject(ctx.resources.openRawResource(R.raw.fox_frames).bufferedReader().readText()).getJSONObject(name)
        val id = when (name) {
            "fox_sleep" -> R.drawable.fox_sleep
            "fox_happy" -> R.drawable.fox_happy
            else -> R.drawable.fox_idle
        }
        val opts = BitmapFactory.Options().apply { inScaled = false }
        val bmp = BitmapFactory.decodeResource(ctx.resources, id, opts).asImageBitmap()
        val pl = meta.getJSONArray("plaque")
        FoxStrip(bmp, meta.getInt("w"), meta.getInt("h"), meta.getInt("frames"), meta.getInt("ms"), meta.getInt("dot"),
            Color(android.graphics.Color.parseColor(meta.getString("ink"))),
            (0 until pl.length()).map { i -> pl.optJSONArray(i)?.let { intArrayOf(it.getInt(0), it.getInt(1)) } })
    }

    /** the plaque's 17-column window, as zenko.py's draw_belly centres it */
    fun columns(text: String): List<BooleanArray?> {
        val cols = mutableListOf<BooleanArray>()
        for (ch in text) {
            val g = GLYPHS[ch] ?: continue
            for (cx in g[0].indices) cols += BooleanArray(5) { r -> g[r][cx] == '#' }
            cols += BooleanArray(5)
        }
        if (cols.isNotEmpty()) cols.removeAt(cols.size - 1)
        val pad = ((17 - cols.size) / 2).coerceAtLeast(0)
        return List(pad) { null } + cols
    }
}

/**
 * Zenko, animated, pixel-crisp. `plaque` is the text on her ema (the live time); `tint` turns her into a
 * single-colour silhouette (the bedside's night red).
 */
@Composable
fun Fox(name: String, modifier: Modifier, plaque: String? = null, tint: Color? = null, alpha: Float = 1f) {
    val ctx = LocalContext.current
    val strip = remember(name) { FoxArt.load(ctx, name) }
    var t by remember { mutableLongStateOf(0L) }
    val still = LocalStill.current
    LaunchedEffect(name) { if (!still) while (true) withFrameMillis { t = it } }
    val frame = ((t / strip.ms) % strip.frames).toInt()
    val cols = remember(plaque) { plaque?.let { FoxArt.columns(it) } }
    Canvas(modifier) {
        val scale = minOf(size.width / strip.w, size.height / strip.h)
        val dw = strip.w * scale
        val dh = strip.h * scale
        val ox = (size.width - dw) / 2
        val oy = size.height - dh
        drawImage(
            strip.bmp, srcOffset = IntOffset(frame * strip.w, 0), srcSize = IntSize(strip.w, strip.h),
            dstOffset = IntOffset(ox.toInt(), oy.toInt()), dstSize = IntSize(dw.toInt(), dh.toInt()),
            alpha = alpha, filterQuality = FilterQuality.None,
            colorFilter = tint?.let { ColorFilter.tint(it, androidx.compose.ui.graphics.BlendMode.SrcIn) },
        )
        val at = strip.plaque.getOrNull(frame)
        if (cols != null && at != null) {
            val d = strip.dot * scale
            for ((i, col) in cols.withIndex()) {
                if (col == null || i >= 17) continue
                for (r in 0 until 5) if (col[r]) drawRect(
                    tint ?: strip.ink, Offset(ox + at[0] * scale + i * d, oy + at[1] * scale + r * d), Size(d, d), alpha = alpha,
                )
            }
        }
    }
}
