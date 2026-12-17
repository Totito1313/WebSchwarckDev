package com.schwarckdev.portal

import com.facebook.react.BaseReactPackage
import com.facebook.react.bridge.NativeModule
import com.facebook.react.bridge.ReactApplicationContext
import com.facebook.react.module.model.ReactModuleInfo
import com.facebook.react.module.model.ReactModuleInfoProvider

/** Los módulos nativos propios de la app: el actualizador del APK y el de compartir. */
class AppUpdaterPackage : BaseReactPackage() {
  override fun getModule(name: String, reactContext: ReactApplicationContext): NativeModule? = when (name) {
    AppUpdaterModule.NAME -> AppUpdaterModule(reactContext)
    CompartirModule.NAME -> CompartirModule(reactContext)
    else -> null
  }

  override fun getReactModuleInfoProvider(): ReactModuleInfoProvider = ReactModuleInfoProvider {
    listOf(AppUpdaterModule.NAME to AppUpdaterModule::class.java, CompartirModule.NAME to CompartirModule::class.java)
      .associate { (name, type) -> name to ReactModuleInfo(name, type.name, false, false, false, false) }
  }
}
