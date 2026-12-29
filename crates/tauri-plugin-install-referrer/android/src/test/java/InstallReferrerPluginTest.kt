package ai.pockettools.installreferrer

import android.app.Activity
import android.os.Looper
import app.tauri.annotation.Command
import app.tauri.plugin.Invoke
import com.fasterxml.jackson.databind.ObjectMapper
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config

private const val RESOLVED = 1L
private const val REJECTED = 2L
private const val REFERRER = "tool=abc_-123&route=%2Fitem%2Fpa+%26+oli%2F"

private sealed interface Answer

private data class Resolved(val referrer: String?) : Answer

private data class Rejected(val why: String) : Answer

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [24, 34])
class InstallReferrerPluginTest {
  private val playStore = PretendPlayStore(REFERRER)

  @Test
  fun `it gives what the store link carried, as it was`() {
    playStore.install()
    assertEquals(Resolved(REFERRER), ask("pending"))
  }

  @Test
  fun `it asks for this app's own`() {
    playStore.install()
    ask("pending")
    assertEquals(
      listOf<String?>(RuntimeEnvironment.getApplication().packageName),
      playStore.packagesAskedFor,
    )
  }

  @Test
  fun `it gives it again each time the app starts, until it is handled`() {
    playStore.install()
    assertEquals(Resolved(REFERRER), ask("pending"))
    assertEquals(Resolved(REFERRER), ask("pending"))
    ask("markAsHandled")
    assertEquals(Resolved(null), ask("pending"))
    assertEquals("handled, the store is asked no more", 2, playStore.packagesAskedFor.size)
  }

  @Test
  fun `marking it as handled twice is no error`() {
    assertEquals(Resolved(null), ask("markAsHandled"))
    assertEquals(Resolved(null), ask("markAsHandled"))
  }

  @Test
  fun `that it was handled is only where backups do not reach`() {
    val phone = RuntimeEnvironment.getApplication()
    val before = phone.dataDir.walk().filter { it.isFile }.toSet()
    ask("markAsHandled")
    val written = phone.dataDir.walk().filter { it.isFile }.toSet() - before
    assertTrue("it is not kept anywhere", written.isNotEmpty())
    assertEquals(emptyList<Any>(), written.filterNot { it.startsWith(phone.noBackupFilesDir) })
  }

  @Test
  fun `on a phone without the Play Store there is none`() {
    assertEquals(Resolved(null), ask("pending"))
  }

  @Test
  fun `a Play Store too old to know has none`() {
    playStore.install(version = 80000000)
    assertEquals(Resolved(null), ask("pending"))
  }

  @Test
  fun `a store that can't be reached now is an error`() {
    playStore.install()
    playStore.refuseConnections()
    assertTrue(ask("pending") is Rejected)
  }

  @Test
  fun `a store that fails as it answers is an error, and is asked again later`() {
    playStore.install()
    playStore.failsToAnswer = true
    assertEquals(Rejected("the store did not say: it closed"), ask("pending"))
    playStore.failsToAnswer = false
    assertEquals(Resolved(REFERRER), ask("pending"))
  }

  @Test
  fun `it leaves no connection to the store open`() {
    val phone = shadowOf(RuntimeEnvironment.getApplication())
    playStore.install()
    ask("pending")
    playStore.failsToAnswer = true
    ask("pending")
    assertEquals(emptyList<Any>(), phone.boundServiceConnections)
  }

  /** By the name the Rust side calls, in a plugin as new as after a start of the app. */
  private fun ask(command: String): Answer {
    val activity = Robolectric.buildActivity(Activity::class.java).setup().get()
    val plugin = InstallReferrerPlugin(activity)
    val answers = mutableListOf<Answer>()
    val invoke =
      Invoke(
        1,
        command,
        RESOLVED,
        REJECTED,
        { answeredBy, data -> answers += answerIn(answeredBy, data) },
        "{}",
        ObjectMapper(),
      )
    plugin.javaClass.methods
      .single { it.name == command && it.isAnnotationPresent(Command::class.java) }
      .invoke(plugin, invoke)
    shadowOf(Looper.getMainLooper()).idle()
    return answers.single()
  }

  private fun answerIn(answeredBy: Long, data: String): Answer {
    val said = if (data == "null") JSONObject() else JSONObject(data)
    return if (answeredBy == RESOLVED) Resolved(said.opt("referrer") as String?)
    else Rejected(said.getString("message"))
  }
}
