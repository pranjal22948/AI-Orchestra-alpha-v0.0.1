package dev.aiorchestra.mobile.ui

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import dev.aiorchestra.mobile.data.JarvisVoiceState
import kotlin.math.cos
import kotlin.math.sin

/**
 * V17.4 Cinematic JARVIS Visual Personalities & Adaptive Quality (Android Compose).
 */
enum class JarvisVisualPreset(
    val primaryHex: Long,
    val secondaryHex: Long,
    val ringCount: Int
) {
    CINEMATIC_JARVIS(0xFF38BDF8, 0xFFFBBF24, 3),
    HOLOGRAPHIC_CORE(0xFF22D3EE, 0xFF818CF8, 3),
    LIQUID_INTELLIGENCE(0xFFC084FC, 0xFFF472B6, 2),
    NEURAL_SPHERE(0xFF34D399, 0xFF06B6D4, 2),
    AURORA_ORB(0xFF2DD4BF, 0xFF60A5FA, 3),
    QUANTUM_RINGS(0xFF818CF8, 0xFF38BDF8, 4),
    MINIMAL_VOICE(0xFFE2E8F0, 0xFF94A3B8, 2),
    MIDNIGHT_AMOLED(0xFFC084FC, 0xFF4ADE80, 2),
    COSMIC_INTELLIGENCE(0xFFF43F5E, 0xFF6366F1, 3),
    ORCHESTRA_OMEGA(0xFFA78BFA, 0xFF06B6D4, 3)
}

enum class AndroidGraphicsQuality {
    ECO,
    BALANCED,
    ULTRA
}

/**
 * State-, touch-, and real-amplitude-driven JARVIS intelligence orb (V17.5).
 * Supports 10 visual personalities, touch deformation springs, adaptive graphics quality,
 * high-refresh-rate phase scaling, and strict reduced-motion / battery respect.
 */
@Composable
fun JarvisOrb(
    state: JarvisVoiceState,
    rmsLevel: Float,
    reducedMotion: Boolean,
    size: Dp = 184.dp,
    preset: JarvisVisualPreset = JarvisVisualPreset.CINEMATIC_JARVIS,
    quality: AndroidGraphicsQuality = AndroidGraphicsQuality.BALANCED,
    targetRefreshHz: Int = 60,
    onTap: (() -> Unit)? = null,
    modifier: Modifier = Modifier
) {
    var pressTarget by remember { mutableFloatStateOf(0f) }
    val pressSpring by animateFloatAsState(
        targetValue = if (reducedMotion || quality == AndroidGraphicsQuality.ECO) 0f else pressTarget,
        animationSpec = spring(
            dampingRatio = Spring.DampingRatioMediumBouncy,
            stiffness = Spring.StiffnessMedium
        ),
        label = "orb_press_spring"
    )

    val primary = Color(preset.primaryHex)
    val secondary = Color(preset.secondaryHex)
    val targetAccent = when (state) {
        JarvisVoiceState.LISTENING -> Color(0xFF34D399)
        JarvisVoiceState.TRANSCRIBING -> Color(0xFF38BDF8)
        JarvisVoiceState.PROCESSING -> Color(0xFFA78BFA)
        JarvisVoiceState.SPEAKING -> Color(0xFF60A5FA)
        JarvisVoiceState.ERROR, JarvisVoiceState.UNAVAILABLE -> Color(0xFFF87171)
        else -> primary
    }
    val accent by animateColorAsState(
        targetValue = targetAccent,
        animationSpec = spring(stiffness = Spring.StiffnessMediumLow),
        label = "orb_accent_spring"
    )
    val smoothSecondary by animateColorAsState(
        targetValue = secondary,
        animationSpec = spring(stiffness = Spring.StiffnessMediumLow),
        label = "orb_secondary_spring"
    )
    val smoothAmp by animateFloatAsState(
        targetValue = if (reducedMotion) 0f else rmsLevel.coerceIn(0f, 1f),
        animationSpec = spring(
            dampingRatio = Spring.DampingRatioMediumBouncy,
            stiffness = Spring.StiffnessMediumLow
        ),
        label = "orb_rms_spring"
    )

    val transition = rememberInfiniteTransition(label = "jarvis_orb")
    val phase by transition.animateFloat(
        initialValue = 0f,
        targetValue = 360f,
        animationSpec = infiniteRepeatable(
            animation = tween(
                durationMillis = when (state) {
                    JarvisVoiceState.PROCESSING -> 1800
                    JarvisVoiceState.SPEAKING -> 2400
                    JarvisVoiceState.LISTENING -> 2800
                    else -> 6000
                },
                easing = LinearEasing
            ),
            repeatMode = RepeatMode.Restart
        ),
        label = "orb_phase"
    )
    val effectivePhase = if (reducedMotion || quality == AndroidGraphicsQuality.ECO) 0f else phase
    val amp = smoothAmp

    val interactiveModifier = modifier
        .size(size)
        .pointerInput(onTap) {
            detectTapGestures(
                onPress = {
                    pressTarget = 1f
                    tryAwaitRelease()
                    pressTarget = 0f
                },
                onTap = { onTap?.invoke() }
            )
        }

    Canvas(modifier = interactiveModifier) {
        val c = Offset(this.size.width / 2f, this.size.height / 2f)
        val baseR = this.size.minDimension * 0.29f
        val pulseR = baseR * (1f + amp * 0.26f - pressSpring * 0.10f + if (state == JarvisVoiceState.SPEAKING) 0.06f * sin(Math.toRadians(effectivePhase.toDouble())).toFloat() else 0f)

        // Outer ambient halo
        drawCircle(
            brush = Brush.radialGradient(
                colors = listOf(accent.copy(alpha = 0.30f + amp * 0.24f), smoothSecondary.copy(alpha = 0.12f), Color.Transparent),
                center = c,
                radius = this.size.minDimension * 0.50f
            ),
            center = c,
            radius = this.size.minDimension * 0.50f
        )

        // Multi-ring orbitals scaled by adaptive quality
        val rings = when (quality) {
            AndroidGraphicsQuality.ECO -> 1
            AndroidGraphicsQuality.BALANCED -> preset.ringCount.coerceAtMost(3)
            AndroidGraphicsQuality.ULTRA -> preset.ringCount
        }
        for (r in 0 until rings) {
            val ringR = baseR * (1.22f + r * 0.15f + amp * 0.12f + pressSpring * 0.06f)
            val ringColor = if (r % 2 == 0) accent else smoothSecondary
            drawCircle(
                color = ringColor.copy(alpha = 0.40f - r * 0.06f),
                center = c,
                radius = ringR,
                style = Stroke(width = (2.2f - r * 0.35f).coerceAtLeast(1f).dp.toPx())
            )
            val dir = if (r % 2 == 0) 1.0 else -0.85
            val rad = Math.toRadians(effectivePhase * dir + r * 90.0)
            drawCircle(
                color = Color.White.copy(alpha = 0.88f),
                radius = (3.5f - r * 0.4f).coerceAtLeast(2f).dp.toPx(),
                center = Offset(c.x + (ringR * cos(rad)).toFloat(), c.y + (ringR * sin(rad)).toFloat())
            )
        }

        // Core sphere (Midnight AMOLED renders eclipse corona; others render liquid-glass core)
        if (preset == JarvisVisualPreset.MIDNIGHT_AMOLED) {
            drawCircle(
                color = accent.copy(alpha = 0.95f),
                center = c,
                radius = pulseR,
                style = Stroke(width = 3.5.dp.toPx())
            )
            drawCircle(
                color = Color(0xFF05070B),
                center = c,
                radius = pulseR * 0.92f
            )
        } else {
            drawCircle(
                brush = Brush.radialGradient(
                    colors = listOf(Color.White.copy(alpha = 0.78f), accent.copy(alpha = 0.92f), smoothSecondary.copy(alpha = 0.28f)),
                    center = Offset(c.x - pulseR * 0.22f, c.y - pulseR * 0.24f),
                    radius = pulseR * 1.2f
                ),
                center = c,
                radius = pulseR
            )
        }
    }
}
