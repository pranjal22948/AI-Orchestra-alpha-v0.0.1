package dev.aiorchestra.mobile.data

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.File
import java.nio.ByteBuffer
import java.nio.ByteOrder

class GgufInspectorTest {

    @get:Rule
    val tempFolder = TemporaryFolder()

    private fun writeHeader(
        fileName: String,
        magic: Int,
        version: Int,
        tensorCount: Long,
        kvCount: Long,
        extraBytes: Int = 0
    ): File {
        val file = tempFolder.newFile(fileName)
        val buf = ByteBuffer.allocate(24 + extraBytes).order(ByteOrder.LITTLE_ENDIAN)
        buf.putInt(magic)
        buf.putInt(version)
        buf.putLong(tensorCount)
        buf.putLong(kvCount)
        file.writeBytes(buf.array())
        return file
    }

    @Test
    fun missingFile_rejected() {
        val missing = File(tempFolder.root, "does-not-exist.gguf")
        val res = GgufInspector.inspect(missing)
        assertFalse(res.validHeader)
        assertEquals("File missing", res.reason)
        assertEquals(0L, res.sizeBytes)
    }

    @Test
    fun truncatedFile_under24BytesRejected() {
        val file = tempFolder.newFile("tiny.gguf").apply { writeBytes(ByteArray(23)) }
        val res = GgufInspector.inspect(file)
        assertFalse(res.validHeader)
        assertEquals("Too small (<24 B)", res.reason)
        assertEquals(23L, res.sizeBytes)
    }

    @Test
    fun badMagic_rejected() {
        val file = writeHeader("badmagic.gguf", 0x12345678, 3, 10, 5)
        val res = GgufInspector.inspect(file)
        assertFalse(res.validHeader)
        assertEquals("Bad magic (not GGUF)", res.reason)
    }

    @Test
    fun unsupportedVersions_v1AndV4Rejected() {
        val ggufMagic = 0x46554747
        val v1 = GgufInspector.inspect(writeHeader("v1.gguf", ggufMagic, 1, 10, 5))
        assertFalse(v1.validHeader)
        assertEquals(1, v1.version)
        assertEquals("Unsupported GGUF v1", v1.reason)

        val v4 = GgufInspector.inspect(writeHeader("v4.gguf", ggufMagic, 4, 10, 5))
        assertFalse(v4.validHeader)
        assertEquals(4, v4.version)
        assertEquals("Unsupported GGUF v4", v4.reason)
    }

    @Test
    fun invalidCounts_rejected() {
        val ggufMagic = 0x46554747
        assertFalse(GgufInspector.inspect(writeHeader("zero_tensors.gguf", ggufMagic, 3, 0, 5)).validHeader)
        assertFalse(GgufInspector.inspect(writeHeader("too_many_tensors.gguf", ggufMagic, 3, 100_001, 5)).validHeader)
        assertFalse(GgufInspector.inspect(writeHeader("neg_kv.gguf", ggufMagic, 3, 10, -1)).validHeader)
        assertFalse(GgufInspector.inspect(writeHeader("too_many_kv.gguf", ggufMagic, 3, 10, 100_001)).validHeader)
    }

    @Test
    fun validV2AndV3Headers_acceptedWithEstimatedRamMib() {
        val ggufMagic = 0x46554747
        val twoMibExtra = (2 * 1024 * 1024) - 24
        val v2 = GgufInspector.inspect(writeHeader("model_v2.gguf", ggufMagic, 2, 128, 32, extraBytes = twoMibExtra))
        assertTrue(v2.validHeader)
        assertEquals(2, v2.version)
        assertEquals(128L, v2.tensorCount)
        assertEquals(32L, v2.kvCount)
        assertEquals(182L, v2.estimatedRamMib)
        assertEquals("Valid GGUF v2 (128 tensors, 32 KV)", v2.reason)

        val v3 = GgufInspector.inspect(writeHeader("model_v3.gguf", ggufMagic, 3, 290, 0))
        assertTrue(v3.validHeader)
        assertEquals(3, v3.version)
        assertEquals(290L, v3.tensorCount)
        assertEquals(0L, v3.kvCount)
        assertEquals(180L, v3.estimatedRamMib)
        assertEquals("Valid GGUF v3 (290 tensors, 0 KV)", v3.reason)
    }
}
