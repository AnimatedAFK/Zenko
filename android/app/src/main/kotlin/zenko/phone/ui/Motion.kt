package zenko.phone.ui

import android.view.HapticFeedbackConstants
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.composed
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalView
import kotlinx.coroutines.delay

/**
 * The website's motion (website/css/zenko.css): one decelerating curve for everything that arrives, short
 * durations, springs only where a finger touches. Every animation here only changes how things are drawn
 * (graphicsLayer), never the layout, so it runs at the display's frame rate without recomposing the screen.
 */
object Ease {
    /** --e-out: cubic-bezier(.16,1,.3,1) */
    val out = CubicBezierEasing(.16f, 1f, .3f, 1f)
    /** --e-io: cubic-bezier(.65,0,.35,1) */
    val io = CubicBezierEasing(.65f, 0f, .35f, 1f)
    const val D1 = 160
    const val D2 = 280
    const val D3 = 480
    const val D4 = 800
}

/** a tap target that sinks a little under the finger and springs back, with a light haptic tick */
fun Modifier.press(enabled: Boolean = true, haptic: Boolean = true, onClick: () -> Unit): Modifier = composed {
    val src = remember { MutableInteractionSource() }
    val down by src.collectIsPressedAsState()
    val k by animateFloatAsState(if (down) .955f else 1f, spring(dampingRatio = .55f, stiffness = Spring.StiffnessMediumLow), label = "press")
    val view = LocalView.current
    this
        .graphicsLayer { scaleX = k; scaleY = k }
        .clickable(src, indication = null, enabled = enabled) {
            if (haptic) view.performHapticFeedback(HapticFeedbackConstants.CLOCK_TICK)
            onClick()
        }
}

/** arriving on screen: a short rise and fade (the website's hallIn / itemIn), staggered by [index] */
fun Modifier.reveal(index: Int = 0, dy: Float = 18f, dx: Float = 0f): Modifier = composed {
    val still = LocalStill.current
    val a = remember { Animatable(if (still) 1f else 0f) }
    LaunchedEffect(Unit) {
        if (!still) {
            delay(40L * index.coerceAtMost(8))
            a.animateTo(1f, tween(Ease.D3, easing = Ease.out))
        }
    }
    graphicsLayer {
        val v = a.value
        alpha = v
        translationY = (1 - v) * dy * density
        translationX = (1 - v) * dx * density
    }
}
