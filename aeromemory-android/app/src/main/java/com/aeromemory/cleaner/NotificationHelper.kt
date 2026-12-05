package com.aeromemory.cleaner

import android.Manifest
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import androidx.core.content.ContextCompat
import java.util.Locale

object NotificationHelper {
    private const val CHANNEL_ID = "aeromemory_clean"
    private const val NOTIFICATION_ID = 1001

    private fun ensureChannel(context: Context) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            val channel = NotificationChannel(
                CHANNEL_ID,
                "Memory Optimization",
                NotificationManager.IMPORTANCE_DEFAULT
            ).apply {
                description = "Shows how much RAM was freed after optimization"
            }
            val manager = context.getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
            manager.createNotificationChannel(channel)
        }
    }

    fun showCleanResult(
        context: Context,
        freedMb: Long,
        killedApps: Int,
        availMb: Long,
        usedPercent: Int,
        source: String?
    ) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            val granted = ContextCompat.checkSelfPermission(
                context,
                Manifest.permission.POST_NOTIFICATIONS
            ) == PackageManager.PERMISSION_GRANTED
            if (!granted) return
        }

        ensureChannel(context)

        val title = if (source != null) {
            "AeroMemory ($source)"
        } else {
            "AeroMemory — Optimization Complete"
        }

        val freedStr = if (freedMb >= 1024) String.format(Locale.US, "%.1f GB", freedMb / 1024.0) else "$freedMb MB"
        val availStr = if (availMb >= 1024) String.format(Locale.US, "%.1f GB", availMb / 1024.0) else "$availMb MB"

        val body = if (freedMb > 0) {
            "Reclaimed $freedStr ($killedApps background apps trimmed) • $availStr free ($usedPercent% used)"
        } else {
            "Trimmed $killedApps background apps • $availStr free ($usedPercent% used)"
        }

        val intent = Intent(context, MainActivity::class.java).apply {
            flags = Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP
        }
        val pendingIntent = PendingIntent.getActivity(
            context,
            0,
            intent,
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
        )

        val notification = NotificationCompat.Builder(context, CHANNEL_ID)
            .setSmallIcon(R.mipmap.ic_launcher)
            .setContentTitle(title)
            .setContentText(body)
            .setStyle(NotificationCompat.BigTextStyle().bigText(body))
            .setContentIntent(pendingIntent)
            .setAutoCancel(true)
            .build()

        NotificationManagerCompat.from(context).notify(NOTIFICATION_ID, notification)
    }
}
