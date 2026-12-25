package dev.aiorchestra.mobile.ui

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.VolumeOff
import androidx.compose.material.icons.automirrored.outlined.VolumeUp
import androidx.compose.material.icons.outlined.Delete
import androidx.compose.material.icons.outlined.Mic
import androidx.compose.material.icons.outlined.Stop
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.aiorchestra.mobile.data.JarvisSettings
import dev.aiorchestra.mobile.data.JarvisVoiceState
import dev.aiorchestra.mobile.data.MemoryRecord
import dev.aiorchestra.mobile.data.OperatingPrivacyMode
import dev.aiorchestra.mobile.data.PersonalityPreset

/**
 * Calm, voice-first JARVIS Infinity home surface (Wave 4).
 * Real RMS-driven orb, offline-preferred push-to-talk, instant interruption,
 * Strict Offline privacy mode, personality presets, and local SQLite FTS5 memory.
 */
@Composable
fun JarvisVoiceScreen(
    voiceState: JarvisVoiceState,
    rmsLevel: Float,
    partialTranscript: String,
    lastReply: String,
    ttsReady: Boolean,
    settings: JarvisSettings,
    memoryCount: Int,
    recentMemories: List<MemoryRecord>,
    onStartListening: () -> Unit,
    onStopAll: () -> Unit,
    onQuickTool: (String) -> Unit,
    onAddMemory: (String) -> Unit,
    onSearchMemory: (String) -> Unit,
    onDeleteMemory: (Long) -> Unit,
    onExportMemory: () -> Unit,
    onUpdateSettings: (JarvisSettings) -> Unit
) {
    var newMemoryText by remember { mutableStateOf("") }
    var memoryQuery by remember { mutableStateOf("") }
    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
        horizontalAlignment = Alignment.CenterHorizontally
    ) {
        item {
            Column(
                modifier = Modifier.fillMaxWidth(),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                    Surface(
                        color = if (settings.privacyMode == OperatingPrivacyMode.STRICT_OFFLINE)
                            Color(0xFF34D399).copy(alpha = 0.16f) else MaterialTheme.colorScheme.primaryContainer,
                        shape = RoundedCornerShape(999.dp)
                    ) {
                        Text(
                            settings.privacyMode.label,
                            modifier = Modifier.padding(horizontal = 10.dp, vertical = 4.dp),
                            fontSize = 11.sp,
                            fontFamily = FontFamily.Monospace,
                            color = if (settings.privacyMode == OperatingPrivacyMode.STRICT_OFFLINE)
                                Color(0xFF34D399) else MaterialTheme.colorScheme.primary
                        )
                    }
                    Surface(
                        color = MaterialTheme.colorScheme.surfaceVariant,
                        shape = RoundedCornerShape(999.dp)
                    ) {
                        Text(
                            "TTS ${if (ttsReady) "ready" else "init…"} · Mem $memoryCount",
                            modifier = Modifier.padding(horizontal = 10.dp, vertical = 4.dp),
                            fontSize = 11.sp,
                            fontFamily = FontFamily.Monospace,
                            color = MaterialTheme.colorScheme.onSurfaceVariant
                        )
                    }
                }

                JarvisOrb(
                    state = voiceState,
                    rmsLevel = rmsLevel,
                    reducedMotion = settings.reducedMotion,
                    size = 168.dp
                )

                Text(
                    voiceState.label,
                    fontSize = 14.sp,
                    fontWeight = FontWeight.SemiBold,
                    color = MaterialTheme.colorScheme.onSurface
                )

                // Real RMS amplitude bar (no fake decorative waveform)
                Box(
                    modifier = Modifier
                        .width(180.dp)
                        .height(5.dp)
                        .clip(RoundedCornerShape(999.dp))
                        .background(MaterialTheme.colorScheme.surfaceVariant)
                ) {
                    Box(
                        modifier = Modifier
                            .fillMaxWidth(rmsLevel.coerceIn(0f, 1f))
                            .fillMaxHeight()
                            .clip(RoundedCornerShape(999.dp))
                            .background(Color(0xFF34D399))
                    )
                }

                if (partialTranscript.isNotBlank()) {
                    Text(
                        "“$partialTranscript”",
                        fontSize = 13.sp,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                }

                Row(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
                    Button(
                        onClick = {
                            if (voiceState == JarvisVoiceState.LISTENING || voiceState == JarvisVoiceState.SPEAKING) onStopAll()
                            else onStartListening()
                        },
                        shape = RoundedCornerShape(14.dp)
                    ) {
                        Icon(
                            if (voiceState == JarvisVoiceState.LISTENING || voiceState == JarvisVoiceState.SPEAKING)
                                Icons.Outlined.Stop else Icons.Outlined.Mic,
                            contentDescription = null,
                            modifier = Modifier.size(18.dp)
                        )
                        Spacer(Modifier.width(6.dp))
                        Text(
                            when (voiceState) {
                                JarvisVoiceState.LISTENING -> "Stop"
                                JarvisVoiceState.SPEAKING -> "Interrupt"
                                else -> "Tap to Talk"
                            }
                        )
                    }
                    OutlinedIconButton(
                        onClick = { onUpdateSettings(settings.copy(autoSpeakReplies = !settings.autoSpeakReplies)) }
                    ) {
                        Icon(
                            if (settings.autoSpeakReplies) Icons.AutoMirrored.Outlined.VolumeUp else Icons.AutoMirrored.Outlined.VolumeOff,
                            contentDescription = "Auto Speak"
                        )
                    }
                }
            }
        }

        if (lastReply.isNotBlank()) {
            item {
                Card(
                    modifier = Modifier.fillMaxWidth(),
                    colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
                    border = BorderStroke(1.dp, MaterialTheme.colorScheme.primary.copy(alpha = 0.45f)),
                    shape = RoundedCornerShape(16.dp)
                ) {
                    Column(Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                        Text("${settings.assistantName} (${settings.preset.label})", fontSize = 11.5.sp, fontFamily = FontFamily.Monospace, color = MaterialTheme.colorScheme.primary)
                        Text(lastReply, fontSize = 13.5.sp)
                    }
                }
            }
        }

        item {
            Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                Text("Quick Local Tools (Zero Cloud)", fontWeight = FontWeight.SemiBold, fontSize = 13.5.sp)
                LazyRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    items(
                        listOf(
                            "What time is it?",
                            "Battery status",
                            "RAM status",
                            "Storage status",
                            "Thermal status",
                            "Compute 42 * 13"
                        )
                    ) { q ->
                        AssistChip(onClick = { onQuickTool(q) }, label = { Text(q, fontSize = 11.5.sp) })
                    }
                }
            }
        }

        item {
            Card(
                modifier = Modifier.fillMaxWidth(),
                colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
                border = BorderStroke(1.dp, MaterialTheme.colorScheme.outline.copy(alpha = 0.5f)),
                shape = RoundedCornerShape(16.dp)
            ) {
                Column(Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text("Privacy & Operating Mode", fontWeight = FontWeight.SemiBold, fontSize = 13.5.sp)
                    LazyRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        items(OperatingPrivacyMode.entries) { mode ->
                            FilterChip(
                                selected = settings.privacyMode == mode,
                                onClick = { onUpdateSettings(settings.copy(privacyMode = mode)) },
                                label = { Text(mode.label, fontSize = 11.sp) }
                            )
                        }
                    }
                    Text("Personality Preset", fontWeight = FontWeight.SemiBold, fontSize = 13.5.sp)
                    LazyRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        items(PersonalityPreset.entries) { preset ->
                            FilterChip(
                                selected = settings.preset == preset,
                                onClick = { onUpdateSettings(settings.copy(preset = preset)) },
                                label = { Text(preset.label, fontSize = 11.sp) }
                            )
                        }
                    }
                    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        listOf("en-US" to "English", "hi-IN" to "Hindi / Hinglish").forEach { (tag, label) ->
                            FilterChip(
                                selected = settings.speechLanguageTag == tag,
                                onClick = { onUpdateSettings(settings.copy(speechLanguageTag = tag)) },
                                label = { Text(label, fontSize = 11.sp) }
                            )
                        }
                    }
                }
            }
        }

        item {
            Card(
                modifier = Modifier.fillMaxWidth(),
                colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
                border = BorderStroke(1.dp, MaterialTheme.colorScheme.outline.copy(alpha = 0.5f)),
                shape = RoundedCornerShape(16.dp)
            ) {
                Column(Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween, verticalAlignment = Alignment.CenterVertically) {
                        Text("Local Memory (SQLite FTS5 · $memoryCount)", fontWeight = FontWeight.SemiBold, fontSize = 13.5.sp)
                        TextButton(onClick = onExportMemory) { Text("Export", fontSize = 11.5.sp) }
                    }
                    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
                        OutlinedTextField(
                            value = newMemoryText,
                            onValueChange = { newMemoryText = it },
                            modifier = Modifier.weight(1f),
                            placeholder = { Text("Save local note or fact...", fontSize = 12.sp) },
                            singleLine = true,
                            shape = RoundedCornerShape(10.dp)
                        )
                        Button(
                            enabled = newMemoryText.isNotBlank(),
                            onClick = {
                                onAddMemory(newMemoryText.trim())
                                newMemoryText = ""
                            },
                            shape = RoundedCornerShape(10.dp)
                        ) { Text("Save", fontSize = 12.sp) }
                    }
                    OutlinedTextField(
                        value = memoryQuery,
                        onValueChange = {
                            memoryQuery = it
                            onSearchMemory(it)
                        },
                        modifier = Modifier.fillMaxWidth(),
                        placeholder = { Text("Search local memory (FTS5)...", fontSize = 12.sp) },
                        singleLine = true,
                        shape = RoundedCornerShape(10.dp)
                    )
                }
            }
        }
        if (recentMemories.isNotEmpty()) {
            items(recentMemories.take(8), key = { it.id }) { m ->
                Card(
                    modifier = Modifier.fillMaxWidth(),
                    colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
                    border = BorderStroke(1.dp, MaterialTheme.colorScheme.outline.copy(alpha = 0.4f)),
                    shape = RoundedCornerShape(12.dp)
                ) {
                    Row(Modifier.fillMaxWidth().padding(10.dp), verticalAlignment = Alignment.CenterVertically) {
                        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                            Text("${m.kind} · ${m.provenance}", fontSize = 10.sp, fontFamily = FontFamily.Monospace, color = MaterialTheme.colorScheme.primary)
                            Text(m.content, fontSize = 12.5.sp)
                        }
                        IconButton(onClick = { onDeleteMemory(m.id) }) {
                            Icon(Icons.Outlined.Delete, contentDescription = "Delete memory", modifier = Modifier.size(18.dp))
                        }
                    }
                }
            }
        }
    }
}
