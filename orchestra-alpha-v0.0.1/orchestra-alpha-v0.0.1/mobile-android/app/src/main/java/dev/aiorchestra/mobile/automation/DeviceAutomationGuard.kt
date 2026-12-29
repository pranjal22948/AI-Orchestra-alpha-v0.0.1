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
    val sensitiveActionConfirmed: Boolean
)

data class DeviceActionDecision(
    val allowed: Boolean,
    val reason: String,
    val auditTag: String
)

/**
 * Orchestra Mobile fail-closed device automation guard.
 *
 * Enforces:
 * 1. Explicit accessibility consent & visible operation indicator.
 * 2. Immediate cooperative cancellation via [AtomicBoolean].
 * 3. Sensitive-package & password/OTP screen blocking (expanded from MuseDive `PaymentStop`).
 * 4. Strict preservation of `STRICT_OFFLINE` and `PHONE_ONLY` privacy gates.
 */
object DeviceAutomationGuard {

    private val blockedSensitivePackages: Set<String> = setOf(
        "jp.ne.paypay.android.app",
        "com.google.android.apps.walletnfcrel",
        "com.google.android.apps.authenticator2",
        "com.authy.authy",
        "com.x8bit.bitwarden",
        "com.onepassword.android",
        "com.android.settings.password"
    )

    private val sensitiveKeywords: List<String> = listOf(
        "password",
        "passcode",
        "otp",
        "one-time code",
        "verification code",
        "cvv",
        "seed phrase",
        "recovery phrase"
    )

    fun isSensitivePackage(packageName: String): Boolean {
        val pkg = packageName.trim().lowercase()
        if (pkg in blockedSensitivePackages) return true
        return pkg.contains("wallet") || pkg.contains("banking") || pkg.contains("authenticator")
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
        if (req.containsPasswordField || isSensitiveLabel(req.targetLabel)) {
            return DeviceActionDecision(false, "password_or_otp_field_blocked", "credential_stop")
        }
        val consequential = req.kind == DeviceActionKind.TEXT_ENTRY || req.kind == DeviceActionKind.LAUNCH_APP
        if (consequential && !state.sensitiveActionConfirmed) {
            return DeviceActionDecision(false, "explicit_confirmation_required", "confirm_needed")
        }
        return DeviceActionDecision(true, "authorized_local_action", "ok")
    }
}
