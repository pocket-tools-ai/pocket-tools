package ai.pockettools.installreferrer

import android.app.Activity
import android.os.RemoteException
import app.tauri.annotation.Command
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import com.android.installreferrer.api.InstallReferrerClient
import com.android.installreferrer.api.InstallReferrerClient.InstallReferrerResponse
import com.android.installreferrer.api.InstallReferrerStateListener
import java.io.File
import java.io.IOException

@TauriPlugin
class InstallReferrerPlugin(private val activity: Activity) : Plugin(activity) {
  // Outside backups: restored with the rest, it would hide the link that the
  // app was installed from this time.
  private val handledMark: File
    get() = File(activity.noBackupFilesDir, "install-referrer-handled")

  @Command
  fun pending(invoke: Invoke) {
    if (handledMark.exists()) return invoke.resolve(JSObject())
    val store = InstallReferrerClient.newBuilder(activity).build()
    try {
      store.startConnection(AnswerOnceConnected(store, invoke))
    } catch (error: SecurityException) {
      invoke.reject("the store may not be asked: ${error.message}")
    }
  }

  @Command
  fun markAsHandled(invoke: Invoke) {
    try {
      handledMark.createNewFile()
      invoke.resolve()
    } catch (error: IOException) {
      invoke.reject("it could not be marked as handled: ${error.message}")
    }
  }
}

private class AnswerOnceConnected(
  private val store: InstallReferrerClient,
  private val invoke: Invoke,
) : InstallReferrerStateListener {
  private var isAnswered = false

  override fun onInstallReferrerSetupFinished(responseCode: Int) {
    if (isAnswered) return
    isAnswered = true
    when (responseCode) {
      InstallReferrerResponse.OK -> answerWithReferrer()
      // A phone without the Play Store, or with one that knows of none.
      InstallReferrerResponse.FEATURE_NOT_SUPPORTED -> invoke.resolve(JSObject())
      else -> invoke.reject("the store did not answer: code $responseCode")
    }
    store.endConnection()
  }

  override fun onInstallReferrerServiceDisconnected() {
    if (isAnswered) return
    isAnswered = true
    invoke.reject("the store went away before it answered")
  }

  private fun answerWithReferrer() {
    try {
      val answer = JSObject()
      answer.put("referrer", store.installReferrer.installReferrer)
      invoke.resolve(answer)
    } catch (error: RemoteException) {
      invoke.reject("the store did not say: ${error.message}")
    }
  }
}
