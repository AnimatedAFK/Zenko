package zenko.phone

import android.app.AlarmManager
import android.app.Application
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.media.AudioAttributes
import android.os.Build
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import androidx.work.Constraints
import androidx.work.CoroutineWorker
import androidx.work.ExistingPeriodicWorkPolicy
import androidx.work.ExistingWorkPolicy
import androidx.work.NetworkType
import androidx.work.OneTimeWorkRequestBuilder
import androidx.work.PeriodicWorkRequestBuilder
import androidx.work.WorkManager
import androidx.work.WorkerParameters
import java.time.ZoneId
import java.util.concurrent.TimeUnit
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import org.json.JSONObject
import zenko.core.HealthDay
import zenko.core.Ring
import zenko.core.Rings

class ZenkoApp : Application() {
    override fun onCreate() {
        super.onCreate()
        Notify.channels(this)
        SyncWorker.schedule(this)
        Alarms.reschedule(this)
    }
}

/** pulling the plan from the laptop, pushing Fitbit days and ticks back */
object Sync {
    private val lock = Mutex()
    val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)

    suspend fun run(ctx: Context, health: Boolean = true): Boolean = lock.withLock {
        val st = Store.get(ctx)
        val p = st.pairing.value ?: return false
        var ok = true
        try {
            if (!st.helloSent) {
                if (Net.send(p, JSONObject().put("t", "hello").put("device", Build.MANUFACTURER.replaceFirstChar { it.uppercase() } + " " + Build.MODEL))) st.helloSent = true
            }
            val got = Net.pull(p, st.since)
            got.agenda?.let { st.saveAgenda(it, got.last ?: st.since) }
            got.status?.let { st.saveRemote(it) }
            got.last?.let { st.since = it }
            st.touchSynced(true)
        } catch (e: Exception) {
            ok = false
            st.touchSynced(false, e.message ?: "offline")
        }
        Alarms.reschedule(ctx)
        if (health) runCatching {
            val days = HealthRepo.read(ctx)
            if (days.isNotEmpty()) {
                st.saveHealth(days)
                val now = System.currentTimeMillis() / 1000
                // every 30 min is plenty for the laptop's Exercise tab
                if (now - st.healthSentAt > 1800 && Net.send(p, HealthDay.message(days))) st.healthSentAt = now
            }
        }
        ok
    }

    fun done(ctx: Context, id: String) {
        val st = Store.get(ctx)
        st.markDone(id)
        Alarms.reschedule(ctx)
        scope.launch {
            val p = st.pairing.value ?: return@launch
            if (!Net.send(p, JSONObject().put("t", "done").put("ref", id))) {
                // offline: WorkManager tries again when there's a network
                SyncWorker.retryDone(ctx, id)
            }
        }
    }

    fun now(ctx: Context) {
        scope.launch { run(ctx) }
    }

    // ------------------------------------------------------------------ the remote

    /** one sealed message from the laptop, from the live line */
    fun take(ctx: Context, id: String, j: JSONObject) {
        val st = Store.get(ctx)
        when (j.optString("t")) {
            "agenda" -> { st.saveAgenda(j, id); Alarms.reschedule(ctx) }
            "status" -> st.saveRemote(j)
        }
        st.since = id
        st.touchSynced(true)
    }

    private var live: kotlinx.coroutines.Job? = null

    /**
     * While the app is on screen: a live line to the laptop (its taps and timers arrive within a second) and a
     * ping every 90 s so the laptop says it's there. Stops when the app goes to the background.
     */
    fun startLive(ctx: Context) {
        if (live?.isActive == true) return
        val app = ctx.applicationContext
        live = scope.launch {
            launch {
                while (true) {
                    Store.get(app).pairing.value?.let { Net.send(it, zenko.core.Remote.cmd("ping")) }
                    kotlinx.coroutines.delay(90_000)
                }
            }
            var wait = 2_000L
            while (true) {
                val st = Store.get(app)
                val p = st.pairing.value
                if (p == null) { kotlinx.coroutines.delay(5_000); continue }
                val t0 = System.currentTimeMillis()
                runCatching { Net.stream(p, st.since) { id, j -> take(app, id, j) } }
                    .onFailure { if (it is kotlinx.coroutines.CancellationException) throw it }
                wait = if (System.currentTimeMillis() - t0 > 30_000) 2_000 else (wait * 2).coerceAtMost(60_000)
                kotlinx.coroutines.delay(wait)
            }
        }
    }

    fun stopLive() {
        live?.cancel()
        live = null
    }

    /**
     * A tap on the remote: the screen changes straight away ([predicted]), the command goes to the laptop, and the
     * laptop's own status confirms it (or, after 12 s of silence, the screen goes back and says so).
     */
    fun cmd(ctx: Context, cmd: JSONObject, predicted: zenko.core.Remote) {
        val st = Store.get(ctx)
        val p = st.pairing.value ?: return
        st.predict(predicted, cmd.optString("c"))
        val sent = System.currentTimeMillis() / 1000
        scope.launch {
            if (!Net.send(p, cmd)) {
                st.revert("Couldn't reach the internet. Nothing changed on the laptop.")
                return@launch
            }
            kotlinx.coroutines.delay(12_000)
            if (st.pending.value?.second == sent) st.revert("Your laptop didn't answer. Is Zenko open on it?")
        }
    }
}

class SyncWorker(ctx: Context, params: WorkerParameters) : CoroutineWorker(ctx, params) {
    override suspend fun doWork(): Result {
        inputData.getString("done")?.let { id ->
            val p = Store.get(applicationContext).pairing.value ?: return Result.success()
            return if (Net.send(p, JSONObject().put("t", "done").put("ref", id))) Result.success() else Result.retry()
        }
        Sync.run(applicationContext)
        return Result.success()
    }

    companion object {
        fun schedule(ctx: Context) {
            val req = PeriodicWorkRequestBuilder<SyncWorker>(15, TimeUnit.MINUTES)
                .setConstraints(Constraints.Builder().setRequiredNetworkType(NetworkType.CONNECTED).build()).build()
            WorkManager.getInstance(ctx).enqueueUniquePeriodicWork("zenko-sync", ExistingPeriodicWorkPolicy.KEEP, req)
        }

        fun retryDone(ctx: Context, id: String) {
            val req = OneTimeWorkRequestBuilder<SyncWorker>()
                .setInputData(androidx.work.workDataOf("done" to id))
                .setConstraints(Constraints.Builder().setRequiredNetworkType(NetworkType.CONNECTED).build()).build()
            WorkManager.getInstance(ctx).enqueueUniqueWork("zenko-done-$id", ExistingWorkPolicy.KEEP, req)
        }
    }
}

class BootReceiver : BroadcastReceiver() {
    override fun onReceive(ctx: Context, intent: Intent) {
        Alarms.reschedule(ctx)
        SyncWorker.schedule(ctx)
    }
}

/** exact alarms for every reminder, block and deadline in the next three days */
object Alarms {
    private const val MAX = 40

    fun reschedule(ctx: Context) {
        val st = Store.get(ctx)
        val am = ctx.getSystemService(AlarmManager::class.java) ?: return
        val now = System.currentTimeMillis() / 1000
        val rings = Rings.plan(st.agenda.value, now, ZoneId.systemDefault(), st.settings.value.h24).take(MAX)
        val prefs = ctx.getSharedPreferences("zenko_alarms", Context.MODE_PRIVATE)
        // cancel what was set before but isn't wanted any more
        val before = prefs.getStringSet("set", emptySet()) ?: emptySet()
        val keys = rings.map { it.key }.toSet()
        for (k in before - keys) am.cancel(pending(ctx, Ring(k, 0, "", "", "", ""), PendingIntent.FLAG_NO_CREATE) ?: continue)
        for (r in rings) {
            val pi = pending(ctx, r, 0) ?: continue
            val canExact = Build.VERSION.SDK_INT < 31 || am.canScheduleExactAlarms()
            if (canExact) am.setExactAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, r.at * 1000, pi)
            else am.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, r.at * 1000, pi)
        }
        prefs.edit().putStringSet("set", keys).apply()
    }

    private fun pending(ctx: Context, r: Ring, extra: Int): PendingIntent? {
        val i = Intent(ctx, RingReceiver::class.java).setAction("zenko.ring." + r.key)
            .putExtra("key", r.key).putExtra("title", r.title).putExtra("text", r.text).putExtra("item", r.itemId).putExtra("kind", r.kind)
            .putExtra("at", r.at)
        return PendingIntent.getBroadcast(ctx, r.key.hashCode(), i, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT or extra)
    }
}

/** a reminder's moment: a heads-up notification (with Done), and the bedside clock shows her banner */
class RingReceiver : BroadcastReceiver() {
    override fun onReceive(ctx: Context, intent: Intent) {
        val item = intent.getStringExtra("item") ?: return
        val st = Store.get(ctx)
        if (st.agenda.value.items.any { it.id == item && it.done }) return
        val title = intent.getStringExtra("title") ?: "Zenko"
        val text = intent.getStringExtra("text") ?: ""
        Notify.ring(ctx, intent.getStringExtra("key") ?: item, title, text, item)
        Notify.events.tryEmit(title to text)
    }
}

class DoneReceiver : BroadcastReceiver() {
    override fun onReceive(ctx: Context, intent: Intent) {
        val id = intent.getStringExtra("item") ?: return
        val pending = goAsync()
        Sync.done(ctx, id)
        NotificationManagerCompat.from(ctx).cancel(intent.getIntExtra("nid", 0))
        pending.finish()
    }
}

object Notify {
    const val RINGS = "rings"
    /** rings while the bedside clock is open, so it can show its own banner */
    val events = MutableSharedFlow<Pair<String, String>>(extraBufferCapacity = 4)

    fun channels(ctx: Context) {
        val nm = ctx.getSystemService(NotificationManager::class.java)
        val ch = NotificationChannel(RINGS, "Reminders and blocks", NotificationManager.IMPORTANCE_HIGH).apply {
            description = "Emas, study blocks and deadlines from Zenko on your laptop"
            enableVibration(true)
            vibrationPattern = longArrayOf(0, 120, 90, 120)
            setSound(android.provider.Settings.System.DEFAULT_NOTIFICATION_URI,
                AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_NOTIFICATION).build())
        }
        nm.createNotificationChannel(ch)
    }

    @android.annotation.SuppressLint("MissingPermission")
    fun ring(ctx: Context, key: String, title: String, text: String, item: String) {
        val nid = key.hashCode()
        val open = PendingIntent.getActivity(ctx, nid, Intent(ctx, zenko.phone.ui.MainActivity::class.java)
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_SINGLE_TOP), PendingIntent.FLAG_IMMUTABLE)
        val done = PendingIntent.getBroadcast(ctx, nid, Intent(ctx, DoneReceiver::class.java).setAction("zenko.done.$key")
            .putExtra("item", item).putExtra("nid", nid), PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
        val n = NotificationCompat.Builder(ctx, RINGS)
            .setSmallIcon(R.drawable.ic_notify)
            .setColor(0xFFD4B16A.toInt())
            .setContentTitle(title)
            .setContentText(text)
            .setCategory(NotificationCompat.CATEGORY_REMINDER)
            .setPriority(NotificationCompat.PRIORITY_HIGH)
            .setContentIntent(open)
            .setAutoCancel(true)
            .addAction(0, "Done ✓", done)
            .build()
        runCatching { NotificationManagerCompat.from(ctx).notify(nid, n) }
    }
}
