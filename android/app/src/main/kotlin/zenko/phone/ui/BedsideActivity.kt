package zenko.phone.ui

import android.os.Bundle
import android.view.WindowManager
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat

/** the bedside clock as its own full-screen window: shows over the lock screen and keeps the screen on */
class BedsideActivity : ComponentActivity() {
    companion object {
        @Volatile var closedAt = 0L
    }

    override fun onPause() {
        // set before the window underneath starts again, so it doesn't bounce you straight back here
        closedAt = System.currentTimeMillis()
        super.onPause()
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        if (android.os.Build.VERSION.SDK_INT >= 27) setShowWhenLocked(true)
        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        WindowCompat.setDecorFitsSystemWindows(window, false)
        WindowInsetsControllerCompat(window, window.decorView).apply {
            hide(WindowInsetsCompat.Type.systemBars())
            systemBarsBehavior = WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
        }
        setContent {
            Bedside(
                onNight = { night ->
                    // night: as dim as the screen goes; day: follow the phone's own brightness
                    window.attributes = window.attributes.apply {
                        screenBrightness = if (night) 0.01f else WindowManager.LayoutParams.BRIGHTNESS_OVERRIDE_NONE
                    }
                },
                onExit = { finish() },
            )
        }
    }
}
