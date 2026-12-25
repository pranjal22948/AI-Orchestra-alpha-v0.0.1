package dev.aiorchestra.mobile.data

import java.io.File
import java.io.RandomAccessFile
import java.nio.ByteBuffer
import java.nio.ByteOrder

data class GgufInspection(
    val fileName: String,
    val absolutePath: String,
    val sizeBytes: Long,
    val validHeader: Boolean,
    val version: Int,
    val tensorCount: Long,
    val kvCount: Long,
    val estimatedRamMib: Long,
    val reason: String
)

/**
 * Bounded, read-only GGUF v2/v3 header validator (Project Nano Fusion Phase IV).
 * Rejects truncated, corrupted, or non-GGUF files without allocating large buffers.
 */
object GgufInspector {
    private const val GGUF_MAGIC = 0x46554747 // "GGUF" little-endian
    private const val MAX_ALLOWED_BYTES = 8L * 1024L * 1024L * 1024L // 8 GiB hard safety ceiling

    fun modelDir(context: android.content.Context): File {
        val dir = context.getExternalFilesDir("models") ?: File(context.filesDir, "models")
        if (!dir.exists()) dir.mkdirs()
        return dir
    }

    fun scanScopedModels(context: android.content.Context): List<GgufInspection> {
        val dir = modelDir(context)
        val files = dir.listFiles { f -> f.isFile && f.name.endsWith(".gguf", ignoreCase = true) }
            ?: return emptyList()
        return files.sortedBy { it.name }.map { inspect(it) }
    }

    fun inspect(file: File): GgufInspection {
        val size = file.length()
        if (!file.exists() || !file.isFile) {
            return GgufInspection(file.name, file.absolutePath, 0, false, 0, 0, 0, 0, "File missing")
        }
        if (size < 24L) {
            return GgufInspection(file.name, file.absolutePath, size, false, 0, 0, 0, 0, "Too small (<24 B)")
        }
        if (size > MAX_ALLOWED_BYTES) {
            return GgufInspection(file.name, file.absolutePath, size, false, 0, 0, 0, 0, "Exceeds 8 GiB safety limit")
        }
        return try {
            val header = ByteArray(24)
            RandomAccessFile(file, "r").use { raf ->
                raf.readFully(header)
            }
            val buf = ByteBuffer.wrap(header).order(ByteOrder.LITTLE_ENDIAN)
            val magic = buf.int
            val version = buf.int
            val tensorCount = buf.long
            val kvCount = buf.long

            if (magic != GGUF_MAGIC) {
                return GgufInspection(file.name, file.absolutePath, size, false, version, tensorCount, kvCount, 0, "Bad magic (not GGUF)")
            }
            if (version !in 2..3) {
                return GgufInspection(file.name, file.absolutePath, size, false, version, tensorCount, kvCount, 0, "Unsupported GGUF v$version")
            }
            if (tensorCount <= 0 || tensorCount > 100_000 || kvCount < 0 || kvCount > 100_000) {
                return GgufInspection(file.name, file.absolutePath, size, false, version, tensorCount, kvCount, 0, "Invalid header counts")
            }
            // Conservative estimate: weights + ~180 MiB KV/compute scratch for 2K context
            val estMib = (size / (1024L * 1024L)) + 180L
            GgufInspection(
                fileName = file.name,
                absolutePath = file.absolutePath,
                sizeBytes = size,
                validHeader = true,
                version = version,
                tensorCount = tensorCount,
                kvCount = kvCount,
                estimatedRamMib = estMib,
                reason = "Valid GGUF v$version ($tensorCount tensors, $kvCount KV)"
            )
        } catch (t: Throwable) {
            GgufInspection(file.name, file.absolutePath, size, false, 0, 0, 0, 0, "Read error: ${t.javaClass.simpleName}")
        }
    }
}
