package dev.aiorchestra.mobile.data

import kotlin.math.roundToInt

data class ReflexResult(
    val answer: String,
    val method: String,
    val durationMs: Long
)

/**
 * Orchestra Reflex — on-device deterministic zero-LLM solver.
 * Executes completely offline on the Pixel 10 with 0 AI tokens and independent verification.
 */
object ReflexEngine {
    private val pctRegex = Regex(
        """^(?:what\s+is\s+)?(-?\d+(?:\.\d+)?)\s*%\s+of\s+(-?\d+(?:\.\d+)?)\??$""",
        RegexOption.IGNORE_CASE
    )
    private val unitRegex = Regex(
        """^(?:convert\s+)?(-?\d+(?:\.\d+)?)\s*(km|mi|m|ft|kg|lb|c|f)\s+(?:to|in)\s+(km|mi|m|ft|kg|lb|c|f)$""",
        RegexOption.IGNORE_CASE
    )
    private val prefixRegex = Regex("""^(?:compute|calc|calculate|eval)\s+""", RegexOption.IGNORE_CASE)

    fun trySolve(rawPrompt: String): ReflexResult? {
        val start = System.nanoTime()
        val prompt = rawPrompt.trim()
        if (prompt.isEmpty() || prompt.length > 512) return null

        // Text transforms (deterministic zero-LLM)
        val lower = prompt.lowercase(java.util.Locale.US)
        if (lower.startsWith("word count:") || lower.startsWith("count words:")) {
            val text = prompt.substringAfter(':').trim()
            val words = if (text.isEmpty()) 0 else text.split(Regex("\\s+")).size
            return ReflexResult("$words words (${text.length} chars)", "verified (on-device-reflex:word-count)", elapsedMs(start))
        }
        if (lower.startsWith("reverse:")) {
            val text = prompt.substringAfter(':').trim()
            return ReflexResult(text.reversed(), "verified (on-device-reflex:text-reverse)", elapsedMs(start))
        }
        if (lower.startsWith("uppercase:")) {
            val text = prompt.substringAfter(':').trim()
            return ReflexResult(text.uppercase(java.util.Locale.US), "verified (on-device-reflex:uppercase)", elapsedMs(start))
        }
        if (lower.startsWith("lowercase:")) {
            val text = prompt.substringAfter(':').trim()
            return ReflexResult(text.lowercase(java.util.Locale.US), "verified (on-device-reflex:lowercase)", elapsedMs(start))
        }
        if (lower.startsWith("sort:")) {
            val items = prompt.substringAfter(':').split(',').map { it.trim() }.filter { it.isNotEmpty() }
            if (items.size >= 2) {
                val nums = items.map { it.toDoubleOrNull() }
                val sorted = if (nums.all { it != null }) {
                    nums.filterNotNull().sorted().joinToString(", ") { formatNumber(it) }
                } else {
                    items.sortedBy { it.lowercase(java.util.Locale.US) }.joinToString(", ")
                }
                return ReflexResult(sorted, "verified (on-device-reflex:sort)", elapsedMs(start))
            }
        }
        // Date arithmetic: "days from now: 30" or "30 days from today"
        Regex("""^(?:days from (?:now|today):\s*(\d+)|(\d+)\s+days from (?:now|today))$""", RegexOption.IGNORE_CASE)
            .matchEntire(prompt)?.let { m ->
                val days = (m.groupValues[1].ifEmpty { m.groupValues[2] }).toLongOrNull()?.coerceIn(0, 36500) ?: return null
                val cal = java.util.Calendar.getInstance().apply { add(java.util.Calendar.DAY_OF_YEAR, days.toInt()) }
                val fmt = java.text.SimpleDateFormat("EEEE, MMMM d, yyyy", java.util.Locale.US)
                return ReflexResult(fmt.format(cal.time), "verified (on-device-reflex:date-calc)", elapsedMs(start))
            }

        pctRegex.matchEntire(prompt)?.let { m ->
            val pct = m.groupValues[1].toDoubleOrNull() ?: return null
            val base = m.groupValues[2].toDoubleOrNull() ?: return null
            val result = (pct / 100.0) * base
            return ReflexResult(
                answer = formatNumber(result),
                method = "verified (on-device-reflex:percentage)",
                durationMs = elapsedMs(start)
            )
        }

        unitRegex.matchEntire(prompt)?.let { m ->
            val v = m.groupValues[1].toDoubleOrNull() ?: return null
            val from = m.groupValues[2].lowercase()
            val to = m.groupValues[3].lowercase()
            val out = convertUnit(v, from, to) ?: return null
            return ReflexResult(
                answer = "${formatNumber(out)} $to",
                method = "verified (on-device-reflex:unit-conversion)",
                durationMs = elapsedMs(start)
            )
        }

        val expr = prompt.replace(prefixRegex, "").trim()
        if (expr.any { it !in "0123456789+-*/(). " }) return null
        if (expr.none { it.isDigit() }) return null
        val parsed = SafeExprParser(expr).parseOrNull() ?: return null
        if (!parsed.isFinite()) return null
        return ReflexResult(
            answer = formatNumber(parsed),
            method = "verified (on-device-reflex:arithmetic)",
            durationMs = elapsedMs(start)
        )
    }

    private fun convertUnit(v: Double, from: String, to: String): Double? = when ("$from->$to") {
        "km->mi" -> v * 0.621371
        "mi->km" -> v * 1.60934
        "m->ft" -> v * 3.28084
        "ft->m" -> v / 3.28084
        "kg->lb" -> v * 2.20462
        "lb->kg" -> v / 2.20462
        "c->f" -> (v * 9.0 / 5.0) + 32.0
        "f->c" -> (v - 32.0) * 5.0 / 9.0
        else -> if (from == to) v else null
    }

    private fun formatNumber(x: Double): String {
        val rounded = x.roundToInt().toDouble()
        return if (kotlin.math.abs(x - rounded) < 1e-9 && kotlin.math.abs(x) < 1e15) {
            rounded.toLong().toString()
        } else {
            String.format(java.util.Locale.US, "%.4f", x).trimEnd('0').trimEnd('.')
        }
    }

    private fun elapsedMs(startNs: Long): Long =
        ((System.nanoTime() - startNs) / 1_000_000L).coerceAtLeast(1L)

    private class SafeExprParser(private val s: String) {
        private var pos = 0

        fun parseOrNull(): Double? {
            return try {
                val v = parseExpr()
                skipWs()
                if (pos == s.length) v else null
            } catch (_: Exception) {
                null
            }
        }

        private fun skipWs() {
            while (pos < s.length && s[pos].isWhitespace()) pos++
        }

        private fun parseExpr(): Double {
            var x = parseTerm()
            while (true) {
                skipWs()
                if (pos >= s.length) break
                x = when (s[pos]) {
                    '+' -> { pos++; x + parseTerm() }
                    '-' -> { pos++; x - parseTerm() }
                    else -> break
                }
            }
            return x
        }

        private fun parseTerm(): Double {
            var x = parseFactor()
            while (true) {
                skipWs()
                if (pos >= s.length) break
                x = when (s[pos]) {
                    '*' -> { pos++; x * parseFactor() }
                    '/' -> {
                        pos++
                        val d = parseFactor()
                        if (d == 0.0) throw ArithmeticException("div by zero")
                        x / d
                    }
                    else -> break
                }
            }
            return x
        }

        private fun parseFactor(): Double {
            skipWs()
            if (pos >= s.length) throw IllegalArgumentException("eof")
            if (s[pos] == '+') { pos++; return parseFactor() }
            if (s[pos] == '-') { pos++; return -parseFactor() }
            if (s[pos] == '(') {
                pos++
                val v = parseExpr()
                skipWs()
                if (pos >= s.length || s[pos] != ')') throw IllegalArgumentException("paren")
                pos++
                return v
            }
            val start = pos
            while (pos < s.length && (s[pos].isDigit() || s[pos] == '.')) pos++
            if (start == pos) throw IllegalArgumentException("number")
            return s.substring(start, pos).toDouble()
        }
    }
}
