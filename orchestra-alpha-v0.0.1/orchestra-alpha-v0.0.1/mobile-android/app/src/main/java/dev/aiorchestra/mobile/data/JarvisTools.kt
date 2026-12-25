package dev.aiorchestra.mobile.data

import android.content.Context
import android.content.Intent
import android.provider.AlarmClock
import android.provider.Settings
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

data class ToolExecutionResult(
    val toolName: String,
    val output: String,
    val verified: Boolean = true,
    val requiresConfirmation: Boolean = false
)

/**
 * Typed local JARVIS tool registry (Project JARVIS Infinity Wave 8).
 * Strictly deterministic, validated arguments, zero shell execution, zero
 * silent calls/messages/settings mutations.
 */
object JarvisTools {
    fun tryExecute(
        context: Context,
        prompt: String,
        hw: MobileHardwareSnapshot,
        memoryDb: LocalMemoryDb
    ): ToolExecutionResult? {
        val lower = prompt.trim().lowercase(Locale.US)

        // 1. Deterministic Reflex (math, percentages, units)
        ReflexEngine.trySolve(prompt)?.let {
            return ToolExecutionResult("reflex_compute", it.answer, verified = true)
        }

        // 2. Current time / date
        if (lower.matches(Regex(".*\\b(what time|current time|time is it)\\b.*"))) {
            val fmt = SimpleDateFormat("hh:mm a (EEEE, MMM d, yyyy)", Locale.US)
            return ToolExecutionResult("clock_time", "It is ${fmt.format(Date())}.")
        }
        if (lower.matches(Regex(".*\\b(what date|today's date|date today)\\b.*"))) {
            val fmt = SimpleDateFormat("EEEE, MMMM d, yyyy", Locale.US)
            return ToolExecutionResult("clock_date", "Today is ${fmt.format(Date())}.")
        }

        // 3. Hardware status tools
        if (lower.contains("battery") && (lower.contains("status") || lower.contains("level") || lower.contains("how much"))) {
            val ch = if (hw.isCharging) " (charging)" else ""
            return ToolExecutionResult("device_battery", "Battery is at ${hw.batteryPct}%$ch. Thermal status: ${hw.thermalStatus}.")
        }
        if (lower.contains("memory status") || lower.contains("ram status") || lower.contains("how much ram")) {
            return ToolExecutionResult(
                "device_memory",
                "Available RAM: ${hw.memAvailableMib} / ${hw.memTotalMib} MiB (${hw.memoryPressure} pressure)."
            )
        }
        if (lower.contains("storage status") || lower.contains("free storage") || lower.contains("how much storage")) {
            return ToolExecutionResult("device_storage", "Internal /data free storage: ${hw.storageFreeGib} GiB.")
        }
        if (lower.contains("thermal status") || lower.contains("temperature") && lower.contains("phone")) {
            val hr = hw.thermalHeadroom?.let { String.format(Locale.US, "%.2f", it) } ?: "n/a"
            return ToolExecutionResult("device_thermal", "Thermal status: ${hw.thermalStatus} (headroom: $hr).")
        }

        // 4. Local memory save / search
        if (lower.startsWith("remember:") || lower.startsWith("remember that ")) {
            val fact = prompt.trim()
                .replaceFirst(Regex("^(?i)remember:\\s*"), "")
                .replaceFirst(Regex("^(?i)remember that\\s+"), "")
                .trim()
            if (fact.isNotEmpty()) {
                memoryDb.addMemory("fact", fact, "user_statement")
                return ToolExecutionResult("memory_save", "Saved locally: \"$fact\" (provenance: user_statement).")
            }
        }
        if (lower.startsWith("recall ") || lower.startsWith("search memory ")) {
            val q = prompt.trim()
                .replaceFirst(Regex("^(?i)recall\\s+"), "")
                .replaceFirst(Regex("^(?i)search memory\\s+"), "")
                .trim()
            val hits = memoryDb.search(q, 5)
            val msg = if (hits.isEmpty()) "No local memory matches \"$q\"."
            else hits.joinToString("\n") { "• [${it.kind}/${it.provenance}] ${it.content}" }
            return ToolExecutionResult("memory_search", msg)
        }

        // 5. Timer helper (safe explicit Android intent)
        val timerMatch = Regex("\\bset (?:a )?timer (?:for )?(\\d+)\\s*(second|seconds|sec|minute|minutes|min)\\b").find(lower)
        if (timerMatch != null) {
            val amount = timerMatch.groupValues[1].toIntOrNull()?.coerceIn(1, 3600) ?: 60
            val unit = timerMatch.groupValues[2]
            val seconds = if (unit.startsWith("min")) amount * 60 else amount
            val intent = Intent(AlarmClock.ACTION_SET_TIMER).apply {
                putExtra(AlarmClock.EXTRA_LENGTH, seconds)
                putExtra(AlarmClock.EXTRA_SKIP_UI, false)
                addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            }
            val started = runCatching { context.startActivity(intent) }.isSuccess
            return ToolExecutionResult(
                "clock_timer",
                if (started) "Opened timer UI for $amount $unit ($seconds s)." else "No compatible clock app handled timer intent.",
                verified = started
            )
        }

        // 6. Open authorized settings UI
        if (lower == "open wifi settings" || lower == "open network settings") {
            runCatching {
                context.startActivity(Intent(Settings.ACTION_WIFI_SETTINGS).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
            }
            return ToolExecutionResult("open_settings", "Opened Android Wi-Fi settings.")
        }

        return null
    }
}
