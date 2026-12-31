package dev.aiorchestra.mobile.data

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.text.SimpleDateFormat
import java.util.Calendar
import java.util.Locale

class ReflexEngineTest {

    @Test
    fun arithmetic_precedenceAndParentheses() {
        val r1 = ReflexEngine.trySolve("2 + 3 * 4")
        assertNotNull(r1)
        assertEquals("14", r1!!.answer)
        assertEquals("verified (on-device-reflex:arithmetic)", r1.method)

        val r2 = ReflexEngine.trySolve("(2 + 3) * 4")
        assertEquals("20", r2?.answer)

        val r3 = ReflexEngine.trySolve("compute (10 - 4) / 2 + 1.5")
        assertEquals("4.5", r3?.answer)

        val r4 = ReflexEngine.trySolve("calc -5 + +12")
        assertEquals("7", r4?.answer)
    }

    @Test
    fun arithmetic_divisionByZeroAndInvalidInputsReturnNull() {
        assertNull(ReflexEngine.trySolve("10 / 0"))
        assertNull(ReflexEngine.trySolve("1 / (5 - 5)"))
        assertNull(ReflexEngine.trySolve("(2 + 3"))
        assertNull(ReflexEngine.trySolve("2 + 3)"))
        assertNull(ReflexEngine.trySolve(""))
        assertNull(ReflexEngine.trySolve("   "))
        assertNull(ReflexEngine.trySolve("hello world"))
        assertNull(ReflexEngine.trySolve("+++"))
    }

    @Test
    fun lengthGuard_rejectsOver512Chars() {
        val exact512 = "1+".repeat(255) + "11"
        assertEquals(512, exact512.length)
        assertEquals("266", ReflexEngine.trySolve(exact512)?.answer)

        val over512 = "1+".repeat(256) + "1"
        assertEquals(513, over512.length)
        assertNull(ReflexEngine.trySolve(over512))
    }

    @Test
    fun percentages_supportedFormats() {
        val r1 = ReflexEngine.trySolve("15% of 200")
        assertEquals("30", r1?.answer)
        assertEquals("verified (on-device-reflex:percentage)", r1?.method)

        val r2 = ReflexEngine.trySolve("What is 12.5% of 80?")
        assertEquals("10", r2?.answer)

        val r3 = ReflexEngine.trySolve("25 % of 50")
        assertEquals("12.5", r3?.answer)
    }

    @Test
    fun unitConversions_allSupportedPairs() {
        assertEquals("6.2137 mi", ReflexEngine.trySolve("10 km to mi")?.answer)
        assertEquals("1.6093 km", ReflexEngine.trySolve("1 mi to km")?.answer)
        assertEquals("3.2808 ft", ReflexEngine.trySolve("1 m in ft")?.answer)
        assertEquals("1 m", ReflexEngine.trySolve("3.28084 ft to m")?.answer)
        assertEquals("2.2046 lb", ReflexEngine.trySolve("1 kg to lb")?.answer)
        assertEquals("1 kg", ReflexEngine.trySolve("2.20462 lb to kg")?.answer)
        assertEquals("212 f", ReflexEngine.trySolve("convert 100 c to f")?.answer)
        assertEquals("0 c", ReflexEngine.trySolve("32 F to C")?.answer)
        assertEquals("5 km", ReflexEngine.trySolve("5 km to km")?.answer)
        assertEquals("verified (on-device-reflex:unit-conversion)", ReflexEngine.trySolve("10 km to mi")?.method)
    }

    @Test
    fun unitConversions_incompatibleUnitsReturnNull() {
        assertNull(ReflexEngine.trySolve("10 km to kg"))
        assertNull(ReflexEngine.trySolve("25 c to mi"))
    }

    @Test
    fun textTransforms_wordCountReverseCaseAndSort() {
        val wc = ReflexEngine.trySolve("word count: one two   three")
        assertEquals("3 words (15 chars)", wc?.answer)
        assertEquals("verified (on-device-reflex:word-count)", wc?.method)

        assertEquals("0 words (0 chars)", ReflexEngine.trySolve("count words:   ")?.answer)
        assertEquals("olleh", ReflexEngine.trySolve("reverse: hello")?.answer)
        assertEquals("HELLO WORLD", ReflexEngine.trySolve("uppercase: Hello World")?.answer)
        assertEquals("hello world", ReflexEngine.trySolve("lowercase: Hello World")?.answer)

        assertEquals("1, 2, 10, 30", ReflexEngine.trySolve("sort: 30, 2, 10, 1")?.answer)
        assertEquals("alpha, beta, Gamma", ReflexEngine.trySolve("sort: Gamma, alpha, beta")?.answer)
        // Single item sort falls through to arithmetic parser and returns null
        assertNull(ReflexEngine.trySolve("sort: onlyone"))
    }

    @Test
    fun dateMath_daysFromNowAndToday() {
        val fmt = SimpleDateFormat("EEEE, MMMM d, yyyy", Locale.US)
        val cal = Calendar.getInstance().apply { add(Calendar.DAY_OF_YEAR, 30) }
        val expected = fmt.format(cal.time)

        val r1 = ReflexEngine.trySolve("days from now: 30")
        assertEquals(expected, r1?.answer)
        assertEquals("verified (on-device-reflex:date-calc)", r1?.method)

        val r2 = ReflexEngine.trySolve("30 days from today")
        assertEquals(expected, r2?.answer)
        assertTrue(r2!!.durationMs >= 1L)
    }
}
