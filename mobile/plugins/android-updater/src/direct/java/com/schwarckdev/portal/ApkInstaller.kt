package com.schwarckdev.portal

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.SystemClock
import android.provider.Settings
import androidx.core.content.FileProvider
import com.facebook.react.bridge.Arguments
import com.facebook.react.bridge.Promise
import java.io.BufferedInputStream
import java.io.File
import java.io.FileOutputStream
import java.net.HttpURLConnection
import java.net.URL
import java.security.MessageDigest
import java.util.concurrent.Executors
import java.util.concurrent.atomic.AtomicBoolean

/**
 * Descarga segura (solo HTTPS, con verificación opcional SHA-256 y cabecera ZIP)
 * e instalación vía FileProvider para la variante `direct` (APK).
 */
object ApkInstaller {
  private const val MAX_REDIRECTS = 6
  private const val MAX_APK_BYTES = 500L * 1024L * 1024L
  private const val MIME_APK = "application/vnd.android.package-archive"
  private const val UPDATES_DIR = "updates"
  private const val APK_NAME = "schwarck-portal-update.apk"
  private const val PART_NAME = "schwarck-portal-update.apk.part"

  private val executor = Executors.newSingleThreadExecutor()
  private val cancelled = AtomicBoolean(false)
  private val busy = AtomicBoolean(false)

  private fun updatesDir(context: Context): File = File(context.cacheDir, UPDATES_DIR).apply {
    if (!exists()) mkdirs()
  }

  private fun apkFile(context: Context): File = File(updatesDir(context), APK_NAME)
  private fun partFile(context: Context): File = File(updatesDir(context), PART_NAME)

  fun canInstall(context: Context): Boolean {
    if (!BuildConfig.SELF_UPDATE_ENABLED) return false
    return Build.VERSION.SDK_INT < Build.VERSION_CODES.O ||
      context.packageManager.canRequestPackageInstalls()
  }

  fun openPermissionSettings(context: Context) {
    if (!BuildConfig.SELF_UPDATE_ENABLED) return
    val intent = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
      Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES).apply {
        data = Uri.parse("package:${context.packageName}")
      }
    } else {
      Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS).apply {
        data = Uri.parse("package:${context.packageName}")
      }
    }
    intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
    try {
      context.startActivity(intent)
    } catch (_: Exception) {
      val fallback = Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS).apply {
        data = Uri.parse("package:${context.packageName}")
        addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
      }
      context.startActivity(fallback)
    }
  }

  fun cancel() {
    cancelled.set(true)
  }

  fun clearCache(context: Context) {
    try {
      partFile(context).delete()
      apkFile(context).delete()
    } catch (_: Exception) {
    }
  }

  fun downloadAndInstall(
    context: Context,
    rawUrl: String,
    expectedSha256: String?,
    onProgress: (Long, Long, String) -> Unit,
    promise: Promise
  ) {
    if (!BuildConfig.SELF_UPDATE_ENABLED) {
      promise.reject("DISABLED", "Las actualizaciones internas están desactivadas en esta edición.")
      return
    }
    val trimmed = rawUrl.trim()
    if (!trimmed.startsWith("https://")) {
      promise.reject("INVALID_URL", "El enlace de descarga debe usar HTTPS.")
      return
    }
    if (!busy.compareAndSet(false, true)) {
      promise.reject("BUSY", "Ya hay una descarga en curso.")
      return
    }
    cancelled.set(false)
    val appCtx = context.applicationContext
    val expectedHash = expectedSha256?.trim()?.lowercase()?.takeIf { it.length == 64 }

    executor.execute {
      val part = partFile(appCtx)
      val target = apkFile(appCtx)
      try {
        part.delete()
        target.delete()
        onProgress(0L, -1L, "downloading")

        val conn = openHttpsConnection(trimmed)
        try {
          val total = conn.contentLengthLong
          if (total > MAX_APK_BYTES) {
            throw IllegalStateException("El archivo supera el tamaño máximo permitido.")
          }
          val digest = MessageDigest.getInstance("SHA-256")
          val header = ByteArray(4)
          var headerRead = 0
          var received = 0L
          var lastEmit = 0L
          var lastPct = -1

          BufferedInputStream(conn.inputStream, 32 * 1024).use { input ->
            FileOutputStream(part).use { output ->
              val buf = ByteArray(32 * 1024)
              while (true) {
                if (cancelled.get()) {
                  throw InterruptedException("Descarga cancelada.")
                }
                val n = input.read(buf)
                if (n <= 0) break
                if (headerRead < 4) {
                  val take = minOf(4 - headerRead, n)
                  System.arraycopy(buf, 0, header, headerRead, take)
                  headerRead += take
                }
                received += n
                if (received > MAX_APK_BYTES) {
                  throw IllegalStateException("El archivo supera el tamaño máximo permitido.")
                }
                digest.update(buf, 0, n)
                output.write(buf, 0, n)

                val now = SystemClock.elapsedRealtime()
                val pct = if (total > 0L) ((received * 100L) / total).toInt() else -1
                if (now - lastEmit >= 120L || (pct >= 0 && pct >= lastPct + 2) || (total > 0L && received >= total)) {
                  lastEmit = now
                  lastPct = pct
                  onProgress(received, total, "downloading")
                }
              }
              output.flush()
            }
          }

          onProgress(received, if (total > 0L) total else received, "verifying")

          // Validar firma ZIP/APK (PK\x03\x04)
          if (received < 1024L || headerRead < 4 ||
            header[0] != 0x50.toByte() || header[1] != 0x4B.toByte() ||
            header[2] != 0x03.toByte() || header[3] != 0x04.toByte()
          ) {
            throw IllegalStateException("El archivo descargado no es un APK válido.")
          }

          val actualHash = digest.digest().joinToString("") { "%02x".format(it) }
          if (expectedHash != null && actualHash != expectedHash) {
            throw SecurityException("La verificación de integridad (SHA-256) no coincide.")
          }

          if (!part.renameTo(target)) {
            part.copyTo(target, overwrite = true)
            part.delete()
          }

          val result = Arguments.createMap().apply {
            putString("sha256", actualHash)
            putDouble("size", target.length().toDouble())
          }
          if (!canInstall(appCtx)) {
            result.putString("status", "needs_permission")
            promise.resolve(result)
          } else {
            launchInstaller(appCtx, target)
            result.putString("status", "installing")
            promise.resolve(result)
          }
        } finally {
          conn.disconnect()
        }
      } catch (_: InterruptedException) {
        part.delete()
        promise.reject("CANCELLED", "Descarga cancelada.")
      } catch (e: Exception) {
        part.delete()
        target.delete()
        promise.reject("DOWNLOAD_ERROR", e.message ?: "No se pudo descargar la actualización.", e)
      } finally {
        busy.set(false)
      }
    }
  }

  private fun openHttpsConnection(initialUrl: String): HttpURLConnection {
    var current = initialUrl
    for (hop in 0..MAX_REDIRECTS) {
      val parsed = URL(current)
      if (!parsed.protocol.equals("https", ignoreCase = true)) {
        throw SecurityException("Se bloqueó una redirección fuera de HTTPS.")
      }
      val conn = (parsed.openConnection() as HttpURLConnection).apply {
        instanceFollowRedirects = false
        connectTimeout = 20_000
        readTimeout = 60_000
        requestMethod = "GET"
        setRequestProperty("Accept", "$MIME_APK, application/octet-stream, */*")
        setRequestProperty("User-Agent", "SchwarckPortal/${BuildConfig.VERSION_NAME}")
      }
      val code = conn.responseCode
      if (code in listOf(301, 302, 303, 307, 308)) {
        val loc = conn.getHeaderField("Location")
        conn.disconnect()
        if (loc.isNullOrBlank()) {
          throw IllegalStateException("Redirección incompleta al descargar el APK.")
        }
        current = URL(parsed, loc).toString()
        continue
      }
      if (code != HttpURLConnection.HTTP_OK) {
        conn.disconnect()
        throw IllegalStateException("El servidor respondió HTTP $code al descargar el APK.")
      }
      return conn
    }
    throw IllegalStateException("Demasiadas redirecciones al descargar el APK.")
  }

  fun installDownloaded(context: Context, promise: Promise) {
    if (!BuildConfig.SELF_UPDATE_ENABLED) {
      promise.reject("DISABLED", "Las actualizaciones internas están desactivadas en esta edición.")
      return
    }
    val file = apkFile(context.applicationContext)
    if (!file.exists() || file.length() < 1024L) {
      promise.reject("NO_FILE", "No hay una actualización descargada lista para instalar.")
      return
    }
    if (!canInstall(context.applicationContext)) {
      val map = Arguments.createMap().apply { putString("status", "needs_permission") }
      promise.resolve(map)
      return
    }
    try {
      launchInstaller(context.applicationContext, file)
      val map = Arguments.createMap().apply { putString("status", "installing") }
      promise.resolve(map)
    } catch (e: Exception) {
      promise.reject("INSTALL_ERROR", e.message ?: "No se pudo abrir el instalador.", e)
    }
  }

  private fun launchInstaller(context: Context, file: File) {
    val authority = "${context.packageName}.updater.fileprovider"
    val uri = FileProvider.getUriForFile(context, authority, file)
    val intent = Intent(Intent.ACTION_VIEW).apply {
      setDataAndType(uri, MIME_APK)
      addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
      addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
    }
    context.startActivity(intent)
  }
}
