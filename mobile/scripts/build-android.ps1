param(
  [ValidateSet('apk', 'aab', 'both')]
  [string]$Target = 'both',
  [string]$Archs = 'arm64-v8a,armeabi-v7a',
  [string]$OutDir = "$env:USERPROFILE\OneDrive\Desktop"
)

$ErrorActionPreference = 'Stop'
$mobileRoot = Split-Path -Parent $PSScriptRoot
$androidDir = Join-Path $mobileRoot 'android'
$appJson = Get-Content (Join-Path $mobileRoot 'app.json') -Raw | ConvertFrom-Json
$ver = $appJson.expo.version
$code = $appJson.expo.android.versionCode

if (-not (Test-Path $OutDir)) { New-Item -ItemType Directory -Force -Path $OutDir | Out-Null }

function Sync-UpdaterTemplates {
  $tpl = Join-Path $mobileRoot 'plugins\android-updater\src'
  if (Test-Path $tpl) {
    Copy-Item -Recurse -Force "$tpl\*" (Join-Path $androidDir 'app\src')
  }
}

Sync-UpdaterTemplates
node (Join-Path $mobileRoot 'plugins\firebase-valores.js')
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
Push-Location $androidDir
try {
  if ($Target -in @('apk', 'both')) {
    Write-Host "`n=== Compilando APK directo (con autoactualizacion) v$ver ($code) ===" -ForegroundColor Cyan
    .\gradlew.bat :app:assembleRelease -PschwarckDist=direct "-PreactNativeArchitectures=$Archs"
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    $srcApk = Join-Path $androidDir 'app\build\outputs\apk\release\app-release.apk'
    $dstApk = Join-Path $OutDir "Schwarck-Portal-v$ver-direct.apk"
    Copy-Item -Force $srcApk $dstApk
    $hash = (Get-FileHash $dstApk -Algorithm SHA256).Hash.ToLower()
    $bytes = (Get-Item $dstApk).Length
    Write-Host "APK listo: $dstApk" -ForegroundColor Green
    Write-Host "  sizeBytes: $bytes ($([math]::Round($bytes/1MB, 2)) MB)"
    Write-Host "  sha256:    $hash"
  }

  if ($Target -in @('aab', 'both')) {
    Write-Host "`n=== Compilando AAB Google Play (sin REQUEST_INSTALL_PACKAGES) v$ver ($code) ===" -ForegroundColor Cyan
    .\gradlew.bat :app:bundleRelease -PschwarckDist=play "-PreactNativeArchitectures=$Archs"
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    $srcAab = Join-Path $androidDir 'app\build\outputs\bundle\release\app-release.aab'
    $dstAab = Join-Path $OutDir "Schwarck-Portal-v$ver-play.aab"
    Copy-Item -Force $srcAab $dstAab
    $hash = (Get-FileHash $dstAab -Algorithm SHA256).Hash.ToLower()
    $bytes = (Get-Item $dstAab).Length
    Write-Host "AAB listo: $dstAab" -ForegroundColor Green
    Write-Host "  sizeBytes: $bytes ($([math]::Round($bytes/1MB, 2)) MB)"
    Write-Host "  sha256:    $hash"
  }
} finally {
  Pop-Location
}
