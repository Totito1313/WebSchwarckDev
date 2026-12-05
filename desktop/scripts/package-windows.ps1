# Empaquetado nativo Windows (0 % Chromium) para Schwarck Desktop.
# Compila `--release` y publica `Schwarck-Desktop.exe` listo para ejecutar en el Escritorio.

$ErrorActionPreference = "Stop"
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"

$desktopDir = Resolve-Path (Join-Path $PSScriptRoot "..")
Push-Location $desktopDir
try {
    cargo test -p schwarck-core -p schwarck-pdf -p schwarck-ui
    if ($LASTEXITCODE -ne 0) { throw "Tests de schwarck-core / schwarck-pdf / schwarck-ui fallaron" }

    cargo build -p schwarck-desktop --release
    if ($LASTEXITCODE -ne 0) { throw "Compilación release de schwarck-desktop falló" }

    $src = Join-Path $desktopDir "target\release\schwarck-desktop.exe"
    $dest = Join-Path $env:USERPROFILE "OneDrive\Desktop\Schwarck-Desktop.exe"
    if (-not (Test-Path (Split-Path $dest))) {
        $dest = Join-Path $env:USERPROFILE "Desktop\Schwarck-Desktop.exe"
    }

    Copy-Item $src $dest -Force
    $fi = Get-Item $dest
    Write-Output "Empaquetado OK: $($fi.FullName) ($([math]::Round($fi.Length / 1MB, 2)) MB)"
} finally {
    Pop-Location
}
