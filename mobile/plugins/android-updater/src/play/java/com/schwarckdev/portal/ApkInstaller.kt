package com.schwarckdev.portal

import android.content.Context
import com.facebook.react.bridge.Promise

/**
 * Stub de la variante `play` (AAB para Google Play).
 * No contiene referencias a instalación de APK, FileProvider ni orígenes desconocidos.
 */
object ApkInstaller {
  fun canInstall(context: Context): Boolean = false
  fun openPermissionSettings(context: Context) {}
  fun cancel() {}
  fun clearCache(context: Context) {}

  fun downloadAndInstall(
    context: Context,
    rawUrl: String,
    expectedSha256: String?,
    onProgress: (Long, Long, String) -> Unit,
    promise: Promise
  ) {
    promise.reject("DISABLED", "Las actualizaciones se gestionan desde Google Play.")
  }

  fun installDownloaded(context: Context, promise: Promise) {
    promise.reject("DISABLED", "Las actualizaciones se gestionan desde Google Play.")
  }
}
