package dev.aiorchestra.mobile

import android.app.PendingIntent
import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.Context
import android.content.Intent
import android.widget.RemoteViews

/**
 * Native Android home-screen widget (zero extra Glance dependency).
 * Provides one-tap launch into AI Orchestra JARVIS voice screen or Chat.
 */
class OrchestraWidgetProvider : AppWidgetProvider() {
    override fun onUpdate(context: Context, appWidgetManager: AppWidgetManager, appWidgetIds: IntArray) {
        for (id in appWidgetIds) {
            val views = RemoteViews(context.packageName, R.layout.orchestra_widget)
            val voiceIntent = Intent(context, MainActivity::class.java).apply {
                putExtra("orchestra_open_voice", true)
                flags = Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_SINGLE_TOP
            }
            val voicePending = PendingIntent.getActivity(
                context, 1001, voiceIntent,
                PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
            )
            views.setOnClickPendingIntent(R.id.widget_root, voicePending)
            views.setOnClickPendingIntent(R.id.widget_talk_btn, voicePending)
            appWidgetManager.updateAppWidget(id, views)
        }
    }
}
