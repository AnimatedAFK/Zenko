package zenko.phone.ui

import android.Manifest
import android.annotation.SuppressLint
import android.app.AlertDialog
import android.content.Intent
import android.content.pm.PackageManager
import android.graphics.Color
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.provider.Settings as AndroidSettings
import android.view.ViewGroup
import android.webkit.RenderProcessGoneDetail
import android.webkit.ValueCallback
import android.webkit.WebChromeClient
import android.webkit.WebResourceRequest
import android.webkit.WebView
import android.webkit.WebViewClient
import android.widget.FrameLayout
import androidx.activity.ComponentActivity
import androidx.activity.OnBackPressedCallback
import androidx.activity.SystemBarStyle
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.core.content.ContextCompat
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import androidx.health.connect.client.PermissionController
import androidx.lifecycle.lifecycleScope
import androidx.webkit.WebViewAssetLoader
import com.google.mlkit.vision.barcode.common.Barcode
import com.google.mlkit.vision.codescanner.GmsBarcodeScannerOptions
import com.google.mlkit.vision.codescanner.GmsBarcodeScanning
import kotlinx.coroutines.launch
import org.json.JSONObject
import zenko.phone.Bridge
import zenko.phone.BuildConfig
import zenko.phone.HealthRepo
import zenko.phone.Store
import zenko.phone.Sync

/**
 * The app is the website: the files of website/ are packed into the APK and shown full screen, so everything the
 * sanctuary has is here, looks the same and works offline. What only a phone can do (alarms, the bedside clock,
 * Health Connect, the code scanner) is offered to the page as window.ZenkoApp, see [Bridge].
 */
class MainActivity : ComponentActivity() {
    companion object {
        const val HOME = "https://${WebViewAssetLoader.DEFAULT_DOMAIN}/index.html"
    }

    private var web: WebView? = null
    private lateinit var bridge: Bridge
    private var stoppedAt = 0L
    private var filePick: ValueCallback<Array<Uri>>? = null
    private var saving = ""
    /** system bar heights in CSS pixels */
    var bars = 0 to 0
        private set

    private val pickFile = registerForActivityResult(ActivityResultContracts.GetContent()) { u ->
        filePick?.onReceiveValue(if (u == null) emptyArray() else arrayOf(u))
        filePick = null
    }
    private val saveFile = registerForActivityResult(ActivityResultContracts.CreateDocument("application/json")) { u ->
        val text = saving
        saving = ""
        if (u != null) {
            val ok = runCatching { contentResolver.openOutputStream(u, "wt")!!.use { it.write(text.toByteArray()) } }.isSuccess
            tell("toast", if (ok) "Saved" else "That file couldn't be written")
        }
    }
    private val askNotify = registerForActivityResult(ActivityResultContracts.RequestPermission()) { bridge.refresh() }
    private val askHealth = registerForActivityResult(PermissionController.createRequestPermissionResultContract()) {
        bridge.refresh()
        Sync.now(this)
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge(SystemBarStyle.dark(Color.TRANSPARENT), SystemBarStyle.dark(Color.TRANSPARENT))
        bridge = Bridge(this)
        val box = FrameLayout(this).apply { setBackgroundColor(getColor(zenko.phone.R.color.ink)) }
        val w = runCatching { makeWeb() }.getOrNull()
        setContentView(box)
        if (w == null) {
            // some phones let you switch the system's web component off
            AlertDialog.Builder(this).setTitle("Zenko needs Android System WebView")
                .setMessage("It comes with every phone but is switched off or missing on this one. Turn it on or update it in the Play Store, then open Zenko again.")
                .setPositiveButton("Close") { _, _ -> finish() }.setCancelable(false).show()
            return
        }
        web = w
        box.addView(w, FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT))
        // the page draws under the bars and keeps its text clear of them; the keyboard and side cut-outs shrink it
        ViewCompat.setOnApplyWindowInsetsListener(box) { v, all ->
            val b = all.getInsets(WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout())
            val ime = all.getInsets(WindowInsetsCompat.Type.ime()).bottom
            v.setPadding(b.left, 0, b.right, ime)
            val d = resources.displayMetrics.density
            bars = (b.top / d).toInt() to (if (ime > 0) 0 else (b.bottom / d).toInt())
            tell("insets", "${bars.first},${bars.second}")
            WindowInsetsCompat.CONSUMED
        }
        onBackPressedDispatcher.addCallback(this, object : OnBackPressedCallback(true) {
            override fun handleOnBackPressed() {
                val v = web ?: return finish()
                v.evaluateJavascript("!!(window.ZenkoPhone&&ZenkoPhone.back())") { if (it != "true") moveTaskToBack(true) }
            }
        })
        w.loadUrl(HOME)
        whyHealth(intent)
    }

    @SuppressLint("SetJavaScriptEnabled")
    private fun makeWeb(): WebView {
        val assets = WebViewAssetLoader.AssetsPathHandler(this)
        val loader = WebViewAssetLoader.Builder().addPathHandler("/") { path -> assets.handle("web/$path") }.build()
        WebView.setWebContentsDebuggingEnabled(BuildConfig.DEBUG)
        return WebView(this).apply {
            setBackgroundColor(getColor(zenko.phone.R.color.ink))
            overScrollMode = WebView.OVER_SCROLL_NEVER
            isVerticalScrollBarEnabled = false
            settings.apply {
                javaScriptEnabled = true
                domStorageEnabled = true
                allowFileAccess = false
                allowContentAccess = false
                textZoom = (100 * resources.configuration.fontScale).toInt().coerceIn(90, 130)
            }
            webViewClient = object : WebViewClient() {
                override fun shouldInterceptRequest(v: WebView, r: WebResourceRequest) = loader.shouldInterceptRequest(r.url)

                // only Zenko's own page ever runs in here (it holds the bridge); everything else opens in the browser
                override fun shouldOverrideUrlLoading(v: WebView, r: WebResourceRequest): Boolean {
                    if (r.url.host == WebViewAssetLoader.DEFAULT_DOMAIN) return false
                    if (r.isForMainFrame) openUrl(r.url.toString())
                    return true
                }

                // Android may stop the page's process when memory is short: start it again instead of closing
                override fun onRenderProcessGone(v: WebView, d: RenderProcessGoneDetail): Boolean {
                    web = null
                    (v.parent as? ViewGroup)?.removeView(v)
                    v.destroy()
                    recreate()
                    return true
                }
            }
            webChromeClient = object : WebChromeClient() {
                override fun onShowFileChooser(v: WebView, cb: ValueCallback<Array<Uri>>, p: FileChooserParams): Boolean {
                    filePick?.onReceiveValue(null)
                    filePick = cb
                    return runCatching { pickFile.launch("*/*") }.isSuccess.also { if (!it) filePick = null }
                }
            }
            addJavascriptInterface(bridge, "ZenkoApp")
        }
    }

    /** a word to the page: ZenkoPhone.on(what, text) */
    fun tell(what: String, data: String) = runOnUiThread {
        web?.evaluateJavascript("window.ZenkoPhone&&ZenkoPhone.on(${JSONObject.quote(what)},${JSONObject.quote(data)})", null)
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        whyHealth(intent)
    }

    override fun onStart() {
        super.onStart()
        web?.onResume()
        bridge.refresh()
        tell("resume", "")
        Sync.now(this)
        // Settings can make a charging phone open straight on the bedside clock (not when you've just left it)
        val bm = getSystemService(android.os.BatteryManager::class.java)
        val quiet = System.currentTimeMillis() - maxOf(stoppedAt, BedsideActivity.closedAt) < 60_000
        if (!quiet && Store.get(this).settings.value.autoBedside && bm?.isCharging == true) openBedside()
    }

    override fun onStop() {
        super.onStop()
        web?.onPause()
        stoppedAt = System.currentTimeMillis()
    }

    override fun onDestroy() {
        web?.let { (it.parent as? ViewGroup)?.removeView(it); it.destroy() }
        web = null
        super.onDestroy()
    }

    // ------------------------------------------------------------------ what the bridge asks for

    fun haptic() = runOnUiThread { web?.performHapticFeedback(android.view.HapticFeedbackConstants.VIRTUAL_KEY) }

    fun openBedside() = runOnUiThread { startActivity(Intent(this, BedsideActivity::class.java)) }

    fun openUrl(url: String) = runOnUiThread {
        val u = Uri.parse(url)
        if (u.scheme == "https" || u.scheme == "http" || u.scheme == "mailto") {
            runCatching { startActivity(Intent(Intent.ACTION_VIEW, u)) }.onFailure { tell("toast", "No app on this phone can open that") }
        }
    }

    fun save(name: String, text: String) = runOnUiThread {
        saving = text
        runCatching { saveFile.launch(name) }.onFailure { tell("toast", "This phone has no file picker") }
    }

    fun scan() = runOnUiThread {
        val opts = GmsBarcodeScannerOptions.Builder().setBarcodeFormats(Barcode.FORMAT_QR_CODE).build()
        GmsBarcodeScanning.getClient(this, opts).startScan()
            .addOnSuccessListener { tell("scan", it.rawValue ?: "") }
            .addOnFailureListener { tell("toast", "The scanner couldn't start. Paste the code instead.") }
    }

    /** notifications: Android's own question the first time, its settings page once it has been answered with no */
    fun askNotify(byHand: Boolean) = runOnUiThread {
        val need = Build.VERSION.SDK_INT >= 33 &&
            ContextCompat.checkSelfPermission(this, Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED
        val asked = Store.get(this).askedNotify
        if (need && (!asked || shouldShowRequestPermissionRationale(Manifest.permission.POST_NOTIFICATIONS))) {
            if (!asked || byHand) askNotify.launch(Manifest.permission.POST_NOTIFICATIONS)
            Store.get(this).askedNotify = true
        } else if (byHand && !androidx.core.app.NotificationManagerCompat.from(this).areNotificationsEnabled()) {
            runCatching {
                startActivity(Intent(AndroidSettings.ACTION_APP_NOTIFICATION_SETTINGS).putExtra(AndroidSettings.EXTRA_APP_PACKAGE, packageName))
            }
        }
    }

    fun askHealth() {
        lifecycleScope.launch {
            if (HealthRepo.available(this@MainActivity)) {
                runCatching { askHealth.launch(HealthRepo.wanted(this@MainActivity)) }
                    .onFailure { tell("toast", "Health Connect couldn't open") }
            } else openUrl("https://play.google.com/store/apps/details?id=com.google.android.apps.healthdata")
        }
    }

    /** Health Connect's "why does this app want my data?" */
    private fun whyHealth(i: Intent?) {
        val a = i?.action ?: return
        if (a != "androidx.health.ACTION_SHOW_PERMISSIONS_RATIONALE" && a != "android.intent.action.VIEW_PERMISSION_USAGE") return
        AlertDialog.Builder(this).setTitle("Your health data")
            .setMessage("Zenko reads steps, sleep, heart rate, calories, distance and workouts to show them in the Mountain and at the bedside. " +
                "They stay on this phone. If you link your laptop, they are also sent there, locked with a key only your two devices have. Zenko never writes or shares them.")
            .setPositiveButton("OK", null).show()
    }
}
