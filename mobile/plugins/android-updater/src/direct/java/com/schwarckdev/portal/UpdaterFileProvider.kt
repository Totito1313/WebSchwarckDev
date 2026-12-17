package com.schwarckdev.portal

import androidx.core.content.FileProvider

/** Subclase dedicada para evitar colisión de `<provider>` con expo-sharing / expo-image-picker. */
class UpdaterFileProvider : FileProvider()
