// SPDX-License-Identifier: Apache-2.0
// Adapted from notef-neighbor/musedive-android (commit 7aceac2de2, Apache-2.0, Copyright 2026 notef):
// PilotAccessibilityService.kt, ScreenTreeReader.kt, GestureDriver.kt, PaymentStop.kt.
// All Meta/Muse cloud and relay networking intentionally excluded.

package dev.aiorchestra.mobile.automation

import android.accessibilityservice.AccessibilityService
import android.accessibilityservice.GestureDescription
import android.graphics.Path
import android.graphics.Rect
import android.os.Bundle
import android.os.SystemClock
import android.view.accessibility.AccessibilityEvent
import android.view.accessibility.AccessibilityNodeInfo
import android.view.accessibility.AccessibilityWindowInfo
import java.util.concurrent.atomic.AtomicBoolean

data class RedactedScreenNode(
    val text: String,
    val bounds: Rect,
    val editable: Boolean,
    val focused: Boolean,
    val passwordRedacted: Boolean,
    val packageName: String?
)

data class RedactedScreenSnapshot(
    val foregroundPackage: String?,
    val nodes: List<RedactedScreenNode>,
    val keyboardVisible: Boolean
)

/**
 * Fail-closed Android AccessibilityService for Orchestra Mobile.
 *
 * - Immediately halts automation if a payment, authenticator, password manager,
 *   or Android permission controller window enters the foreground.
 * - Requires [DeviceAutomationGuard.evaluate] authorization before reading
 *   screen content and before every tap, swipe, or text entry action.
 * - Redacts password nodes and ignores IME windows (never reads soft keyboards).
 */
class OrchestraAccessibilityService : AccessibilityService() {

    @Volatile
    var lastEventUptimeMs: Long = 0L
        private set

    override fun onServiceConnected() {
        super.onServiceConnected()
        current = this
        lastEventUptimeMs = SystemClock.uptimeMillis()
    }

    override fun onAccessibilityEvent(event: AccessibilityEvent?) {
        lastEventUptimeMs = SystemClock.uptimeMillis()
        val pkg = event?.packageName?.toString() ?: return
        if (DeviceAutomationGuard.isSensitivePackage(pkg)) {
            // Immediate fail-closed cancellation on sensitive window transition
            activeCancellation.set(true)
        }
    }

    override fun onInterrupt() {
        activeCancellation.set(true)
    }

    override fun onUnbind(intent: android.content.Intent?): Boolean {
        if (current === this) current = null
        activeCancellation.set(true)
        return super.onUnbind(intent)
    }

    override fun onDestroy() {
        if (current === this) current = null
        activeCancellation.set(true)
        super.onDestroy()
    }

    fun readScreenTreeAuthorized(
        requestId: String,
        state: DeviceAutomationState
    ): Pair<DeviceActionDecision, RedactedScreenSnapshot?> {
        val fgPkg = rootInActiveWindow?.packageName?.toString().orEmpty()
        val decision = DeviceAutomationGuard.evaluate(
            req = DeviceActionRequest(
                requestId = requestId,
                kind = DeviceActionKind.READ_SCREEN_TREE,
                targetPackage = fgPkg,
                requiresRemoteTelemetry = false
            ),
            state = state.copy(foregroundPackage = fgPkg.ifBlank { null }),
            cancelled = activeCancellation
        )
        if (!decision.allowed) return decision to null

        val nodes = mutableListOf<RedactedScreenNode>()
        val covering = mutableListOf<Rect>()
        var keyboardVisible = false
        val orderedWindows = windows.sortedByDescending { it.layer }
        for (window in orderedWindows) {
            when (window.type) {
                AccessibilityWindowInfo.TYPE_INPUT_METHOD -> {
                    keyboardVisible = true
                    covering += Rect().also(window::getBoundsInScreen)
                    continue
                }
                AccessibilityWindowInfo.TYPE_ACCESSIBILITY_OVERLAY -> continue
            }
            val bounds = Rect().also(window::getBoundsInScreen)
            val root = window.root ?: continue
            val pkg = root.packageName?.toString()
            if (pkg != null && DeviceAutomationGuard.isSensitivePackage(pkg)) {
                covering += bounds
                continue
            }
            val budget = intArrayOf(MAX_NODES)
            collectNodes(root, bounds, covering.toList(), pkg, nodes, budget)
            covering += bounds
        }
        return decision to RedactedScreenSnapshot(
            foregroundPackage = fgPkg.ifBlank { null },
            nodes = nodes,
            keyboardVisible = keyboardVisible
        )
    }

    fun performTapAuthorized(
        requestId: String,
        targetPackage: String,
        targetLabel: String,
        xPx: Float,
        yPx: Float,
        state: DeviceAutomationState
    ): DeviceActionDecision {
        val fgPkg = rootInActiveWindow?.packageName?.toString()
        val decision = DeviceAutomationGuard.evaluate(
            req = DeviceActionRequest(
                requestId = requestId,
                kind = DeviceActionKind.TAP,
                targetPackage = targetPackage,
                targetLabel = targetLabel
            ),
            state = state.copy(foregroundPackage = fgPkg),
            cancelled = activeCancellation
        )
        if (!decision.allowed) return decision

        val path = Path().apply { moveTo(xPx, yPx) }
        val gesture = GestureDescription.Builder()
            .addStroke(GestureDescription.StrokeDescription(path, 0L, TAP_DURATION_MS))
            .build()
        dispatchGesture(gesture, null, null)
        return decision
    }

    fun setFocusedTextAuthorized(
        requestId: String,
        targetPackage: String,
        targetLabel: String,
        text: String,
        state: DeviceAutomationState
    ): DeviceActionDecision {
        val root = rootInActiveWindow
        val fgPkg = root?.packageName?.toString()
        val focused = root?.findFocus(AccessibilityNodeInfo.FOCUS_INPUT)
        val isPassword = focused?.isPassword == true
        val decision = DeviceAutomationGuard.evaluate(
            req = DeviceActionRequest(
                requestId = requestId,
                kind = DeviceActionKind.TEXT_ENTRY,
                targetPackage = targetPackage,
                targetLabel = targetLabel,
                containsPasswordField = isPassword
            ),
            state = state.copy(foregroundPackage = fgPkg),
            cancelled = activeCancellation
        )
        if (!decision.allowed || focused == null) return decision

        val args = Bundle().apply {
            putCharSequence(AccessibilityNodeInfo.ACTION_ARGUMENT_SET_TEXT_CHARSEQUENCE, text)
        }
        focused.performAction(AccessibilityNodeInfo.ACTION_SET_TEXT, args)
        return decision
    }

    private fun collectNodes(
        node: AccessibilityNodeInfo,
        windowBounds: Rect,
        above: List<Rect>,
        pkg: String?,
        out: MutableList<RedactedScreenNode>,
        budget: IntArray
    ) {
        if (budget[0]-- <= 0) return
        if (node.isVisibleToUser) {
            val isPassword = node.isPassword
            val rawText = if (isPassword) {
                PASSWORD_REDACTED
            } else {
                node.text?.toString()?.takeIf { it.isNotBlank() }
                    ?: node.contentDescription?.toString().orEmpty()
            }
            if (rawText.isNotBlank()) {
                val rect = Rect().also(node::getBoundsInScreen)
                if (rect.intersect(windowBounds) && above.none { it.contains(rect.centerX(), rect.centerY()) }) {
                    out += RedactedScreenNode(
                        text = rawText,
                        bounds = rect,
                        editable = node.isEditable,
                        focused = node.isFocused,
                        passwordRedacted = isPassword,
                        packageName = pkg
                    )
                }
            }
        }
        for (i in 0 until node.childCount) {
            val child = node.getChild(i) ?: continue
            collectNodes(child, windowBounds, above, pkg, out, budget)
        }
    }

    companion object {
        private const val MAX_NODES = 4_000
        private const val TAP_DURATION_MS = 60L
        private const val PASSWORD_REDACTED = "[PASSWORD_REDACTED]"

        @Volatile
        var current: OrchestraAccessibilityService? = null
            private set

        val activeCancellation = AtomicBoolean(false)

        fun cancelActiveAutomation() {
            activeCancellation.set(true)
        }

        fun resetCancellationForNewTask() {
            activeCancellation.set(false)
        }
    }
}
