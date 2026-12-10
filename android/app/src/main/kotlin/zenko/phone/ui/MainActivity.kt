package zenko.phone.ui

import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.provider.Settings as AndroidSettings
import androidx.activity.ComponentActivity
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.CutCornerShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.content.ContextCompat
import androidx.health.connect.client.HealthConnectClient
import androidx.health.connect.client.PermissionController
import com.google.mlkit.vision.barcode.common.Barcode
import com.google.mlkit.vision.codescanner.GmsBarcodeScannerOptions
import com.google.mlkit.vision.codescanner.GmsBarcodeScanning
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import kotlinx.coroutines.launch
import zenko.core.Agenda
import zenko.core.Answers
import zenko.core.Fmt
import zenko.core.HealthDay
import zenko.core.Item
import zenko.core.sleepWords
import zenko.phone.HealthRepo
import zenko.phone.Net
import zenko.phone.Store
import zenko.phone.Sync

class MainActivity : ComponentActivity() {
    private var stoppedAt = 0L

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        setContent { App(openBedside = ::openBedside) }
    }

    override fun onStart() {
        super.onStart()
        Sync.now(this)
        // opening Zenko while it charges goes straight to the bedside clock (not when you've just left it;
        // Settings can turn this off)
        val st = Store.get(this)
        val bm = getSystemService(android.os.BatteryManager::class.java)
        val quiet = System.currentTimeMillis() - maxOf(stoppedAt, BedsideActivity.closedAt) < 60_000
        if (!quiet && st.pairing.value != null && st.settings.value.autoBedside && bm?.isCharging == true) openBedside()
    }

    override fun onStop() {
        super.onStop()
        stoppedAt = System.currentTimeMillis()
    }

    private fun openBedside() = startActivity(Intent(this, BedsideActivity::class.java))
}

private enum class Tab(val label: String, val icon: String) { Today("Today", "shrine"), Health("Health", "flame"), Ask("Ask", "chat") }

@Composable
internal fun App(openBedside: () -> Unit, startSettings: Boolean = false) {
    val ctx = LocalContext.current
    val st = remember { Store.get(ctx) }
    val pairing by st.pairing.collectAsState()
    val notif = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) {}
    LaunchedEffect(pairing) {
        if (pairing != null && Build.VERSION.SDK_INT >= 33 &&
            ContextCompat.checkSelfPermission(ctx, Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED
        ) notif.launch(Manifest.permission.POST_NOTIFICATIONS)
    }
    Box(Modifier.fillMaxSize().background(Z.ink)) {
        Canvas(Modifier.fillMaxSize()) {
            drawRect(Brush.radialGradient(listOf(Color(0xFF1A2046), Z.ink, Z.obsidian), center = Offset(size.width * .5f, 0f), radius = size.maxDimension * .9f))
        }
        if (pairing == null) PairScreen(st) else Home(st, openBedside, startSettings)
    }
}

// ------------------------------------------------------------------------------------------------ pairing

@Composable
private fun PairScreen(st: Store) {
    val ctx = LocalContext.current
    var paste by remember { mutableStateOf("") }
    var err by remember { mutableStateOf("") }
    fun tryCode(c: String) {
        if (st.pair(c)) { err = ""; Sync.now(ctx) } else err = "That isn't a Zenko pairing code. Try scanning again~"
    }
    Column(
        Modifier.fillMaxSize().statusBarsPadding().navigationBarsPadding().imePadding().verticalScroll(rememberScrollState()).padding(28.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Spacer(Modifier.height(30.dp))
        Seal(Modifier.size(84.dp))
        Spacer(Modifier.height(24.dp))
        Wordmark(Modifier.size(220.dp, 38.dp))
        Spacer(Modifier.height(14.dp))
        Ornament()
        Spacer(Modifier.height(14.dp))
        Text("Your bedside companion", style = Z.title(Z.moon2, 26).copy(fontStyle = androidx.compose.ui.text.font.FontStyle.Italic), textAlign = TextAlign.Center)
        Spacer(Modifier.height(10.dp))
        Spacer(Modifier.height(16.dp))
        Card(Modifier.fillMaxWidth()) {
            Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                Text("PAIR WITH YOUR LAPTOP", style = Z.label())
                Step("1", "Open Zenko on the laptop and type “pair phone” in her chat.")
                Step("2", "A page with a square code opens. Scan it here.")
                Step("3", "Your plans, emas and study blocks arrive, and your Fitbit data goes back to the Exercise tab.")
            }
        }
        Spacer(Modifier.height(18.dp))
        GoldButton("Scan the code") {
            val opts = GmsBarcodeScannerOptions.Builder().setBarcodeFormats(Barcode.FORMAT_QR_CODE).build()
            GmsBarcodeScanning.getClient(ctx, opts).startScan()
                .addOnSuccessListener { b -> tryCode(b.rawValue ?: "") }
                .addOnFailureListener { err = "The scanner couldn't start (${it.message}). Paste the code instead." }
        }
        Spacer(Modifier.height(16.dp))
        Text("or paste the code from the page", style = Z.body(Z.silver).copy(fontSize = 13.sp))
        Spacer(Modifier.height(8.dp))
        Field(paste, { paste = it }, "ZENKO1:…", onGo = { tryCode(paste) })
        if (paste.isNotBlank()) {
            Spacer(Modifier.height(10.dp))
            GhostButton("Pair") { tryCode(paste) }
        }
        if (err.isNotEmpty()) Text(err, style = Z.body(Z.crimsonHi), modifier = Modifier.padding(top = 12.dp), textAlign = TextAlign.Center)
    }
}

@Composable
private fun Step(n: String, text: String) {
    Row {
        Text(n, style = Z.title(Z.gold, 20), modifier = Modifier.width(26.dp))
        Text(text, style = Z.body())
    }
}

@Composable
fun GoldButton(text: String, modifier: Modifier = Modifier, onClick: () -> Unit) {
    Box(
        modifier.background(Z.metal, CutCornerShape(8.dp)).clickable(onClick = onClick).padding(horizontal = 26.dp, vertical = 14.dp),
        contentAlignment = Alignment.Center,
    ) { Text(text.uppercase(), style = Z.label(Z.ink).copy(fontSize = 12.sp)) }
}

@Composable
fun GhostButton(text: String, modifier: Modifier = Modifier, onClick: () -> Unit) {
    Box(
        modifier.border(1.dp, Z.line, CutCornerShape(8.dp)).clickable(onClick = onClick).padding(horizontal = 20.dp, vertical = 11.dp),
        contentAlignment = Alignment.Center,
    ) { Text(text.uppercase(), style = Z.label(Z.goldHi)) }
}

@Composable
private fun Field(value: String, onChange: (String) -> Unit, hint: String, modifier: Modifier = Modifier, onGo: () -> Unit) {
    BasicTextField(
        value, onChange, singleLine = true,
        textStyle = Z.body(),
        cursorBrush = SolidColor(Z.gold),
        keyboardOptions = KeyboardOptions(imeAction = ImeAction.Go),
        keyboardActions = KeyboardActions(onGo = { onGo() }, onSend = { onGo() }),
        modifier = modifier.fillMaxWidth().background(Color(0xFF0D101C), CutCornerShape(8.dp)).border(1.dp, Z.line2, CutCornerShape(8.dp))
            .padding(horizontal = 16.dp, vertical = 14.dp),
        decorationBox = { inner ->
            Box {
                if (value.isEmpty()) Text(hint, style = Z.body(Z.silver2))
                inner()
            }
        },
    )
}

// ------------------------------------------------------------------------------------------------ home

@Composable
private fun Home(st: Store, openBedside: () -> Unit, startSettings: Boolean = false) {
    var tab by remember { mutableStateOf(Tab.Today) }
    var settings by remember { mutableStateOf(startSettings) }
    Column(Modifier.fillMaxSize().statusBarsPadding()) {
        TopBar(st, onSettings = { settings = true }, openBedside = openBedside)
        Box(Modifier.weight(1f)) {
            AnimatedContent(tab, transitionSpec = { fadeIn() togetherWith fadeOut() }, label = "tab") { t ->
                when (t) {
                    Tab.Today -> TodayTab(st)
                    Tab.Health -> HealthTab(st)
                    Tab.Ask -> AskTab(st)
                }
            }
        }
        Row(
            Modifier.fillMaxWidth().background(Color(0xF20B0D15)).navigationBarsPadding().padding(vertical = 6.dp),
            horizontalArrangement = Arrangement.SpaceEvenly,
        ) {
            for (t in Tab.entries) {
                val on = t == tab
                Column(
                    Modifier.clickable { tab = t }.padding(horizontal = 22.dp, vertical = 8.dp),
                    horizontalAlignment = Alignment.CenterHorizontally,
                ) {
                    Icon(t.icon, Modifier.size(22.dp), if (on) Z.gold else Z.silver2)
                    Text(t.label.uppercase(), style = Z.label(if (on) Z.goldHi else Z.silver2).copy(fontSize = 10.sp))
                    Box(Modifier.padding(top = 4.dp).size(width = 18.dp, height = 1.dp).background(if (on) Z.gold else Color.Transparent))
                }
            }
        }
    }
    if (settings) SettingsSheet(st) { settings = false }
}

@Composable
private fun TopBar(st: Store, onSettings: () -> Unit, openBedside: () -> Unit) {
    val agenda by st.agenda.collectAsState()
    val synced by st.syncedAt.collectAsState()
    val err by st.syncError.collectAsState()
    val now = rememberNow() / 1000
    val zt = Instant.ofEpochSecond(now).atZone(ZoneId.systemDefault())
    val hello = when (zt.hour) { in 4..11 -> "Ohayō"; in 12..17 -> "Konnichiwa"; else -> "Konbanwa" }
    Row(Modifier.fillMaxWidth().padding(start = 22.dp, end = 12.dp, top = 12.dp, bottom = 6.dp), verticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.weight(1f)) {
            Text("$hello${agenda.name.takeIf { it.isNotBlank() }?.let { ", ${it.split(" ").first()}" } ?: ""}", style = Z.title(Z.moon, 26))
            val ago = now - synced
            Text(
                when {
                    err.isNotBlank() && synced == 0L -> "Can't reach the sync yet: $err"
                    synced == 0L -> "Waiting for your laptop's first plan…"
                    agenda.sentAt == 0L -> "Paired. Open Zenko on the laptop to send your plan."
                    else -> "Plan from your laptop, " + (if (now - agenda.sentAt < 120) "just now" else Fmt.until(now - agenda.sentAt).removePrefix("in ") + " ago") +
                        (if (ago > 1800) " · offline" else "")
                },
                style = Z.body(Z.silver).copy(fontSize = 12.sp), maxLines = 1, overflow = TextOverflow.Ellipsis,
            )
        }
        Box(Modifier.clickable(onClick = openBedside).padding(10.dp)) { Icon("moon", Modifier.size(24.dp), Z.gold) }
        Box(Modifier.clickable(onClick = onSettings).padding(10.dp)) { Icon("crest", Modifier.size(24.dp), Z.silver) }
    }
}

// ------------------------------------------------------------------------------------------------ Today

@Composable
private fun TodayTab(st: Store) {
    val ctx = LocalContext.current
    val agenda by st.agenda.collectAsState()
    val s by st.settings.collectAsState()
    val ms = rememberNow()
    val now = ms / 1000
    val zone = ZoneId.systemDefault()
    val today = LocalDate.now(zone)
    LazyColumn(Modifier.fillMaxSize(), contentPadding = androidx.compose.foundation.layout.PaddingValues(18.dp), verticalArrangement = Arrangement.spacedBy(14.dp)) {
        item {
            Card(Modifier.fillMaxWidth(), accent = true) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Column(Modifier.weight(1f)) {
                        val cur = agenda.current(now)
                        val nx = agenda.next(now)
                        val f = cur ?: nx
                        Text(if (f == null) "ALL CLEAR" else if (f === cur) "NOW  ·  UNTIL ${Fmt.time(f.end, zone, s.h24)}" else "NEXT  ·  ${Fmt.until(f.at - now).uppercase()}", style = Z.label())
                        Spacer(Modifier.height(4.dp))
                        Text(f?.title ?: "Nothing else today", style = Z.title(Z.moon, 26), maxLines = 2, overflow = TextOverflow.Ellipsis)
                        if (f != null) Text(if (f === cur) "${Fmt.mins(f.mins)} block" else "at ${Fmt.time(f.at, zone, s.h24)}", style = Z.body(Z.silver))
                    }
                    Icon(if (agenda.current(now) != null) "flame" else "clock", Modifier.size(44.dp), Z.gold.copy(alpha = .8f))
                }
            }
        }
        val todays = agenda.on(today, zone)
        item { Text("TODAY  ·  ${todays.count { it.done }}/${todays.size}", style = Z.label(Z.silver)) }
        if (todays.isEmpty()) item { Text("Nothing planned. Add emas or blocks on the laptop and they appear here.", style = Z.body(Z.silver)) }
        items(todays, key = { "t" + it.id }) { i -> ItemRow(i, now, zone, s.h24) { Sync.done(ctx, i.id) } }
        if (agenda.anytime.isNotEmpty()) {
            item { Text("ANYTIME EMAS", style = Z.label(Z.silver), modifier = Modifier.padding(top = 8.dp)) }
            items(agenda.anytime, key = { "a" + it.id }) { i -> ItemRow(i, now, zone, s.h24) { Sync.done(ctx, i.id) } }
        }
        for (k in 1..6) {
            val day = today.plusDays(k.toLong())
            val l = agenda.on(day, zone).filter { !it.done }
            if (l.isEmpty()) continue
            item { Text(Fmt.dayWord(day, today).uppercase(), style = Z.label(Z.silver), modifier = Modifier.padding(top = 8.dp)) }
            items(l, key = { "d$k" + it.id }) { i -> ItemRow(i, now, zone, s.h24, null) }
        }
        if (agenda.soon.isNotEmpty()) {
            item { Text("FURTHER OUT", style = Z.label(Z.silver), modifier = Modifier.padding(top = 8.dp)) }
            item {
                LazyRow(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    items(agenda.soon) { x ->
                        Card {
                            Column {
                                Text(x.kind.ifBlank { "DUE" }.uppercase(), style = Z.label(Z.crimsonHi))
                                Text(x.title, style = Z.title(Z.moon, 18), maxLines = 1)
                                Text(Fmt.daysLeft(x.date, today), style = Z.body(Z.silver))
                            }
                        }
                    }
                }
            }
        }
        item { Spacer(Modifier.height(20.dp)) }
    }
}

@Composable
private fun ItemRow(i: Item, now: Long, zone: ZoneId, h24: Boolean, onDone: (() -> Unit)?) {
    val past = !i.allDay && i.at != 0L && maxOf(i.end, i.at + 60) < now
    Row(
        Modifier.fillMaxWidth().background(Color(0x990D101C), CutCornerShape(8.dp)).border(1.dp, Z.line2, CutCornerShape(8.dp))
            .padding(horizontal = 14.dp, vertical = 12.dp).alpha(if (i.done) .45f else 1f),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            when { i.at == 0L -> "—"; i.allDay -> "all day"; else -> Fmt.time(i.at, zone, h24) },
            style = Z.body(if (past && !i.done) Z.silver2 else Z.silver).copy(fontSize = 14.sp), modifier = Modifier.width(62.dp),
        )
        Box(Modifier.size(6.dp).background(kindColor(i), CircleShape))
        Spacer(Modifier.width(12.dp))
        Column(Modifier.weight(1f)) {
            Text(i.title, style = Z.body(), maxLines = 2, overflow = TextOverflow.Ellipsis)
            val sub = listOfNotNull(
                when (i.kind) { "block" -> if (i.isStudy) "study" else "block"; "deadline" -> i.cat.ifBlank { "deadline" }; else -> "ema" },
                if (i.kind == "block" && i.mins > 0) Fmt.mins(i.mins) else null,
                if (i.late) "missed" else null,
            ).joinToString(" · ")
            Text(sub, style = Z.body(Z.silver2).copy(fontSize = 12.sp))
        }
        if (onDone != null) {
            Box(
                Modifier.size(30.dp).border(1.dp, if (i.done) Z.jade else Z.line, CircleShape).background(if (i.done) Z.jade.copy(alpha = .25f) else Color.Transparent, CircleShape)
                    .clickable(enabled = !i.done, onClick = onDone),
                contentAlignment = Alignment.Center,
            ) { if (i.done) Icon("check", Modifier.size(16.dp), Z.jadeHi) }
        }
    }
}

// ------------------------------------------------------------------------------------------------ Health

@Composable
private fun HealthTab(st: Store) {
    val ctx = LocalContext.current
    val health by st.health.collectAsState()
    val s by st.settings.collectAsState()
    val scope = rememberCoroutineScope()
    var granted by remember { mutableStateOf<Set<String>?>(null) }
    var busy by remember { mutableStateOf(false) }
    val sdk = remember { HealthRepo.status(ctx) }
    suspend fun refresh() {
        busy = true
        granted = HealthRepo.granted(ctx)
        val days = HealthRepo.read(ctx)
        if (days.isNotEmpty()) st.saveHealth(days)
        Sync.run(ctx)
        busy = false
    }
    val ask = rememberLauncherForActivityResult(PermissionController.createRequestPermissionResultContract()) { scope.launch { refresh() } }
    LaunchedEffect(Unit) { refresh() }
    val zone = ZoneId.systemDefault()
    val today = LocalDate.now(zone)
    val d = health.firstOrNull { it.day == today }
    val night = health.firstOrNull { it.day == today && it.sleepMin > 0 } ?: health.lastOrNull { it.sleepMin > 0 }
    LazyColumn(Modifier.fillMaxSize(), contentPadding = androidx.compose.foundation.layout.PaddingValues(18.dp), verticalArrangement = Arrangement.spacedBy(14.dp)) {
        if (sdk != HealthConnectClient.SDK_AVAILABLE) item {
            Card(Modifier.fillMaxWidth(), accent = true) {
                Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    Text("HEALTH CONNECT NEEDED", style = Z.label())
                    Text("Your Fitbit shares through Android's Health Connect. Install or update it, then come back.", style = Z.body())
                    GoldButton("Get Health Connect") {
                        ctx.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse("market://details?id=com.google.android.apps.healthdata")).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
                    }
                }
            }
        } else if (granted != null && granted!!.intersect(HealthRepo.PERMS).isEmpty()) item {
            Card(Modifier.fillMaxWidth(), accent = true) {
                Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    Text("CONNECT YOUR FITBIT", style = Z.label())
                    Text("1. In the Google Health app: Connections > Apps and services > Health Connect, turn sharing on.", style = Z.body())
                    Text("2. Then let Zenko read it. She only reads; nothing is changed.", style = Z.body())
                    GoldButton("Allow reading") { scope.launch { ask.launch(HealthRepo.wanted(ctx)) } }
                }
            }
        }
        item {
            Card(Modifier.fillMaxWidth()) {
                Column {
                    Text("SLEEP  ·  ${night?.let { Fmt.dayWord(it.day, today).uppercase() } ?: "LAST NIGHT"}", style = Z.label())
                    Spacer(Modifier.height(6.dp))
                    Text(night?.let { Fmt.mins(it.sleepMin) } ?: "—", style = Z.title(Z.moon, 40))
                    if (night != null) {
                        Text(sleepWords(night) + if (night.sleepStart > 0) "  ·  ${Fmt.time(night.sleepStart, zone, s.h24)} – ${Fmt.time(night.sleepEnd, zone, s.h24)}" else "", style = Z.body(Z.silver))
                        Spacer(Modifier.height(12.dp))
                        StageBar(night)
                    }
                }
            }
        }
        item {
            Row(horizontalArrangement = Arrangement.spacedBy(14.dp)) {
                Card(Modifier.weight(1f)) {
                    Column(horizontalAlignment = Alignment.CenterHorizontally, modifier = Modifier.fillMaxWidth()) {
                        Text("STEPS", style = Z.label())
                        Spacer(Modifier.height(8.dp))
                        Box(Modifier.size(110.dp), contentAlignment = Alignment.Center) {
                            val f = ((d?.steps ?: 0).toFloat() / s.stepGoal).coerceIn(0f, 1f)
                            Canvas(Modifier.fillMaxSize()) {
                                drawArc(Z.line2, -90f, 360f, false, style = Stroke(9f))
                                drawArc(Z.metal, -90f, 360f * f, false, style = Stroke(9f, cap = StrokeCap.Round))
                            }
                            Text(Fmt.group(d?.steps ?: 0), style = Z.title(Z.moon, 22))
                        }
                        Text(d?.distanceM?.takeIf { it > 0 }?.let { "%.1f km".format(it / 1000f) } ?: "goal ${Fmt.group(s.stepGoal.toLong())}", style = Z.body(Z.silver))
                    }
                }
                Card(Modifier.weight(1f)) {
                    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                        Text("HEART", style = Z.label())
                        Text(d?.rhr?.takeIf { it > 0 }?.let { "$it" } ?: "—", style = Z.title(Z.moon, 36))
                        Text("resting bpm", style = Z.body(Z.silver).copy(fontSize = 12.sp))
                        if ((d?.hrAvg ?: 0) > 0) Text("avg ${d!!.hrAvg} · ${d.hrMin}–${d.hrMax}", style = Z.body(Z.silver).copy(fontSize = 13.sp))
                        Text("ENERGY", style = Z.label(), modifier = Modifier.padding(top = 4.dp))
                        Text(d?.kcal?.takeIf { it > 0 }?.let { "${Fmt.group(it.toLong())} kcal" } ?: "—", style = Z.title(Z.moon, 20))
                    }
                }
            }
        }
        val works = health.flatMap { h -> h.workouts.map { h.day to it } }.sortedByDescending { it.second.start }.take(5)
        if (works.isNotEmpty()) item {
            Card(Modifier.fillMaxWidth()) {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text("WORKOUTS", style = Z.label())
                    for ((day, w) in works) Row {
                        Text(Fmt.dayWord(day, today), style = Z.body(Z.silver), modifier = Modifier.width(96.dp))
                        Text("${w.type} · ${Fmt.mins(w.mins)}" + if (w.kcal > 0) " · ${w.kcal} kcal" else "", style = Z.body())
                    }
                }
            }
        }
        if (health.size >= 2) item {
            Card(Modifier.fillMaxWidth()) {
                Column {
                    Text("THIS WEEK", style = Z.label())
                    Spacer(Modifier.height(10.dp))
                    Bars(health.takeLast(7), "steps", { it.steps.toFloat() }, s.stepGoal.toFloat(), Z.gold)
                    Spacer(Modifier.height(14.dp))
                    Bars(health.takeLast(7), "sleep", { it.sleepMin / 60f }, 8f, Z.foxfire)
                }
            }
        }
        item {
            Text(
                if (busy) "Reading Health Connect…" else "Your laptop's Exercise tab gets these numbers too.",
                style = Z.body(Z.silver2).copy(fontSize = 12.sp), modifier = Modifier.fillMaxWidth(), textAlign = TextAlign.Center,
            )
        }
    }
}

@Composable
private fun StageBar(d: HealthDay) {
    val parts = listOf(d.deep to Color(0xFF3D4BA8), d.light to Color(0xFF7D8CFF), d.rem to Color(0xFF6FB8FF), d.awake to Z.crimsonHi).filter { it.first > 0 }
    val total = parts.sumOf { it.first }.coerceAtLeast(1)
    Row(Modifier.fillMaxWidth().height(8.dp)) {
        for ((m, c) in parts) Box(Modifier.weight(m.toFloat() / total).fillMaxHeight().background(c))
    }
    Spacer(Modifier.height(6.dp))
    Row(horizontalArrangement = Arrangement.spacedBy(14.dp)) {
        for ((name, m) in listOf("deep" to d.deep, "light" to d.light, "REM" to d.rem, "awake" to d.awake)) if (m > 0) Text("$name ${Fmt.mins(m)}", style = Z.body(Z.silver).copy(fontSize = 12.sp))
    }
}

@Composable
private fun Bars(days: List<HealthDay>, label: String, v: (HealthDay) -> Float, goal: Float, color: Color) {
    val mx = maxOf(goal, days.maxOfOrNull(v) ?: 0f).coerceAtLeast(1f)
    Row(verticalAlignment = Alignment.Bottom) {
        Text(label.uppercase(), style = Z.label(Z.silver2).copy(fontSize = 9.sp), modifier = Modifier.width(52.dp))
        for (d in days) Column(Modifier.weight(1f), horizontalAlignment = Alignment.CenterHorizontally) {
            Canvas(Modifier.width(14.dp).height(56.dp)) {
                val h = size.height * (v(d) / mx)
                drawRoundRect(color.copy(alpha = .18f), size = Size(size.width, size.height), cornerRadius = CornerRadius(3f))
                drawRoundRect(color, topLeft = Offset(0f, size.height - h), size = Size(size.width, h), cornerRadius = CornerRadius(3f))
                val gy = size.height * (1 - goal / mx)
                drawLine(Z.goldHi.copy(alpha = .5f), Offset(-4f, gy), Offset(size.width + 4f, gy), 1f)
            }
            Text(d.day.dayOfWeek.name.take(1), style = Z.label(Z.silver2).copy(fontSize = 9.sp))
        }
    }
}

// ------------------------------------------------------------------------------------------------ Ask

@Composable
private fun AskTab(st: Store) {
    val chat by st.chat.collectAsState()
    val agenda by st.agenda.collectAsState()
    val health by st.health.collectAsState()
    val pairing by st.pairing.collectAsState()
    val s by st.settings.collectAsState()
    var q by remember { mutableStateOf("") }
    var thinking by remember { mutableStateOf(false) }
    val scope = rememberCoroutineScope()
    val list = rememberLazyListState()
    LaunchedEffect(chat.size, thinking) { if (chat.isNotEmpty()) list.animateScrollToItem(chat.size + (if (thinking) 1 else 0)) }
    fun send(text: String) {
        val t = text.trim()
        if (t.isEmpty() || thinking) return
        q = ""
        val history = chat
        st.addChat(Store.Msg(true, t))
        val now = System.currentTimeMillis() / 1000
        val ans = Answers(agenda, health, ZoneId.systemDefault(), s.h24)
        val local = ans.local(t, now)
        if (local != null) { st.addChat(Store.Msg(false, local)); return }
        val p = pairing
        if (p == null || p.geminiKey.isBlank()) {
            st.addChat(Store.Msg(false, "I can answer about your plan, sleep, steps and heart here. For anything else, turn on my online brain on the laptop (Settings) and pair again~"))
            return
        }
        thinking = true
        scope.launch {
            val a = Net.gemini(p.geminiKey, p.model, Answers.system(agenda.name) + "\n\n" + ans.context(now), history, t)
            st.addChat(Store.Msg(false, a))
            thinking = false
        }
    }
    Column(Modifier.fillMaxSize().imePadding()) {
        LazyColumn(Modifier.weight(1f).fillMaxWidth(), state = list, contentPadding = androidx.compose.foundation.layout.PaddingValues(18.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            item {
                Column(Modifier.fillMaxWidth(), horizontalAlignment = Alignment.CenterHorizontally) {
                    Seal(Modifier.size(56.dp))
                    Spacer(Modifier.height(14.dp))
                    Text("Ask Zenko", style = Z.title(Z.moon, 28))
                    Ornament(Modifier.padding(vertical = 8.dp).size(160.dp, 10.dp))
                    Text("what's next · how did I sleep · when is my bio test", style = Z.body(Z.silver).copy(fontSize = 12.sp))
                }
            }
            items(chat.size) { k ->
                val m = chat[k]
                Row(Modifier.fillMaxWidth(), horizontalArrangement = if (m.me) Arrangement.End else Arrangement.Start) {
                    Box(
                        Modifier.widthIn(max = 300.dp)
                            .background(if (m.me) Z.indigo2 else Color(0xE6141831), RoundedCornerShape(14.dp, 14.dp, if (m.me) 4.dp else 14.dp, if (m.me) 14.dp else 4.dp))
                            .border(1.dp, if (m.me) Color.Transparent else Z.line2, RoundedCornerShape(14.dp, 14.dp, if (m.me) 4.dp else 14.dp, if (m.me) 14.dp else 4.dp))
                            .padding(horizontal = 14.dp, vertical = 10.dp),
                    ) { Text(m.text, style = Z.body(if (m.me) Z.moon else Z.moon2)) }
                }
            }
            if (thinking) item { Text("Zenko is thinking…", style = Z.body(Z.silver)) }
        }
        LazyRow(contentPadding = androidx.compose.foundation.layout.PaddingValues(horizontal = 18.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            items(listOf("What's next?", "What's left today?", "Tomorrow?", "How did I sleep?", "Steps today?")) { c ->
                Box(Modifier.border(1.dp, Z.line, CutCornerShape(6.dp)).clickable { send(c) }.padding(horizontal = 12.dp, vertical = 8.dp)) {
                    Text(c, style = Z.body(Z.goldHi).copy(fontSize = 13.sp))
                }
            }
        }
        Row(Modifier.padding(18.dp), verticalAlignment = Alignment.CenterVertically) {
            Field(q, { q = it }, "Ask Zenko…", Modifier.weight(1f), onGo = { send(q) })
            Spacer(Modifier.width(10.dp))
            GoldButton("Ask") { send(q) }
        }
    }
}


// ------------------------------------------------------------------------------------------------ settings

@Composable
private fun SettingsSheet(st: Store, close: () -> Unit) {
    val ctx = LocalContext.current
    val s by st.settings.collectAsState()
    var confirmUnpair by remember { mutableStateOf(false) }
    // the phone's own back gesture closes Settings too, instead of leaving the app
    androidx.activity.compose.BackHandler(onBack = close)
    Box(Modifier.fillMaxSize().background(Color(0xCC000000)).clickable(onClick = close), contentAlignment = Alignment.BottomCenter) {
        Column(
            Modifier.fillMaxWidth().background(Z.ink2, RoundedCornerShape(topStart = 18.dp, topEnd = 18.dp)).border(1.dp, Z.line2, RoundedCornerShape(topStart = 18.dp, topEnd = 18.dp))
                .clickable(enabled = false) {}.navigationBarsPadding().verticalScroll(rememberScrollState()).padding(22.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Row(
                    Modifier.clickable(onClick = close).padding(end = 14.dp, top = 6.dp, bottom = 6.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Icon("left", Modifier.size(22.dp), Z.gold)
                    Spacer(Modifier.width(6.dp))
                    Text("BACK", style = Z.label(Z.goldHi))
                }
                Spacer(Modifier.weight(1f))
                Text("SETTINGS", style = Z.label())
                Spacer(Modifier.weight(1f))
                Box(Modifier.clickable(onClick = close).padding(6.dp)) { Icon("x", Modifier.size(20.dp), Z.silver) }
            }
            Toggle("24-hour clock", s.h24) { v -> st.update { it.copy(h24 = v) } }
            Toggle("Open the bedside clock when I open Zenko while charging", s.autoBedside) { v -> st.update { it.copy(autoBedside = v) } }
            Toggle("Night red after bedtime and in a dark room", s.nightRed) { v -> st.update { it.copy(nightRed = v) } }
            Stepper("Night starts", hm(s.nightFrom)) { d -> st.update { it.copy(nightFrom = (it.nightFrom + d * 30).mod(1440)) } }
            Stepper("Night ends", hm(s.nightTo)) { d -> st.update { it.copy(nightTo = (it.nightTo + d * 30).mod(1440)) } }
            Stepper("Daily step goal", Fmt.group(s.stepGoal.toLong())) { d -> st.update { it.copy(stepGoal = (it.stepGoal + d * 500).coerceIn(1000, 40000)) } }
            Text("SCREEN SAVER", style = Z.label(), modifier = Modifier.padding(top = 6.dp))
            Text("Make the bedside clock appear by itself whenever the phone charges: choose \"Zenko bedside\" as the screen saver and start it while charging.", style = Z.body(Z.silver))
            GhostButton("Open screen saver settings") {
                runCatching { ctx.startActivity(Intent(AndroidSettings.ACTION_DREAM_SETTINGS).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) }
                    .onFailure { ctx.startActivity(Intent(AndroidSettings.ACTION_DISPLAY_SETTINGS).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) }
            }
            Text("LAPTOP", style = Z.label(), modifier = Modifier.padding(top = 6.dp))
            GhostButton(if (confirmUnpair) "Tap again to unpair" else "Pair again / unpair") {
                if (confirmUnpair) { st.unpair(); close() } else confirmUnpair = true
            }
            GhostButton("Clear Ask history") { st.clearChat() }
        }
    }
}

private fun hm(m: Int) = "%02d:%02d".format(m / 60, m % 60)

@Composable
private fun Toggle(label: String, on: Boolean, set: (Boolean) -> Unit) {
    Row(verticalAlignment = Alignment.CenterVertically) {
        Text(label, style = Z.body(), modifier = Modifier.weight(1f))
        Switch(on, set, colors = SwitchDefaults.colors(checkedThumbColor = Z.ink, checkedTrackColor = Z.gold, uncheckedThumbColor = Z.silver, uncheckedTrackColor = Z.ink, uncheckedBorderColor = Z.line))
    }
}

@Composable
private fun Stepper(label: String, value: String, step: (Int) -> Unit) {
    Row(verticalAlignment = Alignment.CenterVertically) {
        Text(label, style = Z.body(), modifier = Modifier.weight(1f))
        Box(Modifier.clickable { step(-1) }.padding(10.dp)) { Text("−", style = Z.title(Z.gold, 22)) }
        Text(value, style = Z.body(Z.goldHi), modifier = Modifier.width(70.dp), textAlign = TextAlign.Center)
        Box(Modifier.clickable { step(1) }.padding(10.dp)) { Text("+", style = Z.title(Z.gold, 22)) }
    }
}
