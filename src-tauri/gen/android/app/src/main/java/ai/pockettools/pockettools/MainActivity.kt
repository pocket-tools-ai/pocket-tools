package ai.pockettools.pockettools

import android.content.Intent
import android.os.Bundle
import android.util.Log
import androidx.activity.enableEdgeToEdge

class MainActivity : TauriActivity() {
  override fun onCreate(savedInstanceState: Bundle?) {
    enableEdgeToEdge()
    // The app must start whatever goes wrong here.
    runCatching {
      CrashesOutsideRust.keepNextUncaughtException(applicationContext)
      CrashesOutsideRust.keepLastNativeCrash(applicationContext)
    }.onFailure { Log.w("CrashesOutsideRust", "Could not look for a crash", it) }
    super.onCreate(savedInstanceState)
  }

  override fun onNewIntent(intent: Intent) {
    // Tauri tells only the plugins loaded by now. When a link starts the app again after Android
    // ended it, none is: they read the activity's intent as they load, which would be the old one.
    setIntent(intent)
    super.onNewIntent(intent)
  }
}
