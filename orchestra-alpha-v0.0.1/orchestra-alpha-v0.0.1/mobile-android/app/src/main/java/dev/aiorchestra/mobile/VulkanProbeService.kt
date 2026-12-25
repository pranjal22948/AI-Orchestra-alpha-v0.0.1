package dev.aiorchestra.mobile

import android.app.Service
import android.content.Intent
import android.os.IBinder

/**
 * Isolated secondary Android process (`android:process=":vkprobe"`) for
 * experimental PowerVR DXT-48-1536 Vulkan diagnostics (Fusion Ascendant Track 1–2).
 *
 * Ensures experimental Vulkan driver calls (`vk::Device::createComputePipeline`)
 * can NEVER crash or abort the main AI Orchestra application process.
 */
class VulkanProbeService : Service() {
    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        // Probe runs strictly opt-in; never auto-starts on app launch.
        stopSelf(startId)
        return START_NOT_STICKY
    }
}
