package com.schwarckdev.portal

import android.content.ClipData
import android.content.Intent
import android.net.Uri
import androidx.core.content.FileProvider
import com.facebook.react.bridge.Promise
import com.facebook.react.bridge.ReactApplicationContext
import com.facebook.react.bridge.ReactContextBaseJavaModule
import com.facebook.react.bridge.ReactMethod
import com.facebook.react.bridge.ReadableArray
import java.io.File

/**
 * Comparte varias imágenes a la vez, con su texto (expo-sharing solo admite una y sin texto).
 * Los archivos viven en la caché de la app y salen por el proveedor de expo-sharing, que
 * da permiso de lectura solo a la app elegida.
 */
class CompartirModule(context: ReactApplicationContext) : ReactContextBaseJavaModule(context) {
  override fun getName() = NAME

  @ReactMethod
  fun shareImages(files: ReadableArray, text: String?, title: String?, promise: Promise) {
    try {
      val context = reactApplicationContext
      val authority = "${context.packageName}.SharingFileProvider"
      val uris = ArrayList<Uri>()
      for (i in 0 until files.size()) {
        val path = Uri.parse(files.getString(i)).path ?: continue
        uris.add(FileProvider.getUriForFile(context, authority, File(path)))
      }
      if (uris.isEmpty()) {
        promise.reject("sin-archivos", "No hay imágenes para compartir.")
        return
      }
      val intent = Intent(if (uris.size == 1) Intent.ACTION_SEND else Intent.ACTION_SEND_MULTIPLE).apply {
        type = "image/*"
        if (uris.size == 1) putExtra(Intent.EXTRA_STREAM, uris[0])
        else putParcelableArrayListExtra(Intent.EXTRA_STREAM, uris)
        if (!text.isNullOrBlank()) putExtra(Intent.EXTRA_TEXT, text)
        // El permiso de lectura viaja con los datos, también a través del selector.
        clipData = ClipData.newRawUri(null, uris[0]).apply {
          for (i in 1 until uris.size) addItem(ClipData.Item(uris[i]))
        }
        addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
      }
      val chooser = Intent.createChooser(intent, title).apply {
        addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_ACTIVITY_NEW_TASK)
      }
      context.startActivity(chooser)
      promise.resolve(null)
    } catch (e: Exception) {
      promise.reject("compartir", e.message ?: "No se pudo compartir.", e)
    }
  }

  companion object {
    const val NAME = "Compartir"
  }
}
