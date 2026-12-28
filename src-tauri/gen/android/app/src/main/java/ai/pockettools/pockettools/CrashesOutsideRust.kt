package ai.pockettools.pockettools

import android.app.ActivityManager
import android.app.ApplicationExitInfo
import android.content.Context
import android.os.Build
import android.util.Log
import java.io.File

/**
 * What closes the app without a Rust panic, kept for the interface to offer to send:
 * `crash_outside_rust.rs` reads these files.
 */
object CrashesOutsideRust {
  private const val LOOKED_UNTIL = "looked-until"

  fun keepNextUncaughtException(context: Context) {
    val stack = File(folder(context), "exception.txt")
    val next = Thread.getDefaultUncaughtExceptionHandler()
    Thread.setDefaultUncaughtExceptionHandler { thread, exception ->
      runCatching { stack.writeText(Log.getStackTraceString(exception)) }
      next?.uncaughtException(thread, exception)
    }
  }

  fun keepLastNativeCrash(context: Context) {
    if (Build.VERSION.SDK_INT < Build.VERSION_CODES.R) return
    val preferences = context.getSharedPreferences("crashes-outside-rust", Context.MODE_PRIVATE)
    // The report names the version that runs now, so an older one's crash would pass for its own.
    val updatedAt = context.packageManager.getPackageInfo(context.packageName, 0).lastUpdateTime
    val since = maxOf(preferences.getLong(LOOKED_UNTIL, 0), updatedAt)
    val crash = context.getSystemService(ActivityManager::class.java)
      .getHistoricalProcessExitReasons(null, 0, 0)
      .filter { it.processName == context.packageName && it.timestamp > since }
      .filter { it.reason == ApplicationExitInfo.REASON_CRASH_NATIVE }
      .maxByOrNull { it.timestamp } ?: return
    // Android gives none before version 12.
    val tombstone = crash.traceInputStream?.use { it.readBytes() } ?: ByteArray(0)
    File(folder(context), "tombstone.pb").writeBytes(tombstone)
    preferences.edit().putLong(LOOKED_UNTIL, crash.timestamp).apply()
  }

  private fun folder(context: Context) =
    File(context.applicationInfo.dataDir, "crashes-outside-rust").apply { mkdirs() }
}
