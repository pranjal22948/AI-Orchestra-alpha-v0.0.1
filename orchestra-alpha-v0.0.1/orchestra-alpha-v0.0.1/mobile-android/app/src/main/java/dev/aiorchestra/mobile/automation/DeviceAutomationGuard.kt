// SPDX-License-Identifier: Apache-2.0
// Sensitive-screen stop & accessibility guard concepts adapted from
// notef-neighbor/musedive-android (commit 7aceac2de2, Apache-2.0, Copyright 2026 notef).
// All Meta/Muse cloud and relay dependencies intentionally omitted.

package dev.aiorchestra.mobile.automation

import java.util.concurrent.atomic.AtomicBoolean

enum class DeviceActionKind {
    READ_SCREEN_TREE,
    TAP,
    SWIPE,
    TEXT_ENTRY,
    LAUNCH_APP,
    GLOBAL_NAVIGATION
}

data class DeviceActionRequest(
    val requestId: String,
    val kind: DeviceActionKind,
    val targetPackage: String,
    val targetLabel: String = "",
    val containsPasswordField: Boolean = false,
    val requiresRemoteTelemetry: Boolean = false
)

data class DeviceAutomationState(
    val accessibilityConsented: Boolean,
    val visibleIndicatorActive: Boolean,
    val strictOffline: Boolean,
    val phoneOnly: Boolean,
    val sensitiveActionConfirmed: Boolean,
    val allowedTaskPackages: Set<String> = emptySet(),
    val foregroundPackage: String? = null
)

data class DeviceActionDecision(
    val allowed: Boolean,
    val reason: String,
    val auditTag: String
)

data class DeviceAuditEntry(
    val timestampMs: Long,
    val requestId: String,
    val kind: DeviceActionKind,
    val targetPackage: String,
    val allowed: Boolean,
    val auditTag: String,
    val reason: String
)

/**
 * Orchestra Mobile fail-closed device automation guard.
 *
 * Enforces:
 * 1. Explicit accessibility consent & visible operation indicator.
 * 2. Immediate cooperative cancellation via [AtomicBoolean].
 * 3. Default-deny task-scoped package allowlist & foreground package validation.
 * 4. Sensitive-package, Android permission dialog, and password/OTP blocking
 *    (adapted from MuseDive `PaymentStop`).
 * 5. Strict preservation of `STRICT_OFFLINE` and `PHONE_ONLY` privacy gates.
 * 6. Bounded local-only audit log.
 */
object DeviceAutomationGuard {

    private const val MAX_AUDIT_ENTRIES = 256
    private val auditLog = ArrayDeque<DeviceAuditEntry>()

    private val blockedSensitivePackages: Set<String> = setOf(
        "jp.ne.paypay.android.app",
        "com.google.android.apps.walletnfcrel",
        "com.google.android.apps.authenticator2",
        "com.authy.authy",
        "com.x8bit.bitwarden",
        "com.onepassword.android",
        "com.android.settings.password",
        "com.google.android.permissioncontroller",
        "com.android.permissioncontroller",
        "com.android.packageinstaller",
        "com.google.android.packageinstaller",
        "com.android.systemui.biometrics"
    )

    private val sensitiveKeywords: List<String> = listOf(
        "password",
        "passcode",
        "otp",
        "one-time code",
        "verification code",
        "cvv",
        "seed phrase",
        "recovery phrase",
        "allow permission",
        "grant access"
    )

    fun isSensitivePackage(packageName: String): Boolean {
        val pkg = packageName.trim().lowercase()
        if (pkg in blockedSensitivePackages) return true
        return pkg.contains("wallet")
            || pkg.contains("banking")
            || pkg.contains("authenticator")
            || pkg.contains("permissioncontroller")
    }

    fun isSensitiveLabel(label: String): Boolean {
        val lower = label.trim().lowercase()
        return sensitiveKeywords.any { lower.contains(it) }
    }

    fun evaluate(
        req: DeviceActionRequest,
        state: DeviceAutomationState,
        cancelled: AtomicBoolean
    ): DeviceActionDecision {
        val decision = evaluateInternal(req, state, cancelled)
        recordAudit(
            DeviceAuditEntry(
                timestampMs = System.currentTimeMillis(),
                requestId = req.requestId,
                kind = req.kind,
                targetPackage = req.targetPackage,
                allowed = decision.allowed,
                auditTag = decision.auditTag,
                reason = decision.reason
            )
        )
        return decision
    }

    private fun evaluateInternal(
        req: DeviceActionRequest,
        state: DeviceAutomationState,
        cancelled: AtomicBoolean
    ): DeviceActionDecision {
        if (cancelled.get()) {
            return DeviceActionDecision(false, "cancelled_by_user", "cancel")
        }
        if (!state.accessibilityConsented) {
            return DeviceActionDecision(false, "accessibility_consent_required", "no_consent")
        }
        if (!state.visibleIndicatorActive) {
            return DeviceActionDecision(false, "visible_indicator_required", "invisible_blocked")
        }
        if (req.requiresRemoteTelemetry && (state.strictOffline || state.phoneOnly)) {
            return DeviceActionDecision(false, "blocked_by_offline_or_phone_only_policy", "privacy_gate")
        }
        if (isSensitivePackage(req.targetPackage)) {
            return DeviceActionDecision(false, "payment_or_credential_app_blocked", "payment_stop")
        }
        if (state.foregroundPackage != null) {
            if (isSensitivePackage(state.foregroundPackage)) {
                return DeviceActionDecision(false, "foreground_sensitive_app_blocked", "payment_stop")
            }
            if (req.kind != DeviceActionKind.LAUNCH_APP
                && !state.foregroundPackage.equals(req.targetPackage, ignoreCase = true)
            ) {
                return DeviceActionDecision(false, "foreground_package_mismatch", "fg_mismatch")
            }
        }
        if (state.allowedTaskPackages.isNotEmpty()
            && state.allowedTaskPackages.none { it.equals(req.targetPackage, ignoreCase = true) }
        ) {
            return DeviceActionDecision(false, "package_not_in_task_scope", "scope_denied")
        }
        if (req.containsPasswordField || isSensitiveLabel(req.targetLabel)) {
            return DeviceActionDecision(false, "password_or_otp_field_blocked", "credential_stop")
        }
        val consequential = req.kind == DeviceActionKind.TEXT_ENTRY || req.kind == DeviceActionKind.LAUNCH_APP
        if (consequential && !state.sensitiveActionConfirmed) {
            return DeviceActionDecision(false, "explicit_confirmation_required", "confirm_needed")
        }
        return DeviceActionDecision(true, "authorized_local_action", "ok")
    }

    @Synchronized
    private fun recordAudit(entry: DeviceAuditEntry) {
        if (auditLog.size >= MAX_AUDIT_ENTRIES) {
            auditLog.removeFirst()
        }
        auditLog.addLast(entry)
    }

    @Synchronized
    fun recentAuditEntries(limit: Int = 32): List<DeviceAuditEntry> {
        val take = limit.coerceIn(1, MAX_AUDIT_ENTRIES)
        return auditLog.takeLast(take)
    }

    @Synchronized
    fun clearAuditForTest() {
        auditLog.clear()
    }
}
