package com.schwarckdev.portal

import android.content.pm.PackageManager
import android.os.Build
import com.facebook.react.bridge.Arguments
import com.facebook.react.bridge.Promise
import com.facebook.react.bridge.ReactApplicationContext
import com.facebook.react.bridge.ReactContextBaseJavaModule
import com.facebook.react.bridge.ReactMethod
import com.facebook.react.modules.core.DeviceEventManagerModule

/**
 * Puente nativo mínimo para autoactualización en instalaciones directas (APK).
 * La implementación real vive en `src/direct/java/.../ApkInstaller.kt`; la variante
 * `play` (AAB) compila un stub vacío sin permiso REQUEST_INSTALL_PACKAGES ni bytecode
 * de instalación de APK.
 */
class AppUpdaterModule(reactContext: ReactApplicationContext) :
  ReactContextBaseJavaModule(reactContext) {

  override fun getName(): String = NAME

  private fun emitProgress(received: Long, total: Long, stage: String) {
    val ctx = reactApplicationContext
    if (!ctx.hasActiveReactInstance()) return
    val map = Arguments.createMap().apply {
      putDouble("received", received.toDouble())
      putDouble("total", total.toDouble())
      putDouble(
        "progress",
        if (total > 0L) (received.toDouble() / total.toDouble()).coerceIn(0.0, 1.0) else -1.0
      )
      putString("stage", stage)
    }
    ctx
      .getJSModule(DeviceEventManagerModule.RCTDeviceEventEmitter::class.java)
      .emit("AppUpdaterProgress", map)
  }

  @ReactMethod
  fun getAppInfo(promise: Promise) {
    try {
      val ctx = reactApplicationContext
      val pm = ctx.packageManager
      val pkgInfo = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
        pm.getPackageInfo(ctx.packageName, PackageManager.PackageInfoFlags.of(0))
      } else {
        @Suppress("DEPRECATION")
        pm.getPackageInfo(ctx.packageName, 0)
      }
      val versionCode = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
        pkgInfo.longVersionCode
      } else {
        @Suppress("DEPRECATION")
        pkgInfo.versionCode.toLong()
      }
      val map = Arguments.createMap().apply {
        putString("versionName", pkgInfo.versionName ?: BuildConfig.VERSION_NAME)
        putDouble("versionCode", versionCode.toDouble())
        putString("distChannel", BuildConfig.DIST_CHANNEL)
        putBoolean("selfUpdateEnabled", BuildConfig.SELF_UPDATE_ENABLED)
        putString("packageName", ctx.packageName)
      }
      promise.resolve(map)
    } catch (e: Exception) {
      promise.reject("APP_INFO_ERROR", e.message ?: "No se pudo leer la versión.", e)
    }
  }

  @ReactMethod
  fun canRequestPackageInstalls(promise: Promise) {
    try {
      promise.resolve(ApkInstaller.canInstall(reactApplicationContext))
    } catch (e: Exception) {
      promise.resolve(false)
    }
  }

  @ReactMethod
  fun openInstallPermissionSettings(promise: Promise) {
    try {
      ApkInstaller.openPermissionSettings(reactApplicationContext)
      promise.resolve(true)
    } catch (e: Exception) {
      promise.reject("SETTINGS_ERROR", e.message ?: "No se pudieron abrir los ajustes.", e)
    }
  }

  @ReactMethod
  fun downloadAndInstall(url: String, sha256: String?, promise: Promise) {
    ApkInstaller.downloadAndInstall(
      reactApplicationContext,
      url,
      sha256,
      { received, total, stage -> emitProgress(received, total, stage) },
      promise
    )
  }

  @ReactMethod
  fun installDownloaded(promise: Promise) {
    ApkInstaller.installDownloaded(reactApplicationContext, promise)
  }

  @ReactMethod
  fun cancelDownload() {
    ApkInstaller.cancel()
  }

  @ReactMethod
  fun clearCache() {
    ApkInstaller.clearCache(reactApplicationContext)
  }

  @ReactMethod
  fun addListener(eventName: String) {
    // Requerido por NativeEventEmitter en React Native.
  }

  @ReactMethod
  fun removeListeners(count: Double) {
    // Requerido por NativeEventEmitter en React Native.
  }

  companion object {
    const val NAME = "AppUpdater"
  }
}
