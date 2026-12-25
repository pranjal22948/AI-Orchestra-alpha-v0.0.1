package dev.aiorchestra.mobile

import android.content.Context
import android.content.Intent
import android.os.Bundle
import android.service.voice.VoiceInteractionService
import android.service.voice.VoiceInteractionSession
import android.service.voice.VoiceInteractionSessionService

/**
 * Documented Android VoiceInteractionService (Project Omega Priority 2).
 * Allows the user to explicitly choose AI Orchestra as their digital assistant
 * in Android Settings -> Default Apps -> Digital assistant app.
 * Never silently replaces the existing assistant or bypasses the lock screen.
 */
class OrchestraVoiceInteractionService : VoiceInteractionService() {
    override fun onReady() {
        super.onReady()
    }
}

class OrchestraVoiceInteractionSessionService : VoiceInteractionSessionService() {
    override fun onNewSession(args: Bundle?): VoiceInteractionSession {
        return OrchestraVoiceInteractionSession(this)
    }
}

private class OrchestraVoiceInteractionSession(
    private val ctx: Context
) : VoiceInteractionSession(ctx) {
    override fun onShow(args: Bundle?, showFlags: Int) {
        super.onShow(args, showFlags)
        // Open Orchestra's voice-first Jarvis screen safely inside standard Activity lifecycle.
        val launch = Intent(ctx, MainActivity::class.java).apply {
            addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_SINGLE_TOP)
            putExtra("orchestra_open_voice", true)
        }
        runCatching { ctx.startActivity(launch) }
        hide()
    }
}
