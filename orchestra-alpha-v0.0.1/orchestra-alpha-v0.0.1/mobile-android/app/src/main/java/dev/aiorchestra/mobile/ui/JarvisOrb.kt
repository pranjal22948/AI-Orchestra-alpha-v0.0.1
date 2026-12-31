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
import androidx.compose.foundation.layout.size
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import dev.aiorchestra.mobile.data.JarvisVoiceState
import kotlin.math.cos
import kotlin.math.sin

/**
 * V17.3 Cinematic JARVIS Visual Personalities (Android Compose).
 */
enum class JarvisVisualPreset(val primaryHex: Long, val secondaryHex: Long) {
    CINEMATIC_JARVIS(0xFF38BDF8, 0xFFFBBF24),
    HOLOGRAPHIC_CORE(0xFF22D3EE, 0xFF818CF8),
    LIQUID_INTELLIGENCE(0xFFC084FC, 0xFFF472B6),
    NEURAL_SPHERE(0xFF34D399, 0xFF06B6D4),
    AURORA_ORB(0xFF2DD4BF, 0xFF60A5FA),
    QUANTUM_RINGS(0xFF818CF8, 0xFF38BDF8),
    MINIMAL_VOICE(0xFFE2E8F0, 0xFF94A3B8),
    MIDNIGHT_AMOLED(0xFFC084FC, 0xFF4ADE80),
    COSMIC_INTELLIGENCE(0xFFF43F5E, 0xFF6366F1),
    ORCHESTRA_OMEGA(0xFFA78BFA, 0xFF06B6D4)
}

/**
 * State- & real-amplitude-driven JARVIS intelligence orb (Project JARVIS Infinity Wave 4 / V17.3).
 * Reacts directly to actual microphone RMS amplitude when listening; respects reducedMotion.
 */
@Composable
fun JarvisOrb(
    state: JarvisVoiceState,
    rmsLevel: Float,
    reducedMotion: Boolean,
    size: Dp = 184.dp,
    preset: JarvisVisualPreset = JarvisVisualPreset.CINEMATIC_JARVIS,
    modifier: Modifier = Modifier
) {
    val primary = Color(preset.primaryHex)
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
    val effectivePhase = if (reducedMotion) 0f else phase
    val amp = smoothAmp

    Canvas(modifier = modifier.size(size)) {
        val c = Offset(this.size.width / 2f, this.size.height / 2f)
        val baseR = this.size.minDimension * 0.30f
        val pulseR = baseR * (1f + amp * 0.28f + if (state == JarvisVoiceState.SPEAKING) 0.06f * sin(Math.toRadians(effectivePhase.toDouble())).toFloat() else 0f)

        // Outer ambient halo
        drawCircle(
            brush = Brush.radialGradient(
                colors = listOf(accent.copy(alpha = 0.28f + amp * 0.22f), Color.Transparent),
                center = c,
                radius = this.size.minDimension * 0.50f
            ),
            center = c,
            radius = this.size.minDimension * 0.50f
        )

        // Orbital ring 1
        val ringR = baseR * (1.28f + amp * 0.14f)
        drawCircle(
            color = accent.copy(alpha = 0.35f),
            center = c,
            radius = ringR,
            style = Stroke(width = 2.dp.toPx())
        )

        // Orbiting nodes representing active local intelligence state
        val rad1 = Math.toRadians(effectivePhase.toDouble())
        val rad2 = Math.toRadians((effectivePhase + 180f).toDouble())
        drawCircle(
            color = accent.copy(alpha = 0.85f),
            radius = 4.dp.toPx(),
            center = Offset(c.x + (ringR * cos(rad1)).toFloat(), c.y + (ringR * sin(rad1)).toFloat())
        )
        drawCircle(
            color = accent.copy(alpha = 0.55f),
            radius = 3.dp.toPx(),
            center = Offset(c.x + (ringR * cos(rad2)).toFloat(), c.y + (ringR * sin(rad2)).toFloat())
        )

        // Core sphere
        drawCircle(
            brush = Brush.radialGradient(
                colors = listOf(Color.White.copy(alpha = 0.72f), accent.copy(alpha = 0.90f), accent.copy(alpha = 0.22f)),
                center = Offset(c.x - pulseR * 0.22f, c.y - pulseR * 0.24f),
                radius = pulseR * 1.2f
            ),
            center = c,
            radius = pulseR
        )
    }
}
