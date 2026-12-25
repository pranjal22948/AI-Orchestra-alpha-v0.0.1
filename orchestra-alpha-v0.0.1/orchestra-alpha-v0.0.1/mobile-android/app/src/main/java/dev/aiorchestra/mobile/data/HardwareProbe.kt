package dev.aiorchestra.mobile.data

import android.app.ActivityManager
import android.content.Context
import android.content.pm.FeatureInfo
import android.content.pm.PackageManager
import android.os.BatteryManager
import android.os.Build
import android.os.Environment
import android.os.PowerManager
import android.os.StatFs
import java.io.File

data class MobileHardwareSnapshot(
    val deviceName: String,
    val soc: String,
    val cpuCores: Int,
    val isaHighlights: List<String>,
    val vulkanVersion: String,
    val vulkanCompute: Boolean,
    val aiCoreInstalled: Boolean,
    val aiCoreVersion: String,
    val memTotalMib: Long,
    val memAvailableMib: Long,
    val lowMemory: Boolean,
    val storageFreeGib: Double,
    val batteryPct: Int,
    val isCharging: Boolean,
    val thermalStatus: String,
    val displayRefreshHz: Int
)

/**
 * Strictly read-only Android hardware capability registry (Project Nano Fusion).
 * Distinguishes detected hardware from usable inference acceleration.
 */
object HardwareProbe {
    fun probe(context: Context): MobileHardwareSnapshot {
        val pm = context.packageManager
        val cpuCores = Runtime.getRuntime().availableProcessors()
        val isaHighlights = readIsaHighlights()

        val vulkanFeature: FeatureInfo? = pm.systemAvailableFeatures.firstOrNull {
            it.name == PackageManager.FEATURE_VULKAN_HARDWARE_VERSION
        }
        val vulkanVer = vulkanFeature?.version?.let { v ->
            val major = (v shr 22) and 0x3FF
            val minor = (v shr 12) and 0x3FF
            val patch = v and 0xFFF
            "$major.$minor.$patch"
        } ?: "absent"
        val vulkanCompute = pm.hasSystemFeature(PackageManager.FEATURE_VULKAN_HARDWARE_COMPUTE)

        val (aiCoreInstalled, aiCoreVer) = try {
            val info = pm.getPackageInfo("com.google.android.aicore", 0)
            true to (info.versionName ?: "installed")
        } catch (_: Exception) {
            false to "not installed"
        }

        val am = context.getSystemService(Context.ACTIVITY_SERVICE) as? ActivityManager
        val mi = ActivityManager.MemoryInfo()
        am?.getMemoryInfo(mi)

        val stat = StatFs(Environment.getDataDirectory().path)
        val freeGib = ((stat.availableBytes.toDouble() / (1024.0 * 1024.0 * 1024.0)) * 10.0).toLong() / 10.0

        val bm = context.getSystemService(Context.BATTERY_SERVICE) as? BatteryManager
        val battPct = bm?.getIntProperty(BatteryManager.BATTERY_PROPERTY_CAPACITY) ?: -1
        val charging = bm?.isCharging ?: false

        val powerMgr = context.getSystemService(Context.POWER_SERVICE) as? PowerManager
        val thermal = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            when (powerMgr?.currentThermalStatus) {
                PowerManager.THERMAL_STATUS_NONE -> "Nominal"
                PowerManager.THERMAL_STATUS_LIGHT -> "Light"
                PowerManager.THERMAL_STATUS_MODERATE -> "Moderate"
                PowerManager.THERMAL_STATUS_SEVERE -> "Severe"
                PowerManager.THERMAL_STATUS_CRITICAL -> "Critical"
                else -> "Normal"
            }
        } else "Unavailable"

        val hz = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            context.display?.refreshRate?.toInt() ?: 60
        } else 60

        val soc = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            "${Build.SOC_MANUFACTURER} ${Build.SOC_MODEL}".trim()
        } else Build.HARDWARE

        return MobileHardwareSnapshot(
            deviceName = "${Build.MODEL} (${Build.DEVICE})",
            soc = soc,
            cpuCores = cpuCores,
            isaHighlights = isaHighlights,
            vulkanVersion = vulkanVer,
            vulkanCompute = vulkanCompute,
            aiCoreInstalled = aiCoreInstalled,
            aiCoreVersion = aiCoreVer,
            memTotalMib = mi.totalMem / (1024 * 1024),
            memAvailableMib = mi.availMem / (1024 * 1024),
            lowMemory = mi.lowMemory,
            storageFreeGib = freeGib,
            batteryPct = battPct,
            isCharging = charging,
            thermalStatus = thermal,
            displayRefreshHz = hz
        )
    }

    private fun readIsaHighlights(): List<String> = try {
        val text = File("/proc/cpuinfo").readText()
        val line = text.lineSequence().firstOrNull { it.startsWith("Features") } ?: ""
        val tokens = line.substringAfter(':').trim().split(Regex("\\s+")).toSet()
        listOf("asimddp", "fp16", "fphp", "i8mm", "bf16", "sve", "sve2", "svei8mm", "svebf16")
            .filter { it in tokens }
    } catch (_: Exception) {
        emptyList()
    }
}
