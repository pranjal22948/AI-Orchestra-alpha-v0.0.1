package dev.aiorchestra.mobile

import android.app.NotificationChannel
import android.app.NotificationManager
import android.content.Context
import android.os.Build

/**
 * Native Android Notification Channel setup for mission completion, failures,
 * and pending approvals (redacted lockscreen visibility by default).
 */
object OrchestraNotifications {
    const val CHANNEL_MISSIONS = "orchestra_missions"
    const val CHANNEL_ALERTS = "orchestra_alerts"

    fun ensureChannels(context: Context) {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O) return
        val nm = context.getSystemService(Context.NOTIFICATION_SERVICE) as? NotificationManager ?: return
        val missions = NotificationChannel(
            CHANNEL_MISSIONS,
            "Orchestra Missions",
            NotificationManager.IMPORTANCE_DEFAULT
        ).apply {
            description = "Mission state transitions, checkpoints, and completions."
            lockscreenVisibility = android.app.Notification.VISIBILITY_PRIVATE
        }
        val alerts = NotificationChannel(
            CHANNEL_ALERTS,
            "Guardian & Security Alerts",
            NotificationManager.IMPORTANCE_HIGH
        ).apply {
            description = "Host health warnings and pending approval requests."
            lockscreenVisibility = android.app.Notification.VISIBILITY_PRIVATE
        }
        nm.createNotificationChannel(missions)
        nm.createNotificationChannel(alerts)
    }
}
