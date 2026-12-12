package zenko.phone.ui

import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.SizeTransform
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.scaleIn
import androidx.compose.animation.scaleOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.CutCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.rotate
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import java.time.ZoneId
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.sin
import kotlinx.coroutines.delay
import zenko.core.Agenda
import zenko.core.Fmt
import zenko.core.Item
import zenko.core.Primary
import zenko.core.Remote
import zenko.phone.Store
import zenko.phone.Sync

/** what the remote is showing, for colours and words */
private enum class Mode { Idle, Focus, Paused, Break }

private fun modeOf(r: Remote) = when {
    r.onBreak -> Mode.Break
    r.focusing && r.paused -> Mode.Paused
    r.focusing -> Mode.Focus
    else -> Mode.Idle
}

private fun accentOf(m: Mode, locked: Boolean) = when (m) {
    Mode.Break -> Z.jadeHi
    Mode.Idle -> Z.silver
    else -> if (locked) Z.crimsonHi else Z.gold
}

// ------------------------------------------------------------------------------------------------ the commands

/** sends one remote command, showing its result straight away (the laptop confirms within a second or two) */
internal object Remo {
    private fun now() = System.currentTimeMillis() / 1000

    fun start(ctx: android.content.Context, r: Remote, ref: String?, task: String, mins: Int) {
        val n = now()
        Sync.cmd(ctx, Remote.cmd("start", ref = ref, task = task, mins = mins),
            r.copy(at = n, task = task, planned = mins * 60L, elapsed = 0, paused = false, dist = 0, ref = ref, brkPlanned = 0, brkElapsed = 0))
    }

    fun pause(ctx: android.content.Context, r: Remote) = now().let { n -> Sync.cmd(ctx, Remote.cmd("pause"), r.copy(at = n, elapsed = r.done(n), paused = true)) }

    fun resume(ctx: android.content.Context, r: Remote) = now().let { n -> Sync.cmd(ctx, Remote.cmd("resume"), r.copy(at = n, elapsed = r.done(n), paused = false)) }

    /** finish (counts as done, ticks the block off) or stop early; either way the laptop keeps the focused time */
    fun end(ctx: android.content.Context, r: Remote, finish: Boolean) = now().let { n ->
        Sync.cmd(ctx, Remote.cmd(if (finish) "finish" else "stop"),
            r.copy(at = n, task = null, planned = 0, elapsed = 0, paused = false, dist = 0, ref = null, today = r.today + r.done(n)))
    }

    fun brk(ctx: android.content.Context, r: Remote, mins: Int) = now().let { n ->
        Sync.cmd(ctx, Remote.cmd("break", mins = mins), r.copy(at = n, elapsed = r.done(n), paused = r.focusing || r.paused, brkPlanned = mins * 60L, brkElapsed = 0))
    }

    fun endBreak(ctx: android.content.Context, r: Remote) = now().let { n ->
        Sync.cmd(ctx, Remote.cmd("endbreak"), r.copy(at = n, brkPlanned = 0, brkElapsed = 0, paused = false))
    }

    fun lockIn(ctx: android.content.Context, r: Remote, mins: Int) = now().let { n ->
        val base = r.copy(at = n, lockUntil = n + mins * 60L)
        // the laptop starts a "Lock-in" session alongside when nothing's running
        Sync.cmd(ctx, Remote.cmd("lockin", mins = mins),
            if (r.focusing) base.copy(elapsed = r.done(n)) else base.copy(task = "Lock-in", planned = mins * 60L, elapsed = 0, paused = false, dist = 0, ref = null))
    }

    fun unlock(ctx: android.content.Context, r: Remote) = now().let { n -> Sync.cmd(ctx, Remote.cmd("unlock"), r.copy(at = n, elapsed = r.done(n), lockUntil = 0)) }
}

// ------------------------------------------------------------------------------------------------ the tab

@Composable
internal fun RemoteTab(st: Store, onPlan: () -> Unit) {
    val ctx = LocalContext.current
    val r by st.remote.collectAsState()
    val agenda by st.agenda.collectAsState()
    val s by st.settings.collectAsState()
    val seen by st.laptopSeen.collectAsState()
    val pending by st.pending.collectAsState()
    val now = rememberNow() / 1000
    val zone = ZoneId.systemDefault()
    val mode = modeOf(r)
    val locked = r.locked(now)
    val primary = Primary.of(r, agenda, now)
    Column(
        Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(horizontal = 20.dp).padding(top = 4.dp, bottom = 28.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        LinkChip(now, seen, pending != null, Modifier.reveal(0))
        Spacer(Modifier.height(10.dp))
        Dial(r, mode, locked, now, Modifier.reveal(1).size(300.dp))
        Spacer(Modifier.height(6.dp))
        Controls(r, mode, primary, Modifier.reveal(2))
        Spacer(Modifier.height(22.dp))
        Quick(r, mode, locked, now, Modifier.reveal(3))
        Spacer(Modifier.height(22.dp))
        Timetable(agenda, r, now, zone, s.h24, onPlan, Modifier.reveal(4))
        Spacer(Modifier.height(14.dp))
        TodayStrip(agenda, r, now, zone, Modifier.reveal(5))
    }
}

/** "laptop connected", with the website's breathing sync dot */
@Composable
private fun LinkChip(now: Long, seen: Long, sending: Boolean, modifier: Modifier) {
    val ago = now - seen
    val on = seen > 0 && ago < 200
    val (c, text) = when {
        sending -> Z.gold to "SENDING TO YOUR LAPTOP"
        on -> Z.jadeHi to "LAPTOP CONNECTED"
        seen == 0L -> Z.silver to "WAITING FOR YOUR LAPTOP"
        else -> Z.silver to "LAPTOP OFFLINE · SEEN ${Fmt.until(ago).removePrefix("in ").uppercase()} AGO"
    }
    val still = LocalStill.current
    val clock = rememberFrameClock(!still && (on || sending))
    Row(
        modifier.border(1.dp, Z.line2, CutCornerShape(6.dp)).background(Color(0x660C0E18), CutCornerShape(6.dp)).padding(horizontal = 14.dp, vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Canvas(Modifier.size(14.dp)) {
            val t = clock.longValue / 1000f
            val ph = if (sending) (t * 2.2f) % 1f else (t / 2.4f) % 1f
            val ctr = Offset(size.width / 2, size.height / 2)
            if (on || sending) drawCircle(c.copy(alpha = .35f * (1 - ph)), radius = size.minDimension * (.25f + .35f * ph), center = ctr)
            drawCircle(c, radius = size.minDimension * .2f, center = ctr)
        }
        Spacer(Modifier.width(8.dp))
        AnimatedContent(text, transitionSpec = { fadeIn(tween(Ease.D2)) togetherWith fadeOut(tween(Ease.D1)) }, label = "link") { tx ->
            Text(tx, style = Z.label(if (c == Z.silver) Z.silver else c).copy(fontSize = 10.sp))
        }
    }
}

/** a clock that ticks every display frame (60 fps) while [running]; read it only inside drawing */
@Composable
internal fun rememberFrameClock(running: Boolean): androidx.compose.runtime.MutableLongState {
    val clock = remember { mutableLongStateOf(System.currentTimeMillis()) }
    LaunchedEffect(running) {
        while (running) androidx.compose.runtime.withFrameMillis { clock.longValue = System.currentTimeMillis() }
    }
    return clock
}

// ------------------------------------------------------------------------------------------------ the dial

/**
 * The focus dial: sixty hairline ticks like a clock face, the time left as a gold sweep with a jewel at its tip,
 * and a soft glow that breathes while a session runs. Drawn from its own frame clock, so the sweep glides at the
 * display's rate (60 fps) instead of stepping each second, and no other part of the screen redraws.
 */
@Composable
private fun Dial(r: Remote, mode: Mode, locked: Boolean, now: Long, modifier: Modifier) {
    val still = LocalStill.current
    val running = mode == Mode.Focus || mode == Mode.Break
    val clock = rememberFrameClock(!still)
    val accent by androidx.compose.animation.animateColorAsState(accentOf(mode, locked), tween(Ease.D3, easing = Ease.out), label = "accent")
    val glow by animateFloatAsState(if (running) 1f else if (mode == Mode.Paused) .35f else 0f, tween(Ease.D3, easing = Ease.out), label = "glow")
    // the sweep eases to its new place whenever the laptop's state jumps (start, stop, a break)
    val shown = remember { floatArrayOf(-1f) }
    Box(modifier, contentAlignment = Alignment.Center) {
        Canvas(Modifier.fillMaxSize()) {
            val ms = if (still) now * 1000 else clock.longValue
            val t = ms / 1000.0
            val target = when (mode) {
                Mode.Break -> if (r.brkPlanned > 0) 1f - (r.breakLeft((ms / 1000)) - (ms % 1000) / 1000f).coerceAtLeast(0f) / r.brkPlanned else 0f
                Mode.Idle -> 0f
                else -> {
                    val exact = r.done(ms / 1000) + if (r.paused) 0f else (ms % 1000) / 1000f
                    (exact / r.planned.coerceAtLeast(1)).coerceIn(0f, 1f)
                }
            }
            if (shown[0] < 0 || still) shown[0] = target else shown[0] += (target - shown[0]) * .14f
            val p = shown[0]
            val c = Offset(size.width / 2, size.height / 2)
            val rad = size.minDimension / 2 - 22.dp.toPx()
            // breathing glow behind
            if (glow > 0f) {
                val b = (.75f + .25f * sin(t * 2 * PI / 5.5).toFloat()) * glow
                drawCircle(Brush.radialGradient(listOf(accent.copy(alpha = .16f * b), Color.Transparent), center = c, radius = rad * 1.25f), radius = rad * 1.25f, center = c)
            }
            // the face: sixty ticks, every fifth longer
            for (i in 0 until 60) {
                val a = (i / 60.0 * 2 * PI - PI / 2)
                val long = i % 5 == 0
                val r0 = rad + 10.dp.toPx()
                val r1 = r0 + (if (long) 8.dp else 4.dp).toPx()
                val lit = i / 60f < p
                val col = if (lit) accent.copy(alpha = if (long) .9f else .55f) else Z.silver2.copy(alpha = if (long) .55f else .28f)
                drawLine(col, c + Offset((cos(a) * r0).toFloat(), (sin(a) * r0).toFloat()), c + Offset((cos(a) * r1).toFloat(), (sin(a) * r1).toFloat()),
                    strokeWidth = if (long) 1.4f * density else density * .8f, cap = StrokeCap.Round)
            }
            // track and sweep
            val w = 3.dp.toPx()
            drawCircle(Z.line2, radius = rad, center = c, style = Stroke(w))
            if (p > 0.0005f) {
                val sweep = Brush.sweepGradient(listOf(lerp(accent, Color.Black, .35f), accent, lerp(accent, Color.White, .45f), accent), center = c)
                rotate(-90f, c) {
                    drawArc(sweep, 0f, 360f * p, false, topLeft = c - Offset(rad, rad), size = Size(rad * 2, rad * 2), style = Stroke(w, cap = StrokeCap.Round))
                }
                // the jewel at the tip
                val a = p * 2 * PI - PI / 2
                val tip = c + Offset((cos(a) * rad).toFloat(), (sin(a) * rad).toFloat())
                drawCircle(Brush.radialGradient(listOf(accent.copy(alpha = .55f), Color.Transparent), center = tip, radius = 14.dp.toPx()), radius = 14.dp.toPx(), center = tip)
                jewel(tip, 4.5.dp.toPx(), lerp(accent, Color.White, .5f), (t * 20 % 360).toFloat() * if (running) 1 else 0)
            }
            // inner hairline circle
            drawCircle(Z.hair, radius = rad - 16.dp.toPx(), center = c, style = Stroke(density * .8f))
        }
        DialFace(r, mode, locked, now)
    }
}

private fun DrawScope.jewel(c: Offset, r: Float, color: Color, deg: Float) {
    rotate(45f + deg, c) {
        drawRect(color, topLeft = c - Offset(r * .7f, r * .7f), size = Size(r * 1.4f, r * 1.4f))
    }
}

@Composable
private fun DialFace(r: Remote, mode: Mode, locked: Boolean, now: Long) {
    Column(horizontalAlignment = Alignment.CenterHorizontally, modifier = Modifier.width(210.dp)) {
        val kicker = when (mode) {
            Mode.Idle -> "READY WHEN YOU ARE"
            Mode.Focus -> if (locked) "LOCKED IN" else "FOCUSING"
            Mode.Paused -> "PAUSED"
            Mode.Break -> "BREAK"
        }
        AnimatedContent(kicker, transitionSpec = { fade() }, label = "kicker") { k ->
            Text(k, style = Z.label(accentOf(mode, locked)).copy(fontSize = 10.sp, letterSpacing = 3.4.sp))
        }
        Spacer(Modifier.height(8.dp))
        val big = when (mode) {
            Mode.Idle -> Fmt.mins((r.todayNow(now) / 60).toInt()).takeIf { r.todayNow(now) >= 60 } ?: "0m"
            Mode.Break -> Remote.clock(r.breakLeft(now))
            else -> Remote.clock(r.left(now))
        }
        val dim by animateFloatAsState(if (mode == Mode.Paused) .55f else 1f, tween(Ease.D3), label = "dim")
        Rolling(big, Z.title(Z.moon, 58).copy(lineHeight = 60.sp), Modifier.alpha(dim))
        Spacer(Modifier.height(6.dp))
        val sub = when (mode) {
            Mode.Idle -> "focused today"
            Mode.Break -> "left of your break" + if (r.focusing) " · then back to “${r.task}”" else ""
            else -> r.task ?: "Focus"
        }
        AnimatedContent(sub, transitionSpec = { fade() }, label = "sub") { tx ->
            Text(tx, style = Z.title(Z.moon2, 19).copy(fontStyle = FontStyle.Italic), textAlign = TextAlign.Center, maxLines = 2, overflow = TextOverflow.Ellipsis)
        }
        if (mode == Mode.Focus || mode == Mode.Paused) {
            Spacer(Modifier.height(4.dp))
            Text(
                "of ${Fmt.mins((r.planned / 60).toInt())}" + if (r.dist >= 60) " · ${r.dist / 60} min off-task" else "",
                style = Z.body(Z.silver).copy(fontSize = 12.sp),
            )
        }
    }
}

internal fun androidx.compose.animation.AnimatedContentTransitionScope<*>.fade(): androidx.compose.animation.ContentTransform = (fadeIn(tween(Ease.D2, easing = Ease.out)) + slideInVertically(tween(Ease.D2, easing = Ease.out)) { it / 3 }) togetherWith
    (fadeOut(tween(Ease.D1)) + slideOutVertically(tween(Ease.D1)) { -it / 3 }) using SizeTransform(clip = false)

/** numbers that roll into place digit by digit, each on a fixed width so nothing jiggles */
@Composable
internal fun Rolling(text: String, style: TextStyle, modifier: Modifier = Modifier) {
    val d = LocalDensity.current
    val digitW = with(d) { (style.fontSize.value * .6f).sp.toDp() }
    Row(modifier, verticalAlignment = Alignment.CenterVertically) {
        text.forEachIndexed { i, ch ->
            key(text.length - i) {
                val isDigit = ch.isDigit()
                Box(if (isDigit) Modifier.width(digitW) else Modifier, contentAlignment = Alignment.Center) {
                    AnimatedContent(ch, transitionSpec = {
                        (slideInVertically(tween(Ease.D2, easing = Ease.out)) { it / 2 } + fadeIn(tween(Ease.D2))) togetherWith
                            (slideOutVertically(tween(Ease.D2, easing = Ease.out)) { -it / 2 } + fadeOut(tween(Ease.D1))) using SizeTransform(clip = false)
                    }, label = "roll") { c -> Text(c.toString(), style = style) }
                }
            }
        }
    }
}

// ------------------------------------------------------------------------------------------------ the buttons

@Composable
private fun Controls(r: Remote, mode: Mode, primary: Primary, modifier: Modifier) {
    val ctx = LocalContext.current
    val active = mode == Mode.Focus || mode == Mode.Paused
    Column(modifier, horizontalAlignment = Alignment.CenterHorizontally) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.Center) {
            Side(active) { RoundGhost("x", "Stop") { Remo.end(ctx, r, finish = false) } }
            Spacer(Modifier.width(26.dp))
            // the big one: start / pause / resume / end break, its icon morphing between play and pause
            val playing = mode == Mode.Focus
            val morph by animateFloatAsState(if (playing) 1f else 0f, spring(dampingRatio = .8f, stiffness = 500f), label = "morph")
            Box(
                Modifier.size(86.dp).press {
                    when (primary) {
                        is Primary.Start -> Remo.start(ctx, r, primary.ref, primary.task, primary.mins)
                        Primary.Pause -> Remo.pause(ctx, r)
                        Primary.Resume -> Remo.resume(ctx, r)
                        Primary.EndBreak -> Remo.endBreak(ctx, r)
                    }
                }.background(Z.metal, CircleShape).border(1.dp, Z.goldHi.copy(alpha = .6f), CircleShape),
                contentAlignment = Alignment.Center,
            ) {
                Canvas(Modifier.size(30.dp)) { playPause(morph, Z.ink) }
            }
            Spacer(Modifier.width(26.dp))
            Side(active) { RoundGhost("check", "Done") { Remo.end(ctx, r, finish = true) } }
        }
        Spacer(Modifier.height(12.dp))
        val label = when (primary) {
            is Primary.Start -> if (primary.ref != null) "Start “${primary.title()}” · ${Fmt.mins(primary.mins)}" else "Start a ${primary.mins}-minute focus"
            Primary.Pause -> "Pause on the laptop"
            Primary.Resume -> "Resume"
            Primary.EndBreak -> "End the break"
        }
        AnimatedContent(label, transitionSpec = { fade() }, label = "plabel") { l ->
            Text(l, style = Z.body(Z.moon2).copy(fontSize = 14.sp), textAlign = TextAlign.Center, maxLines = 1, overflow = TextOverflow.Ellipsis,
                modifier = Modifier.padding(horizontal = 12.dp))
        }
    }
}

private fun Primary.Start.title() = if (task.length > 26) task.take(25) + "…" else task

@Composable
private fun Side(visible: Boolean, content: @Composable () -> Unit) {
    // the side buttons keep their space, so the big button never jumps
    Box(Modifier.size(58.dp), contentAlignment = Alignment.Center) {
        AnimatedVisibility(visible, enter = scaleIn(tween(Ease.D3, easing = Ease.out), .6f) + fadeIn(tween(Ease.D2)),
            exit = scaleOut(tween(Ease.D1), .6f) + fadeOut(tween(Ease.D1))) { content() }
    }
}

@Composable
private fun RoundGhost(icon: String, desc: String, onClick: () -> Unit) {
    Box(
        Modifier.size(58.dp).press(onClick = onClick).background(Color(0x990D101C), CircleShape).border(1.dp, Z.line, CircleShape)
            .semantics { contentDescription = desc },
        contentAlignment = Alignment.Center,
    ) { Icon(icon, Modifier.size(22.dp), Z.goldHi) }
}

/** a play triangle (m = 0) that folds into two pause bars (m = 1) */
private fun DrawScope.playPause(m: Float, color: Color) {
    val w = size.width
    val h = size.height
    if (m < .01f) {
        // at rest: one clean triangle (two halves would show a hairline seam)
        drawPath(Path().apply { moveTo(w * .18f, 0f); lineTo(w * .92f, h * .5f); lineTo(w * .18f, h); close() }, color)
        return
    }
    // left half: triangle's left part -> left bar; right half: triangle's tip -> right bar
    val l = Path().apply {
        moveTo(lerpF(w * .18f, w * .16f, m), lerpF(0f, 0f, m))
        lineTo(lerpF(w * .55f, w * .4f, m), lerpF(h * .25f, 0f, m))
        lineTo(lerpF(w * .55f, w * .4f, m), lerpF(h * .75f, h, m))
        lineTo(lerpF(w * .18f, w * .16f, m), h)
        close()
    }
    val r = Path().apply {
        moveTo(lerpF(w * .55f, w * .6f, m), lerpF(h * .25f, 0f, m))
        lineTo(lerpF(w * .92f, w * .84f, m), lerpF(h * .5f, 0f, m))
        lineTo(lerpF(w * .92f, w * .84f, m), lerpF(h * .5f, h, m))
        lineTo(lerpF(w * .55f, w * .6f, m), lerpF(h * .75f, h, m))
        close()
    }
    drawPath(l, color)
    drawPath(r, color)
}

private fun lerpF(a: Float, b: Float, t: Float) = a + (b - a) * t

/** the smaller moves: other lengths, a break, lock-in */
@Composable
private fun Quick(r: Remote, mode: Mode, locked: Boolean, now: Long, modifier: Modifier) {
    val ctx = LocalContext.current
    val chips = buildList<Pair<String, () -> Unit>> {
        when (mode) {
            Mode.Idle -> {
                for (m in listOf(25, 45, 60, 90)) add("$m min" to { Remo.start(ctx, r, null, "Focus", m) })
                add("Break 5" to { Remo.brk(ctx, r, 5) })
            }
            Mode.Focus, Mode.Paused -> {
                add("Break 5" to { Remo.brk(ctx, r, 5) })
                add("Break 10" to { Remo.brk(ctx, r, 10) })
            }
            Mode.Break -> {}
        }
        if (locked) add("Unlock" to { Remo.unlock(ctx, r) }) else if (mode != Mode.Break) add("Lock in 50" to { Remo.lockIn(ctx, r, 50) })
    }
    if (chips.isEmpty()) return
    Column(modifier.fillMaxWidth()) {
        Text(if (mode == Mode.Idle) "OR START" else "MORE", style = Z.label(Z.silver).copy(fontSize = 10.sp), modifier = Modifier.padding(start = 4.dp, bottom = 10.dp))
        LazyRow(horizontalArrangement = Arrangement.spacedBy(8.dp), contentPadding = PaddingValues(end = 8.dp)) {
            items(chips, key = { it.first }) { (label, go) ->
                val red = label == "Unlock" || label.startsWith("Lock")
                Box(
                    Modifier.animateItem(fadeInSpec = tween(Ease.D2), fadeOutSpec = tween(Ease.D1)).press(onClick = go)
                        .background(Color(0x990D101C), CutCornerShape(7.dp)).border(1.dp, if (red) Z.crimsonHi.copy(alpha = .5f) else Z.line, CutCornerShape(7.dp))
                        .padding(horizontal = 16.dp, vertical = 11.dp),
                ) { Text(label, style = Z.body(if (red) Z.crimsonHi else Z.goldHi).copy(fontSize = 14.sp)) }
            }
        }
    }
}

// ------------------------------------------------------------------------------------------------ the timetable

@Composable
private fun Timetable(a: Agenda, r: Remote, now: Long, zone: ZoneId, h24: Boolean, onPlan: () -> Unit, modifier: Modifier) {
    val ctx = LocalContext.current
    val cur = a.current(now)
    val nx = a.next(now)
    Card(modifier.fillMaxWidth()) {
        Column {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text("ON THE TIMETABLE", style = Z.label(), modifier = Modifier.weight(1f))
                Row(Modifier.press(onClick = onPlan).padding(4.dp), verticalAlignment = Alignment.CenterVertically) {
                    Text("WHOLE DAY", style = Z.label(Z.silver).copy(fontSize = 10.sp))
                    Icon("right", Modifier.size(16.dp), Z.silver)
                }
            }
            Spacer(Modifier.height(12.dp))
            if (cur == null && nx == null) {
                Text("Nothing else planned today.", style = Z.title(Z.moon2, 20).copy(fontStyle = FontStyle.Italic))
                return@Column
            }
            if (cur != null) Slot("NOW · UNTIL ${Fmt.time(cur.end, zone, h24)}", cur, now, live = true, canStart = !r.focusing && r.ref != cur.id) {
                Remo.start(ctx, r, cur.id, cur.title, ((cur.end - now + 59) / 60).toInt().coerceIn(5, 240))
            }
            if (cur != null && nx != null) Spacer(Modifier.height(14.dp))
            if (nx != null) Slot("NEXT · ${Fmt.time(nx.at, zone, h24)} · ${Fmt.until(nx.at - now).uppercase()}", nx, now, live = false,
                canStart = nx.kind == "block" && !r.focusing && cur == null) {
                Remo.start(ctx, r, nx.id, nx.title, nx.mins.coerceIn(5, 240))
            }
        }
    }
}

@Composable
private fun Slot(kicker: String, i: Item, now: Long, live: Boolean, canStart: Boolean, start: () -> Unit) {
    Column {
        Text(kicker, style = Z.label(if (live) Z.goldHi else Z.silver).copy(fontSize = 10.sp))
        Spacer(Modifier.height(4.dp))
        Row(verticalAlignment = Alignment.CenterVertically) {
            Box(Modifier.size(7.dp).background(kindColor(i), CutCornerShape(50)))
            Spacer(Modifier.width(10.dp))
            Text(i.title, style = Z.title(Z.moon, 21), maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f))
            AnimatedVisibility(canStart, enter = fadeIn(tween(Ease.D2)) + scaleIn(tween(Ease.D2), .8f), exit = fadeOut(tween(Ease.D1))) {
                Row(
                    Modifier.press(onClick = start).border(1.dp, Z.line, CutCornerShape(6.dp)).padding(horizontal = 10.dp, vertical = 6.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Canvas(Modifier.size(10.dp)) { playPause(0f, Z.goldHi) }
                    Spacer(Modifier.width(6.dp))
                    Text("FOCUS", style = Z.label(Z.goldHi).copy(fontSize = 10.sp))
                }
            }
        }
        if (live && i.mins > 0) {
            Spacer(Modifier.height(10.dp))
            val f = ((now - i.at).toFloat() / (i.mins * 60)).coerceIn(0f, 1f)
            val shown by animateFloatAsState(f, tween(Ease.D4, easing = Ease.out), label = "slot")
            Box(Modifier.fillMaxWidth().height(3.dp).background(Z.line2)) {
                Box(Modifier.fillMaxWidth(shown).height(3.dp).background(Z.metal))
            }
        }
    }
}

@Composable
private fun TodayStrip(a: Agenda, r: Remote, now: Long, zone: ZoneId, modifier: Modifier) {
    val today = java.time.LocalDate.now(zone)
    val l = a.on(today, zone)
    val done = l.count { it.done }
    Row(modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(14.dp)) {
        Stat(Modifier.weight(1f), "FOCUSED TODAY", if (r.todayNow(now) < 60) "—" else Fmt.mins((r.todayNow(now) / 60).toInt()))
        Stat(Modifier.weight(1f), "DONE TODAY", if (l.isEmpty()) "—" else "$done of ${l.size}")
    }
}

@Composable
private fun Stat(modifier: Modifier, label: String, value: String) {
    Card(modifier) {
        Column {
            Text(label, style = Z.label(Z.silver).copy(fontSize = 10.sp))
            Spacer(Modifier.height(6.dp))
            AnimatedContent(value, transitionSpec = { fade() }, label = "stat") { v -> Text(v, style = Z.title(Z.moon, 26)) }
        }
    }
}

/** the remote's toast: slides up from the bottom, leaves after a few seconds */
@Composable
internal fun Toast(st: Store, modifier: Modifier) {
    val msg by st.toast.collectAsState()
    LaunchedEffect(msg) {
        if (msg != null) {
            delay(4500)
            st.toast.value = null
        }
    }
    AnimatedVisibility(msg != null, modifier, enter = slideInVertically(tween(Ease.D3, easing = Ease.out)) { it } + fadeIn(tween(Ease.D2)),
        exit = slideOutVertically(tween(Ease.D2)) { it } + fadeOut(tween(Ease.D1))) {
        val m = remember(msg) { msg ?: "" }
        Box(
            Modifier.padding(16.dp).press { st.toast.value = null }.background(Color(0xF2141831), CardShape).border(1.dp, Z.crimsonHi.copy(alpha = .5f), CardShape)
                .padding(horizontal = 18.dp, vertical = 14.dp),
        ) { Text(m, style = Z.body(Z.moon)) }
    }
}
