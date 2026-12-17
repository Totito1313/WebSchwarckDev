// Expo Config Plugin: preserva el módulo nativo AppUpdater y la separación direct/play
// cada vez que se ejecute `npx expo prebuild --platform android`.
// - Variante `direct` (APK): incluye REQUEST_INSTALL_PACKAGES, UpdaterFileProvider y descargador HTTPS.
// - Variante `play` (AAB): omite REQUEST_INSTALL_PACKAGES (tools:node="remove") y compila un stub vacío.

const fs = require("node:fs");
const path = require("node:path");
const {
  withAppBuildGradle,
  withDangerousMod,
  withMainApplication,
} = require("expo/config-plugins");

function copyRecursive(src, dst) {
  if (!fs.existsSync(src)) return;
  const stat = fs.statSync(src);
  if (stat.isDirectory()) {
    fs.mkdirSync(dst, { recursive: true });
    for (const entry of fs.readdirSync(src)) {
      copyRecursive(path.join(src, entry), path.join(dst, entry));
    }
  } else {
    fs.mkdirSync(path.dirname(dst), { recursive: true });
    fs.copyFileSync(src, dst);
  }
}

module.exports = function withAppUpdater(config) {
  config = withDangerousMod(config, [
    "android",
    async (mod) => {
      const root = mod.modRequest.projectRoot;
      const templates = path.join(root, "plugins", "android-updater");
      const appDir = path.join(mod.modRequest.platformProjectRoot, "app");
      copyRecursive(path.join(templates, "src"), path.join(appDir, "src"));

      const proguard = path.join(appDir, "proguard-rules.pro");
      if (fs.existsSync(proguard)) {
        let content = fs.readFileSync(proguard, "utf8");
        if (!content.includes("com.schwarckdev.portal.AppUpdater**")) {
          content +=
            "\n# Schwarck in-app APK updater (variant-split direct/play)\n" +
            "-keep class com.schwarckdev.portal.AppUpdater** { *; }\n" +
            "-keep class com.schwarckdev.portal.ApkInstaller** { *; }\n" +
            "-keep class com.schwarckdev.portal.UpdaterFileProvider { *; }\n";
          fs.writeFileSync(proguard, content, "utf8");
        }
      }
      return mod;
    },
  ]);

  config = withMainApplication(config, (mod) => {
    if (!mod.modResults.contents.includes("add(AppUpdaterPackage())")) {
      mod.modResults.contents = mod.modResults.contents.replace(
        "// add(MyReactNativePackage())",
        "// add(MyReactNativePackage())\n          add(AppUpdaterPackage())",
      );
    }
    return mod;
  });

  config = withAppBuildGradle(config, (mod) => {
    let g = mod.modResults.contents;
    if (!g.includes("schwarckDist")) {
      g = g.replace(
        'apply plugin: "com.facebook.react"',
        'apply plugin: "com.facebook.react"\n\n' +
          "def distChannel = (findProperty('schwarckDist') ?: System.getenv('SCHWARCK_DIST') ?: 'direct').toString().trim().toLowerCase()\n" +
          "if (!(distChannel in ['direct', 'play'])) {\n" +
          "    throw new GradleException(\"schwarckDist debe ser 'direct' o 'play' (recibido: '\" + distChannel + \"').\")\n" +
          "}\n" +
          "def selfUpdateEnabled = (distChannel == 'direct')",
      );
    }
    if (!g.includes("SELF_UPDATE_ENABLED")) {
      g = g.replace(
        /versionName\s+"[^"]+"/,
        (m) =>
          `${m}\n        buildConfigField "boolean", "SELF_UPDATE_ENABLED", "\${selfUpdateEnabled}"\n        buildConfigField "String", "DIST_CHANNEL", "\\"\${distChannel}\\""`,
      );
    }
    if (!g.includes('java.srcDir("src/${distChannel}/java")')) {
      g = g.replace(
        "signingConfigs {",
        "sourceSets {\n" +
          "        main {\n" +
          '            java.srcDir("src/${distChannel}/java")\n' +
          '            if (file("src/${distChannel}/res").exists()) {\n' +
          '                res.srcDir("src/${distChannel}/res")\n' +
          "            }\n" +
          "        }\n" +
          "        debug {\n" +
          '            manifest.srcFile("src/${distChannel}/AndroidManifest.xml")\n' +
          "        }\n" +
          "        release {\n" +
          '            manifest.srcFile("src/${distChannel}/AndroidManifest.xml")\n' +
          "        }\n" +
          "    }\n" +
          "    signingConfigs {",
      );
    }
    mod.modResults.contents = g;
    return mod;
  });

  return config;
};
