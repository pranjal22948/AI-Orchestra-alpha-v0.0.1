package dev.aiorchestra.mobile.data

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class SlashCommandAndHardwareTest {

    @Test
    fun parse_all16SlashCommandsRecognized() {
        assertEquals(16, OrchestraCommandKind.entries.size)
        for (kind in OrchestraCommandKind.entries) {
            val parsed = SlashCommandParser.parse("${kind.slash} some argument")
            assertNotNull("Expected parse success for ${kind.slash}", parsed)
            assertEquals(kind, parsed!!.kind)
            assertEquals("some argument", parsed.args)
        }
    }

    @Test
    fun parse_caseInsensitiveAndTrimsArgs() {
        val parsed = SlashCommandParser.parse("  /LeArN   prefer concise answers   ")
        assertNotNull(parsed)
        assertEquals(OrchestraCommandKind.LEARN, parsed!!.kind)
        assertEquals("prefer concise answers", parsed.args)

        val noArgs = SlashCommandParser.parse("/STOP")
        assertEquals(OrchestraCommandKind.STOP, noArgs?.kind)
        assertEquals("", noArgs?.args)
    }

    @Test
    fun parse_rejectsNonSlashAndUnknownCommands() {
        assertNull(SlashCommandParser.parse("hello world"))
        assertNull(SlashCommandParser.parse(""))
        assertNull(SlashCommandParser.parse("   "))
        assertNull(SlashCommandParser.parse("/unknown arg"))
        assertNull(SlashCommandParser.parse("/"))
    }

    private fun snapshot(memAvailableMib: Long, lowMemory: Boolean = false) = MobileHardwareSnapshot(
        deviceName = "Pixel 10",
        soc = "Tensor G5",
        cpuCores = 8,
        isaHighlights = listOf("fp16", "i8mm"),
        vulkanVersion = "1.3.0",
        vulkanCompute = true,
        aiCoreInstalled = true,
        aiCoreVersion = "1.0",
        memTotalMib = 12288,
        memAvailableMib = memAvailableMib,
        lowMemory = lowMemory,
        storageFreeGib = 64.0,
        batteryPct = 80,
        isCharging = false,
        thermalStatus = "Nominal",
        thermalHeadroom = null,
        memoryPressure = "Normal",
        displayRefreshHz = 120
    )

    @Test
    fun canFitModelMb_enforces512MibReserveAndLowMemoryFlag() {
        // Default kvOverheadMb = 180, osReserveMib = 512 -> needed = 397 + 180 + 512 = 1089
        assertTrue(snapshot(memAvailableMib = 1089).canFitModelMb(397))
        assertFalse(snapshot(memAvailableMib = 1088).canFitModelMb(397))
        assertFalse(snapshot(memAvailableMib = 4096, lowMemory = true).canFitModelMb(397))

        // Custom kvOverheadMb = 256 -> needed = 500 + 256 + 512 = 1268
        assertTrue(snapshot(memAvailableMib = 1268).canFitModelMb(500, kvOverheadMb = 256))
        assertFalse(snapshot(memAvailableMib = 1267).canFitModelMb(500, kvOverheadMb = 256))
    }

    @Test
    fun canFitModelMb_rejectsNegativeAndOverflowInputs() {
        val snap = snapshot(memAvailableMib = 4096)
        assertFalse(snap.canFitModelMb(0))
        assertFalse(snap.canFitModelMb(-500))
        assertFalse(snap.canFitModelMb(Int.MIN_VALUE))
        assertFalse(snap.canFitModelMb(400, kvOverheadMb = -1000))
        assertFalse(snap.canFitModelMb(400, kvOverheadMb = Int.MIN_VALUE))
        assertFalse(snap.canFitModelMb(Int.MAX_VALUE, kvOverheadMb = Int.MAX_VALUE))
    }
}
