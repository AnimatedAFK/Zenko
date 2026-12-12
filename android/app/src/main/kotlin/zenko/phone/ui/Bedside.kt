package zenko.phone.ui

import androidx.compose.runtime.withFrameMillis
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.hardware.Sensor
import android.hardware.SensorEvent
import android.hardware.SensorEventListener
import android.hardware.SensorManager
import android.os.BatteryManager
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.Crossfade
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.time.ZonedDateTime
import java.time.format.TextStyle as JTextStyle
import java.util.Locale
import kotlinx.coroutines.delay
import zenko.core.Agenda
import zenko.core.Fmt
import zenko.core.HealthDay
import zenko.core.Item
import zenko.core.sleepWords
import zenko.phone.Notify
import zenko.phone.Store
import zenko.phone.Sync

private val JP_DAYS = listOf("月曜日", "火曜日", "水曜日", "木曜日", "金曜日", "土曜日", "日曜日")

fun kindColor(i: Item): Color = when {
    i.kind == "deadline" -> Z.crimsonHi
    i.kind == "ema" -> Z.gold
    i.isStudy -> Z.jadeHi
    else -> Z.silver
}

data class Power(val pct: Int, val charging: Boolean)

@Composable
fun rememberPower(): Power {
    val ctx = LocalContext.current
    var p by remember { mutableStateOf(Power(0, false)) }
    DisposableEffect(Unit) {
        val r = object : android.content.BroadcastReceiver() {
            override fun onReceive(c: Context, i: Intent) {
                val lvl = i.getIntExtra(BatteryManager.EXTRA_LEVEL, 0)
                val sc = i.getIntExtra(BatteryManager.EXTRA_SCALE, 100).coerceAtLeast(1)
                val st = i.getIntExtra(BatteryManager.EXTRA_STATUS, 0)
                p = Power(lvl * 100 / sc, st == BatteryManager.BATTERY_STATUS_CHARGING || st == BatteryManager.BATTERY_STATUS_FULL)
            }
        }
        ctx.registerReceiver(r, IntentFilter(Intent.ACTION_BATTERY_CHANGED))
        onDispose { ctx.unregisterReceiver(r) }
    }
    return p
}

/** room light in lux (null: no sensor); the bedside goes to night red in a dark room */
@Composable
fun rememberLux(): Float? {
    val ctx = LocalContext.current
    var lux by remember { mutableStateOf<Float?>(null) }
    DisposableEffect(Unit) {
        val sm = ctx.getSystemService(SensorManager::class.java)
        val s = sm?.getDefaultSensor(Sensor.TYPE_LIGHT)
        val l = object : SensorEventListener {
            override fun onSensorChanged(e: SensorEvent) { lux = e.values[0] }
            override fun onAccuracyChanged(s: Sensor?, a: Int) {}
        }
        if (s != null) sm.registerListener(l, s, SensorManager.SENSOR_DELAY_NORMAL)
        onDispose { sm?.unregisterListener(l) }
    }
    return lux
}

@Composable
fun rememberNow(): Long {
    var now by remember { mutableLongStateOf(System.currentTimeMillis()) }
    val still = LocalStill.current
    LaunchedEffect(Unit) {
        while (!still) {
            now = System.currentTimeMillis()
            delay(1000 - now % 1000)
        }
    }
    return now
}

/**
 * The bedside clock (StandBy-style): a big clock, what's on now and next, a swipe to Health and the whole day.
 * At night (your sleep hours, or a dark room) it turns into a dim red clock with a sleeping Zenko, so it never
 * lights up the room. Every minute the content shifts a few pixels so nothing burns into the screen.
 * `onNight` lets the activity dim the screen itself.
 */
@Composable
fun Bedside(onNight: (Boolean) -> Unit = {}, onExit: (() -> Unit)? = null, startPage: Int = 0) {
    val ctx = LocalContext.current
    val st = remember { Store.get(ctx) }
    val agenda by st.agenda.collectAsState()
    val health by st.health.collectAsState()
    val s by st.settings.collectAsState()
    val synced by st.syncedAt.collectAsState()
    val ms = rememberNow()
    val now = ms / 1000
    val zone = ZoneId.systemDefault()
    val zt = Instant.ofEpochMilli(ms).atZone(zone)
    val lux = rememberLux()
    val power = rememberPower()
    var forceNight by remember { mutableStateOf<Boolean?>(null) }
    val autoNight = s.nightRed && (s.isNight(zt.hour * 60 + zt.minute) || (lux != null && lux < 2f && zt.hour !in 9..18))
    val night = forceNight ?: autoNight
    LaunchedEffect(night) { onNight(night) }
    // keep the plan fresh while it sits on the nightstand
    val still = LocalStill.current
    LaunchedEffect(Unit) {
        while (!still) {
            Sync.run(ctx, health = false)
            delay(60_000)
        }
    }
    var banner by remember { mutableStateOf<Pair<String, String>?>(null) }
    LaunchedEffect(Unit) {
        if (!still) Notify.events.collect {
            banner = it
            delay(15_000)
            banner = null
        }
    }
    val minute = now / 60
    val shiftX = ((minute * 7) % 11 - 5).toInt()
    val shiftY = ((minute * 5) % 9 - 4).toInt()
    Box(
        Modifier
            .fillMaxSize()
            .background(if (night) Color.Black else Z.obsidian)
            .pointerInput(Unit) {
                detectTapGestures(
                    onDoubleTap = { forceNight = !(forceNight ?: autoNight) },
                    onLongPress = { onExit?.invoke() },
                )
            },
    ) {
        Crossfade(night, animationSpec = tween(1500), label = "night") { n ->
            if (n) NightFace(zt, agenda, now, s.h24, Modifier.offset(shiftX.dp, shiftY.dp))
            else {
                Sky(Modifier.fillMaxSize(), ms)
                val pager = rememberPagerState(initialPage = startPage) { 3 }
                HorizontalPager(pager, Modifier.fillMaxSize().offset(shiftX.dp, shiftY.dp)) { page ->
                    when (page) {
                        0 -> ClockFace(zt, agenda, health, now, s.h24, power, synced, onDone = { Sync.done(ctx, it) })
                        1 -> HealthFace(health, s.stepGoal, zt.toLocalDate(), s.h24)
                        else -> DayFace(agenda, now, zone, s.h24)
                    }
                }
                Row(Modifier.align(Alignment.BottomCenter).padding(bottom = 14.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    repeat(3) { i ->
                        Box(Modifier.size(if (pager.currentPage == i) 7.dp else 5.dp).background(if (pager.currentPage == i) Z.gold else Z.silver2, CircleShape))
                    }
                }
            }
        }
        AnimatedVisibility(banner != null, Modifier.align(Alignment.TopCenter), enter = slideInVertically { -it } + fadeIn(), exit = slideOutVertically { -it } + fadeOut()) {
            val b = banner ?: ("" to "")
            Card(Modifier.padding(top = 18.dp).widthIn(max = 560.dp).clickable { banner = null }, accent = true) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    if (night) Icon("bell", Modifier.size(40.dp), Z.nightRed) else Seal(Modifier.size(44.dp))
                    Spacer(Modifier.width(14.dp))
                    Column {
                        Text(b.first, style = Z.title(if (night) Z.nightRed else Z.moon, 22), maxLines = 2, overflow = TextOverflow.Ellipsis)
                        Text(b.second, style = Z.body(if (night) Z.nightRed.copy(alpha = .7f) else Z.silver))
                    }
                }
            }
        }
    }
}

/** a very slow night sky: a few stars and foxfire motes that drift (barely) so the screen is never static */
@Composable
fun Sky(modifier: Modifier, ms: Long, moon: Boolean = true) {
    // its own frame clock (every display frame, 60 fps), read only while drawing, so the sky glides instead of
    // stepping once a second, and nothing else recomposes
    val still = LocalStill.current
    val t0 = remember { ms }
    val clock = remember { mutableLongStateOf(0L) }
    LaunchedEffect(still) {
        if (!still) while (true) {
            withFrameMillis { clock.longValue = it }
        }
    }
    val stars = remember {
        val r = java.util.Random(7)
        List(46) { floatArrayOf(r.nextFloat(), r.nextFloat() * r.nextFloat() * .85f, .5f + r.nextFloat() * r.nextFloat() * 1.3f, 7f + r.nextFloat() * 9f, r.nextFloat() * 6.28f, .25f + r.nextFloat() * .45f) }
    }
    Canvas(modifier) {
        val t = (if (still) t0 else clock.longValue) / 1000.0
        drawRect(Brush.radialGradient(listOf(Color(0xFF1A2046), Z.ink, Z.obsidian), center = Offset(size.width * .3f, size.height * .1f), radius = size.maxDimension))
        // two broad veils of mist, drifting so slowly you only notice it over minutes
        for (k in 0 until 2) {
            val cx = size.width * (.25f + .5f * k + .12f * kotlin.math.sin(t / (90 + 40 * k) + k * 2).toFloat())
            val cy = size.height * (.62f + .1f * k)
            val r = size.maxDimension * (.55f - .1f * k)
            drawCircle(Brush.radialGradient(listOf(Color(0xFF2A3466).copy(alpha = .16f), Color.Transparent), center = Offset(cx, cy), radius = r), radius = r, center = Offset(cx, cy))
        }
        // the moon with its halo (the website's sky), a true crescent, tucked in the corner
        val mc = Offset(size.width * .93f, size.height * .09f)
        if (moon) {
            val mr = size.minDimension * .045f
            val breathe = (1f + .06f * kotlin.math.sin(t / 9).toFloat())
            drawCircle(Brush.radialGradient(listOf(Z.goldHi.copy(alpha = .12f), Color.Transparent), center = mc, radius = mr * 6 * breathe), radius = mr * 6 * breathe, center = mc)
            val disc = androidx.compose.ui.graphics.Path().apply { addOval(androidx.compose.ui.geometry.Rect(mc, mr)) }
            val bite = androidx.compose.ui.graphics.Path().apply { addOval(androidx.compose.ui.geometry.Rect(mc + Offset(mr * .45f, -mr * .2f), mr * .95f)) }
            val crescent = androidx.compose.ui.graphics.Path().apply { op(disc, bite, androidx.compose.ui.graphics.PathOperation.Difference) }
            drawPath(crescent, Brush.radialGradient(listOf(Color(0xFFF6F0E0), Color(0xFFCFC3A2)), center = mc - Offset(mr * .4f, 0f), radius = mr * 1.4f))
        }
        // stars: fine points that breathe softly, each at its own slow pace
        val u = density
        for (st in stars) {
            val a = st[5] * (.55f + .45f * kotlin.math.sin(t * 6.283 / st[3] + st[4]).toFloat())
            val c = Offset(st[0] * size.width, st[1] * size.height)
            if (st[2] > 1.3f) drawCircle(Brush.radialGradient(listOf(Z.moon.copy(alpha = a * .35f), Color.Transparent), center = c, radius = st[2] * u * 3), radius = st[2] * u * 3, center = c)
            drawCircle(Z.moon.copy(alpha = a), radius = st[2] * u * .6f, center = c)
        }
        // three faint foxfire motes rising very slowly, fading in and out at the ends
        for (k in 0 until 3) {
            val p = ((t / (150 + k * 40) + k * .33) % 1.0).toFloat()
            val fade = kotlin.math.sin(p * Math.PI).toFloat()
            val x = (.18f + .32f * k + .03f * kotlin.math.sin(t / 11 + k).toFloat()) * size.width
            val y = size.height * (1.0f - p * .8f)
            val r = 70f * u
            drawCircle(Brush.radialGradient(listOf(Z.foxfire.copy(alpha = .09f * fade), Color.Transparent), center = Offset(x, y), radius = r), radius = r, center = Offset(x, y))
        }
    }
}

@Composable
private fun BigClock(zt: ZonedDateTime, h24: Boolean, size: Int, brush: Brush?, color: Color = Z.moon) {
    val hh = if (h24) "%02d".format(zt.hour) else ((zt.hour + 11) % 12 + 1).toString()
    val text = "$hh:%02d".format(zt.minute)
    val style = TextStyle(fontFamily = Z.display, fontSize = size.sp, lineHeight = (size * 1.02).sp, letterSpacing = (-1).sp)
    Row(verticalAlignment = Alignment.Bottom) {
        if (brush != null) Text(text, style = style.copy(brush = brush)) else Text(text, style = style.copy(color = color))
        if (!h24) Text(if (zt.hour < 12) "am" else "pm", style = Z.label(Z.silver), modifier = Modifier.padding(bottom = (size * .18).dp, start = 6.dp))
    }
}

@Composable
private fun ClockFace(zt: ZonedDateTime, a: Agenda, health: List<HealthDay>, now: Long, h24: Boolean, power: Power, synced: Long, onDone: (String) -> Unit) {
    val zone = zt.zone
    BoxWithConstraints(Modifier.fillMaxSize().padding(horizontal = 28.dp, vertical = 22.dp)) {
        val wide = maxWidth > maxHeight
        val mh = maxHeight
        val clockSize = if (wide) (maxHeight.value * .46f).toInt().coerceIn(80, 200) else (maxWidth.value * .32f).toInt().coerceIn(72, 150)
        val left: @Composable () -> Unit = {
            Column {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Seal(Modifier.size(22.dp))
                    Spacer(Modifier.width(10.dp))
                    Wordmark(Modifier.size(84.dp, 14.dp))
                }
                Spacer(Modifier.height(if (wide) 18.dp else 28.dp))
                Text(
                    "${zt.dayOfWeek.getDisplayName(JTextStyle.FULL, Locale.ENGLISH).uppercase()}  ·  ${zt.dayOfMonth} ${zt.month.getDisplayName(JTextStyle.FULL, Locale.ENGLISH).uppercase()}",
                    style = Z.label(Z.gold),
                )
                Text(JP_DAYS[zt.dayOfWeek.value - 1], style = TextStyle(fontSize = 13.sp, color = Z.silver2, letterSpacing = 4.sp))
                BigClock(zt, h24, clockSize, Z.metal)
                // the minute, as a hairline of gold
                Box(Modifier.width((clockSize * 2.2).dp).height(1.dp).background(Z.line2)) {
                    Box(Modifier.fillMaxHeight().fillMaxWidth(zt.second / 60f).background(Z.gold.copy(alpha = .7f)))
                }
                Spacer(Modifier.height(10.dp))
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text((if (power.charging) "⚡ " else "") + "${power.pct}%", style = Z.label(if (power.charging) Z.jadeHi else Z.silver))
                    Spacer(Modifier.width(14.dp))
                    val ago = (now - synced).coerceAtLeast(0)
                    Text(if (synced == 0L) "NOT SYNCED YET" else if (ago < 120) "IN SYNC" else "SYNCED ${Fmt.until(ago).removePrefix("in ").uppercase()} AGO", style = Z.label(Z.silver2))
                }
            }
        }
        val right: @Composable (Modifier) -> Unit = { m -> NowNext(a, now, zone, h24, health, zt, onDone, m) }
        if (wide) {
            Row(Modifier.fillMaxSize(), verticalAlignment = Alignment.CenterVertically) {
                Column(Modifier.weight(1.1f)) { left() }
                Spacer(Modifier.width(24.dp))
                right(Modifier.weight(1f))
            }
        } else {
            Column(Modifier.fillMaxSize()) {
                Spacer(Modifier.height(24.dp))
                left()
                Spacer(Modifier.height(28.dp))
                right(Modifier.fillMaxWidth())
            }
        }
    }
}

@Composable
private fun NowNext(a: Agenda, now: Long, zone: ZoneId, h24: Boolean, health: List<HealthDay>, zt: ZonedDateTime, onDone: (String) -> Unit, modifier: Modifier) {
    val cur = a.current(now)
    val nx = a.next(now)
    val today = zt.toLocalDate()
    Column(modifier, verticalArrangement = Arrangement.spacedBy(12.dp)) {
        val focus = cur ?: nx
        Card(Modifier.fillMaxWidth(), accent = true) {
            if (focus == null) {
                Column {
                    Text("NOTHING ELSE TODAY", style = Z.label())
                    Spacer(Modifier.height(6.dp))
                    Text(if (zt.hour >= 20) "Rest well. Kon~" else "A free stretch of day.", style = Z.title(Z.moon, 26))
                }
            } else {
                var ask by remember(focus.id) { mutableStateOf(false) }
                Column(Modifier.clickable { ask = !ask }) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Box(Modifier.size(7.dp).background(kindColor(focus), CircleShape))
                        Spacer(Modifier.width(8.dp))
                        Text(if (focus === cur) "NOW  ·  UNTIL ${Fmt.time(focus.end, zone, h24)}" else "NEXT  ·  ${Fmt.time(focus.at, zone, h24)}  ·  ${Fmt.until(focus.at - now).uppercase()}", style = Z.label())
                    }
                    Spacer(Modifier.height(6.dp))
                    Text(focus.title, style = Z.title(Z.moon, 28), maxLines = 2, overflow = TextOverflow.Ellipsis)
                    if (focus === cur && focus.mins > 0) {
                        Spacer(Modifier.height(10.dp))
                        val f = ((now - focus.at).toFloat() / (focus.mins * 60f)).coerceIn(0f, 1f)
                        Box(Modifier.fillMaxWidth().height(3.dp).background(Z.line2)) {
                            Box(Modifier.fillMaxHeight().fillMaxWidth(f).background(Z.metal))
                        }
                    }
                    AnimatedVisibility(ask) {
                        Row(Modifier.padding(top = 12.dp).clickable { onDone(focus.id) }, verticalAlignment = Alignment.CenterVertically) {
                            Icon("check", Modifier.size(16.dp), Z.jadeHi)
                            Spacer(Modifier.width(8.dp))
                            Text("MARK DONE", style = Z.label(Z.jadeHi))
                        }
                    }
                }
            }
        }
        val later = a.upcomingToday(now, zone).filter { !it.done && it.id != focus?.id }.take(3)
        if (later.isNotEmpty()) Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Text("LATER", style = Z.label(Z.silver))
            for (i in later) Row(verticalAlignment = Alignment.CenterVertically) {
                Text(if (i.allDay) "all day" else Fmt.time(i.at, zone, h24), style = Z.body(Z.silver).copy(fontSize = 14.sp), modifier = Modifier.width(64.dp))
                Box(Modifier.size(5.dp).background(kindColor(i), CircleShape))
                Spacer(Modifier.width(10.dp))
                Text(i.title, style = Z.body(), maxLines = 1, overflow = TextOverflow.Ellipsis)
            }
        }
        // mornings: how the night went; otherwise the next exam or IA countdown
        val sleep = health.firstOrNull { it.day == today && it.sleepMin > 0 }
        if (sleep != null && zt.hour < 11) {
            Text("LAST NIGHT  ·  ${Fmt.mins(sleep.sleepMin).uppercase()}  ·  ${sleepWords(sleep).uppercase()}", style = Z.label(Z.jadeHi))
        } else {
            val dl = a.items.firstOrNull { it.kind == "deadline" && !it.done && it.day(zone) > today }
            val soon = dl?.let { it.title to it.day(zone) } ?: a.soon.firstOrNull()?.let { it.title to it.date }
            if (soon != null) Text("${soon.first.uppercase()}  ·  ${Fmt.daysLeft(soon.second, today).uppercase()}", style = Z.label(Z.crimsonHi), maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
    }
}

@Composable
private fun NightFace(zt: ZonedDateTime, a: Agenda, now: Long, h24: Boolean, modifier: Modifier) {
    val red = Z.nightRed
    val nx = a.next(now)
    Box(Modifier.fillMaxSize().then(modifier), contentAlignment = Alignment.Center) {
        Column(horizontalAlignment = Alignment.CenterHorizontally) {
            BoxWithConstraints {
                val sz = (maxWidth.value * .2f).toInt().coerceIn(84, 170)
                BigClock(zt, h24, sz, null, red.copy(alpha = .78f))
            }
            if (nx != null && nx.at - now < 14 * 3600) {
                Text("${Fmt.time(nx.at, zt.zone, h24)}  ·  ${nx.title}", style = Z.body(red.copy(alpha = .55f)), maxLines = 1)
            }
            Spacer(Modifier.height(18.dp))
            Icon("moon", Modifier.size(30.dp), red.copy(alpha = .45f))
        }
    }
}

@Composable
private fun HealthFace(health: List<HealthDay>, goal: Int, today: LocalDate, h24: Boolean) {
    val d = health.firstOrNull { it.day == today }
    val slept = health.firstOrNull { it.day == today && it.sleepMin > 0 }
    BoxWithConstraints(Modifier.fillMaxSize().padding(28.dp), contentAlignment = Alignment.Center) {
        val wide = maxWidth > maxHeight
        val ring = (if (wide) maxHeight.value * .62f else maxWidth.value * .6f).dp
        val steps = d?.steps ?: 0
        val content: @Composable () -> Unit = {
            Box(Modifier.size(ring), contentAlignment = Alignment.Center) {
                val f by animateFloatAsState((steps.toFloat() / goal).coerceIn(0f, 1f), tween(1200), label = "steps")
                Canvas(Modifier.fillMaxSize()) {
                    val w = size.minDimension * .07f
                    drawArc(Z.line2, -90f, 360f, false, style = Stroke(w))
                    drawArc(Z.metal, -90f, 360f * f, false, style = Stroke(w, cap = StrokeCap.Round))
                }
                Column(horizontalAlignment = Alignment.CenterHorizontally) {
                    Text(Fmt.group(steps), style = Z.title(Z.moon, 44))
                    Text("STEPS  ·  GOAL ${Fmt.group(goal.toLong())}", style = Z.label())
                }
            }
            Spacer(Modifier.size(28.dp))
            Column(verticalArrangement = Arrangement.spacedBy(18.dp)) {
                Stat("SLEEP", slept?.let { Fmt.mins(it.sleepMin) } ?: "—", slept?.let { sleepWords(it) } ?: "no sleep recorded yet")
                Stat("RESTING HEART", d?.rhr?.takeIf { it > 0 }?.let { "$it bpm" } ?: "—", d?.hrAvg?.takeIf { it > 0 }?.let { "average $it bpm today" } ?: "")
                Stat("ENERGY", d?.kcal?.takeIf { it > 0 }?.let { "${Fmt.group(it.toLong())} kcal" } ?: "—",
                    d?.workouts?.firstOrNull()?.let { "${it.type} · ${Fmt.mins(it.mins)}" } ?: "")
            }
        }
        if (wide) Row(verticalAlignment = Alignment.CenterVertically) { content() }
        else Column(horizontalAlignment = Alignment.CenterHorizontally) { content() }
    }
}

@Composable
private fun Stat(label: String, big: String, small: String) {
    Column {
        Text(label, style = Z.label(Z.silver))
        Text(big, style = Z.title(Z.moon, 30))
        if (small.isNotBlank()) Text(small, style = Z.body(Z.silver).copy(fontSize = 13.sp))
    }
}

@Composable
private fun DayFace(a: Agenda, now: Long, zone: ZoneId, h24: Boolean) {
    val today = LocalDate.now(zone)
    val items = a.on(today, zone)
    Column(Modifier.fillMaxSize().padding(horizontal = 32.dp, vertical = 26.dp)) {
        Text("TODAY  ·  ${items.count { it.done }} OF ${items.size} DONE", style = Z.label())
        Spacer(Modifier.height(14.dp))
        if (items.isEmpty()) Text("Nothing planned today.", style = Z.title(Z.silver, 24))
        androidx.compose.foundation.lazy.LazyColumn(verticalArrangement = Arrangement.spacedBy(10.dp)) {
            items(items.size) { k ->
                val i = items[k]
                val past = !i.allDay && maxOf(i.end, i.at + 60) < now
                Row(Modifier.alpha(if (i.done || past) .45f else 1f), verticalAlignment = Alignment.CenterVertically) {
                    Text(if (i.allDay) "all day" else Fmt.time(i.at, zone, h24), style = Z.body(Z.silver), modifier = Modifier.width(72.dp))
                    Box(Modifier.size(6.dp).background(kindColor(i), CircleShape))
                    Spacer(Modifier.width(12.dp))
                    Text((if (i.done) "✓ " else "") + i.title, style = Z.title(Z.moon, 22).copy(fontWeight = FontWeight.Normal), maxLines = 1, overflow = TextOverflow.Ellipsis)
                    if (i.kind == "block" && i.mins > 0) Text("  ${Fmt.mins(i.mins)}", style = Z.body(Z.silver2))
                }
            }
        }
    }
}
