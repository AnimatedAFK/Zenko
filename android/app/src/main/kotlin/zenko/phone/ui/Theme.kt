package zenko.phone.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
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
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.graphics.drawscope.translate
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
    val hair = Color(0x17ECE7DA)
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

// ------------------------------------------------------------------------------------------------ the website's marks

private val pathCache = HashMap<String, androidx.compose.ui.graphics.Path>()
private fun path(d: String) = pathCache.getOrPut(d) { androidx.compose.ui.graphics.vector.PathParser().parsePathString(d).toPath() }

/** a line icon from the website (24x24, 1.5 stroke, round caps) */
@Composable
fun Icon(name: String, modifier: Modifier = Modifier.size(22.dp), color: Color = Z.gold) {
    val ds = Marks.ICONS[name] ?: return
    Canvas(modifier) {
        val k = size.minDimension / 24f
        scale(k, k, pivot = Offset.Zero) {
            for (d in ds) drawPath(path(d), color, style = androidx.compose.ui.graphics.drawscope.Stroke(
                1.5f, cap = androidx.compose.ui.graphics.StrokeCap.Round, join = androidx.compose.ui.graphics.StrokeJoin.Round))
        }
    }
}

/** ZENKO in the website's Didone wordmark, the O a moon ring holding Inari's jewel */
@Composable
fun Wordmark(modifier: Modifier, brush: Brush = Z.metal, jewel: Color = Z.goldHi) {
    Canvas(modifier) {
        val k = minOf(size.width / 9009f, size.height / 1520f)
        val ox = (size.width - 9009f * k) / 2
        translate(ox, 10f * k) {
            scale(k, k, pivot = Offset.Zero) {
                Marks.WORDMARK.forEachIndexed { i, d ->
                    val p = path(d).also { if (i == 4) it.fillType = androidx.compose.ui.graphics.PathFillType.EvenOdd }
                    if (i == Marks.WORDMARK.lastIndex) drawPath(p, jewel) else drawPath(p, brush)
                }
            }
        }
    }
}

/** the 善狐 vermilion seal */
@Composable
fun Seal(modifier: Modifier, alpha: Float = 1f) {
    androidx.compose.foundation.Image(androidx.compose.ui.res.painterResource(R.drawable.mark_seal), null, modifier, alpha = alpha)
}

/** the website's divider: a hairline, a small diamond, a hairline */
@Composable
fun Ornament(modifier: Modifier = Modifier.size(220.dp, 12.dp), color: Color = Z.gold) {
    Canvas(modifier) {
        val c = Offset(size.width / 2, size.height / 2)
        val r = size.height * .42f
        val stroke = androidx.compose.ui.graphics.drawscope.Stroke(1f)
        drawLine(color.copy(alpha = .55f), Offset(0f, c.y), Offset(c.x - r * 2.2f, c.y), 1f)
        drawLine(color.copy(alpha = .55f), Offset(c.x + r * 2.2f, c.y), Offset(size.width, c.y), 1f)
        val d = androidx.compose.ui.graphics.Path().apply { moveTo(c.x, c.y - r); lineTo(c.x + r, c.y); lineTo(c.x, c.y + r); lineTo(c.x - r, c.y); close() }
        drawPath(d, color, style = stroke)
    }
}
