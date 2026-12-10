package zenko.phone

import android.service.dreams.DreamService
import androidx.compose.ui.platform.ComposeView
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleOwner
import androidx.lifecycle.LifecycleRegistry
import androidx.lifecycle.setViewTreeLifecycleOwner
import androidx.savedstate.SavedStateRegistry
import androidx.savedstate.SavedStateRegistryController
import androidx.savedstate.SavedStateRegistryOwner
import androidx.savedstate.setViewTreeSavedStateRegistryOwner
import zenko.phone.ui.Bedside

/**
 * The same bedside clock as Android's screen saver, so it appears by itself whenever the phone charges
 * (Settings > Display > Screen saver > Zenko bedside, start "While charging").
 */
class BedsideDream : DreamService(), LifecycleOwner, SavedStateRegistryOwner {
    private val reg = LifecycleRegistry(this)
    private val saved = SavedStateRegistryController.create(this)
    override val lifecycle: Lifecycle get() = reg
    override val savedStateRegistry: SavedStateRegistry get() = saved.savedStateRegistry

    override fun onCreate() {
        super.onCreate()
        saved.performRestore(null)
        reg.currentState = Lifecycle.State.CREATED
    }

    override fun onAttachedToWindow() {
        super.onAttachedToWindow()
        isInteractive = false
        isFullscreen = true
        isScreenBright = true
        val v = ComposeView(this).apply {
            setViewTreeLifecycleOwner(this@BedsideDream)
            setViewTreeSavedStateRegistryOwner(this@BedsideDream)
            setContent { Bedside(onNight = { night -> isScreenBright = !night }) }
        }
        setContentView(v)
    }

    override fun onDreamingStarted() {
        super.onDreamingStarted()
        reg.currentState = Lifecycle.State.RESUMED
    }

    override fun onDreamingStopped() {
        reg.currentState = Lifecycle.State.CREATED
        super.onDreamingStopped()
    }

    override fun onDetachedFromWindow() {
        reg.currentState = Lifecycle.State.DESTROYED
        super.onDetachedFromWindow()
    }
}
