// SPDX-License-Identifier: Apache-2.0
package dev.aiorchestra.mobile

import dev.aiorchestra.mobile.automation.DeviceActionKind
import dev.aiorchestra.mobile.automation.DeviceActionRequest
import dev.aiorchestra.mobile.automation.DeviceAutomationGuard
import dev.aiorchestra.mobile.automation.DeviceAutomationState
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.util.concurrent.atomic.AtomicBoolean

class DeviceAutomationGuardTest {

    private fun baseState(
        consented: Boolean = true,
        visible: Boolean = true,
        strictOffline: Boolean = true,
        phoneOnly: Boolean = true,
        confirmed: Boolean = true
    ) = DeviceAutomationState(
        accessibilityConsented = consented,
        visibleIndicatorActive = visible,
        strictOffline = strictOffline,
        phoneOnly = phoneOnly,
        sensitiveActionConfirmed = confirmed
    )

    @Test
    fun blocksPaymentWalletAndPasswordScreens() {
        val cancel = AtomicBoolean(false)
        val pay = DeviceAutomationGuard.evaluate(
            DeviceActionRequest("r1", DeviceActionKind.TAP, "jp.ne.paypay.android.app", "Pay"),
            baseState(),
            cancel
        )
        assertFalse(pay.allowed)
        assertEquals("payment_stop", pay.auditTag)

        val pwd = DeviceAutomationGuard.evaluate(
            DeviceActionRequest("r2", DeviceActionKind.READ_SCREEN_TREE, "com.example.app", "Enter OTP code", containsPasswordField = true),
            baseState(),
            cancel
        )
        assertFalse(pwd.allowed)
        assertEquals("credential_stop", pwd.auditTag)
    }

    @Test
    fun enforcesConsentVisibleIndicatorCancellationAndOfflinePrivacy() {
        val cancel = AtomicBoolean(false)
        val noConsent = DeviceAutomationGuard.evaluate(
            DeviceActionRequest("r3", DeviceActionKind.TAP, "com.example.notes", "New note"),
            baseState(consented = false),
            cancel
        )
        assertFalse(noConsent.allowed)
        assertEquals("no_consent", noConsent.auditTag)

        val remoteInOffline = DeviceAutomationGuard.evaluate(
            DeviceActionRequest("r4", DeviceActionKind.READ_SCREEN_TREE, "com.example.notes", requiresRemoteTelemetry = true),
            baseState(strictOffline = true, phoneOnly = true),
            cancel
        )
        assertFalse(remoteInOffline.allowed)
        assertEquals("privacy_gate", remoteInOffline.auditTag)

        cancel.set(true)
        val cancelled = DeviceAutomationGuard.evaluate(
            DeviceActionRequest("r5", DeviceActionKind.TAP, "com.example.notes", "Save"),
            baseState(),
            cancel
        )
        assertFalse(cancelled.allowed)
        assertEquals("cancel", cancelled.auditTag)
    }

    @Test
    fun allowsConsentedLocalActionAndRequiresConfirmationForTextEntry() {
        val cancel = AtomicBoolean(false)
        val tapOk = DeviceAutomationGuard.evaluate(
            DeviceActionRequest("r6", DeviceActionKind.TAP, "com.example.notes", "Create"),
            baseState(confirmed = false),
            cancel
        )
        assertTrue(tapOk.allowed)

        val textNeedsConfirm = DeviceAutomationGuard.evaluate(
            DeviceActionRequest("r7", DeviceActionKind.TEXT_ENTRY, "com.example.notes", "Body"),
            baseState(confirmed = false),
            cancel
        )
        assertFalse(textNeedsConfirm.allowed)
        assertEquals("confirm_needed", textNeedsConfirm.auditTag)
    }

    @Test
    fun enforcesTaskScopeForegroundValidationPermissionDialogsAndLocalAudit() {
        DeviceAutomationGuard.clearAuditForTest()
        val cancel = AtomicBoolean(false)

        // Android permission controller dialog must be blocked
        val permDialog = DeviceAutomationGuard.evaluate(
            DeviceActionRequest("r8", DeviceActionKind.TAP, "com.google.android.permissioncontroller", "Allow"),
            baseState(),
            cancel
        )
        assertFalse(permDialog.allowed)
        assertEquals("payment_stop", permDialog.auditTag)

        // Package outside task scope must be denied
        val outOfScope = DeviceAutomationGuard.evaluate(
            DeviceActionRequest("r9", DeviceActionKind.TAP, "com.other.app", "Open"),
            baseState().copy(
                allowedTaskPackages = setOf("com.example.notes"),
                foregroundPackage = "com.other.app"
            ),
            cancel
        )
        assertFalse(outOfScope.allowed)
        assertEquals("scope_denied", outOfScope.auditTag)

        // Foreground mismatch must be denied
        val fgMismatch = DeviceAutomationGuard.evaluate(
            DeviceActionRequest("r10", DeviceActionKind.TAP, "com.example.notes", "Save"),
            baseState().copy(
                allowedTaskPackages = setOf("com.example.notes"),
                foregroundPackage = "com.unexpected.overlay"
            ),
            cancel
        )
        assertFalse(fgMismatch.allowed)
        assertEquals("fg_mismatch", fgMismatch.auditTag)

        // Scoped foreground-matching local action allowed and audited
        val scopedOk = DeviceAutomationGuard.evaluate(
            DeviceActionRequest("r11", DeviceActionKind.TAP, "com.example.notes", "Save"),
            baseState().copy(
                allowedTaskPackages = setOf("com.example.notes"),
                foregroundPackage = "com.example.notes"
            ),
            cancel
        )
        assertTrue(scopedOk.allowed)
        assertEquals(4, DeviceAutomationGuard.recentAuditEntries(10).size)
    }
}
