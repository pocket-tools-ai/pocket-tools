package ai.pockettools.foregroundservice

import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.Build
import android.os.IBinder
import android.util.Log
import androidx.core.app.NotificationChannelCompat
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import androidx.core.app.ServiceCompat

class ForegroundService : Service() {
  override fun onBind(intent: Intent?): IBinder? = null

  override fun onStartCommand(intent: Intent, flags: Int, startId: Int): Int {
    val type =
      if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q)
        ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC
      else 0
    try {
      ServiceCompat.startForeground(this, NOTIFICATION_ID, notificationFrom(intent), type)
    } catch (error: IllegalStateException) {
      Log.w("ForegroundService", "Android refused to keep the app running", error)
      stopSelf()
    }
    return START_NOT_STICKY
  }

  override fun onTimeout(startId: Int, fgsType: Int) = stopSelf()

  private fun notificationFrom(intent: Intent) =
    NotificationCompat.Builder(this, CHANNEL_ID)
      .setContentTitle(intent.getStringExtra(TITLE))
      .setSmallIcon(resources.getIdentifier(intent.getStringExtra(ICON), "drawable", packageName))
      .setContentIntent(
        PendingIntent.getActivity(
          this,
          0,
          packageManager.getLaunchIntentForPackage(packageName),
          PendingIntent.FLAG_IMMUTABLE,
        )
      )
      .setProgress(0, 0, true)
      .setOngoing(true)
      .build()

  companion object {
    private const val CHANNEL_ID = "foreground_service"
    private const val NOTIFICATION_ID = 0x666773
    private const val TITLE = "title"
    private const val ICON = "icon"

    fun start(context: Context, notification: ForegroundNotification) {
      NotificationManagerCompat.from(context)
        .createNotificationChannel(
          NotificationChannelCompat.Builder(CHANNEL_ID, NotificationManagerCompat.IMPORTANCE_LOW)
            .setName(notification.channelName)
            .build()
        )
      // Not startForegroundService: Android ends the app if the service is stopped before it shows
      // its notification, as when the work is over at once.
      context.startService(
        Intent(context, ForegroundService::class.java)
          .putExtra(TITLE, notification.title)
          .putExtra(ICON, notification.icon)
      )
    }

    fun stop(context: Context) {
      context.stopService(Intent(context, ForegroundService::class.java))
    }
  }
}
