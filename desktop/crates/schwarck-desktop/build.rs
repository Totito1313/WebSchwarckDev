//! Mete en el `.exe` el icono del estudio y el nombre de la app.
//!
//! Windows enseña el icono en el archivo y en los accesos directos, y GPUI carga el icono número 1
//! del propio `.exe` para la ventana, la barra de tareas y Alt+Tab. El nombre («Schwarck») es el que
//! sale en el Administrador de tareas y al anclar la app. El icono se hace con
//! `desktop/scripts/make-icon.ps1` a partir del de la app del teléfono.

use std::{env, fs, path::PathBuf};

fn main() {
    let dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let ico = dir.join("resources").join("schwarck.ico");
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed={}", ico.display());
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let version = env::var("CARGO_PKG_VERSION").unwrap_or_default();
    let mut parts: Vec<u16> = version.split('.').map(|p| p.parse().unwrap_or(0)).collect();
    parts.resize(4, 0);
    let numbers = parts.iter().map(|n| n.to_string()).collect::<Vec<_>>().join(",");
    // En un texto de un `.rc` la barra invertida escapa: la ruta va con las barras dobladas.
    let ico_path = ico.display().to_string().replace('\\', "\\\\");
    let rc = format!(
        r#"1 ICON "{ico_path}"

1 VERSIONINFO
FILEVERSION {numbers}
PRODUCTVERSION {numbers}
FILEOS 0x40004
FILETYPE 0x1
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "0C0A04B0"
    BEGIN
      VALUE "CompanyName", "Schwarck"
      VALUE "FileDescription", "Schwarck"
      VALUE "ProductName", "Schwarck"
      VALUE "FileVersion", "{version}"
      VALUE "ProductVersion", "{version}"
      VALUE "InternalName", "schwarck-desktop"
      VALUE "OriginalFilename", "Schwarck-Desktop.exe"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x0C0A, 1200
  END
END
"#
    );
    let out = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR")).join("schwarck.rc");
    fs::write(&out, rc).expect("no se pudo escribir schwarck.rc");
    // Sin icono no se sigue: GPUI ya necesita el mismo compilador de recursos para su manifiesto.
    embed_resource::compile(&out, embed_resource::NONE).manifest_required().expect("no se pudo meter el icono en el .exe");
}
