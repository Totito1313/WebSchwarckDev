package com.schwarckdev.portal

import com.facebook.react.BaseReactPackage
import com.facebook.react.bridge.NativeModule
import com.facebook.react.bridge.ReactApplicationContext
import com.facebook.react.module.model.ReactModuleInfo
import com.facebook.react.module.model.ReactModuleInfoProvider

class AppUpdaterPackage : BaseReactPackage() {
  override fun getModule(name: String, reactContext: ReactApplicationContext): NativeModule? =
    if (name == AppUpdaterModule.NAME) AppUpdaterModule(reactContext) else null

  override fun getReactModuleInfoProvider(): ReactModuleInfoProvider = ReactModuleInfoProvider {
    mapOf(
      AppUpdaterModule.NAME to ReactModuleInfo(
        AppUpdaterModule.NAME,
        AppUpdaterModule::class.java.name,
        false,
        false,
        false,
        false
      )
    )
  }
}
