package ai.pockettools.installreferrer

import android.content.ComponentName
import android.content.IntentFilter
import android.content.pm.ApplicationInfo
import android.content.pm.PackageInfo
import android.os.Binder
import android.os.Bundle
import android.os.IInterface
import android.os.Parcel
import android.os.Parcelable
import android.os.RemoteException
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf

private const val PLAY_STORE = "com.android.vending"
private const val SERVICE_INTERFACE =
  "com.google.android.finsky.externalreferrer.IGetInstallReferrerService"
private const val BIND_ACTION = "com.google.android.finsky.BIND_GET_INSTALL_REFERRER_SERVICE"
private const val FIRST_VERSION_WITH_REFERRERS = 80837300

/** Answers as the real one does, so that Google's own library is what asks. */
class PretendPlayStore(private val referrer: String) : Binder() {
  val packagesAskedFor = mutableListOf<String?>()
  var failsToAnswer = false

  private val service =
    ComponentName(
      PLAY_STORE,
      "com.google.android.finsky.externalreferrer.GetInstallReferrerService",
    )

  fun install(version: Int = FIRST_VERSION_WITH_REFERRERS) {
    val phone = RuntimeEnvironment.getApplication()
    val packages = shadowOf(phone.packageManager)
    packages.installPackage(
      PackageInfo().apply {
        packageName = PLAY_STORE
        @Suppress("DEPRECATION")
        versionCode = version
        applicationInfo = ApplicationInfo().apply { packageName = PLAY_STORE }
      }
    )
    packages.addServiceIfNotPresent(service)
    packages.addIntentFilterForService(service, IntentFilter(BIND_ACTION))
    shadowOf(phone).setComponentNameAndServiceForBindService(service, this)
  }

  fun refuseConnections() {
    shadowOf(RuntimeEnvironment.getApplication()).declareComponentUnbindable(service)
  }

  // It is another app's: asked for one of this app's own, it has none.
  override fun queryLocalInterface(descriptor: String): IInterface? = null

  override fun onTransact(code: Int, asked: Parcel, answer: Parcel?, flags: Int): Boolean {
    if (code != FIRST_CALL_TRANSACTION) return super.onTransact(code, asked, answer, flags)
    if (failsToAnswer) throw RemoteException("it closed")
    asked.enforceInterface(SERVICE_INTERFACE)
    val request = if (asked.readInt() == 0) null else Bundle.CREATOR.createFromParcel(asked)
    packagesAskedFor += request?.getString("package_name")
    answer!!.writeNoException()
    answer.writeInt(1)
    Bundle()
      .apply { putString("install_referrer", referrer) }
      .writeToParcel(answer, Parcelable.PARCELABLE_WRITE_RETURN_VALUE)
    return true
  }
}
