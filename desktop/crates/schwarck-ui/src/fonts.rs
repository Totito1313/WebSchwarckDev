//! Las fuentes de la web, incrustadas en el ejecutable (licencia SIL Open Font License 1.1, ver
//! `assets/fonts/OFL-*.txt`): Inter (variable, normal e itálica) para todo el texto, como
//! `--font-sans` de `theme.css`, y Anton para las cifras `.sw-figure` (`--font-display`).

use gpui::App;
use std::borrow::Cow;

/// La letra de toda la interfaz (`--font-sans`).
pub const UI_FONT: &str = "Inter";

/// Los archivos de las fuentes, tal como se publican en `github.com/google/fonts`.
pub fn font_data() -> Vec<Cow<'static, [u8]>> {
    vec![
        Cow::Borrowed(include_bytes!("../assets/fonts/Inter[opsz,wght].ttf").as_slice()),
        Cow::Borrowed(include_bytes!("../assets/fonts/Inter-Italic[opsz,wght].ttf").as_slice()),
        Cow::Borrowed(include_bytes!("../assets/fonts/Anton-Regular.ttf").as_slice()),
    ]
}

/// Da de alta las fuentes en el sistema de texto de la app (antes de abrir la ventana).
pub fn load_fonts(cx: &App) {
    if let Err(e) = cx.text_system().add_fonts(font_data()) {
        tracing_warn(&format!("No se pudieron cargar las fuentes: {e}"));
    }
}

fn tracing_warn(msg: &str) {
    eprintln!("{msg}");
}
