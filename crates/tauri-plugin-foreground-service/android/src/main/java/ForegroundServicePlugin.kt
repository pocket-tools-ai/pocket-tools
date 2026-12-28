package ai.pockettools.foregroundservice

import android.app.Activity
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.Plugin

@InvokeArg
class ForegroundNotification {
  lateinit var title: String
  lateinit var channelName: String
  lateinit var icon: String
}

@TauriPlugin
class ForegroundServicePlugin(private val activity: Activity) : Plugin(activity) {
  @Command
  fun start(invoke: Invoke) {
    val notification = invoke.parseArgs(ForegroundNotification::class.java)
    try {
      ForegroundService.start(activity, notification)
      invoke.resolve()
    } catch (error: IllegalStateException) {
      invoke.reject("the app is not on screen: ${error.message}")
    }
  }

  @Command
  fun stop(invoke: Invoke) {
    ForegroundService.stop(activity)
    invoke.resolve()
  }
}
