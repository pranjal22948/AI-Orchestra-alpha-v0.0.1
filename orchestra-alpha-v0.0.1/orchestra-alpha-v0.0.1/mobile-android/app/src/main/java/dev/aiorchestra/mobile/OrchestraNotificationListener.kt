package dev.aiorchestra.mobile

import android.service.notification.NotificationListenerService
import android.service.notification.StatusBarNotification
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow

data class NotificationDigestItem(
    val packageName: String,
    val title: String,
    val snippet: String,
    val postedAtMs: Long
)

/**
 * Opt-in local notification intelligence listener (Project Omega Section 30).
 * - Disabled until user explicitly enables it in Android Notification Access settings.
 * - Filters sensitive OTP/banking/password keywords by default.
 * - Never transmits notification contents externally and never auto-replies.
 */
class OrchestraNotificationListener : NotificationListenerService() {
    companion object {
        private val SENSITIVE_KEYWORDS = listOf("otp", "verification code", "password", "pin", "bank", "debit", "credit card")
        private val _recent = MutableStateFlow<List<NotificationDigestItem>>(emptyList())
        val recent: StateFlow<List<NotificationDigestItem>> = _recent

        fun clearAll() {
            _recent.value = emptyList()
        }
    }

    override fun onNotificationPosted(sbn: StatusBarNotification?) {
        sbn ?: return
        val pkg = sbn.packageName ?: return
        if (pkg == packageName) return
        val extras = sbn.notification?.extras ?: return
        val title = extras.getCharSequence("android.title")?.toString().orEmpty().trim()
        val text = extras.getCharSequence("android.text")?.toString().orEmpty().trim()
        if (title.isEmpty() && text.isEmpty()) return
        val combined = "$title $text".lowercase(java.util.Locale.US)
        // Exclude sensitive financial / authentication notifications by default
        if (SENSITIVE_KEYWORDS.any { it in combined }) return
        val item = NotificationDigestItem(pkg, title.take(80), text.take(160), sbn.postTime)
        _recent.value = (listOf(item) + _recent.value).take(25)
    }
}
