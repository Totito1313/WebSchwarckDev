//! Fase 0 (Regla 7 de `desktop/PLAN_UX_COMPONENTES.md`):
//! Cuenta `div(`, `px(` y colores manuales (`rgb(` / `rgba(` / `hsla(`) y altos fijos `.h(px(`
//! en el código de producción de `schwarck-desktop/src/*.rs`, y falla si cualquiera sube respecto
//! a la línea base guardada. A medida que avanzan las fases 1–8 estos topes solo bajan.

use std::fs;
use std::path::Path;

// Topes actuales en código de producción de `schwarck-desktop/src/*.rs`
// (se actualizan hacia abajo al cerrar cada fase).
const MAX_DIV_CALLS: usize = 2694;
const MAX_PX_CALLS: usize = 2026;
const MAX_RAW_COLORS: usize = 0;
const MAX_FIXED_HEIGHTS: usize = 75;

#[derive(Default)]
struct FileMetrics {
    name: String,
    divs: usize,
    pxs: usize,
    colors: usize,
    fixed_h: usize,
    shortcuts: Vec<(usize, String)>,
    underline_tabs: Vec<(usize, String)>,
    hand_made: Vec<(usize, String)>,
}

/// Quita bloques `#[cfg(test)]` (desde esa línea hasta el final si el módulo de pruebas está al
/// pie del archivo, que es el convenio de todos los archivos de `schwarck-desktop`) y comentarios
/// de línea `//`, para medir solo el código de UI real.
fn strip_tests_and_comments(src: &str) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    let mut in_test_mod = false;
    let mut brace_depth: i32 = 0;
    let mut awaiting_test_brace = false;

    for (idx, raw) in src.lines().enumerate() {
        let trimmed = raw.trim();
        if !in_test_mod && trimmed.starts_with("#[cfg(test)]") {
            awaiting_test_brace = true;
            continue;
        }
        if awaiting_test_brace {
            let opens = trimmed.matches('{').count() as i32;
            let closes = trimmed.matches('}').count() as i32;
            if opens > 0 {
                in_test_mod = true;
                awaiting_test_brace = false;
                brace_depth = opens - closes;
                if brace_depth <= 0 {
                    in_test_mod = false;
                }
            }
            continue;
        }
        if in_test_mod {
            let opens = trimmed.matches('{').count() as i32;
            let closes = trimmed.matches('}').count() as i32;
            brace_depth += opens - closes;
            if brace_depth <= 0 {
                in_test_mod = false;
            }
            continue;
        }

        // Quitar comentarios de línea respetando cadenas básicas.
        let code = strip_line_comment(raw);
        if !code.trim().is_empty() {
            out.push((idx + 1, code));
        }
    }
    out
}

fn strip_line_comment(line: &str) -> String {
    let bytes = line.as_bytes();
    let mut in_str = false;
    let mut esc = false;
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if in_str {
            if esc {
                esc = false;
            } else if b == b'\\' {
                esc = true;
            } else if b == b'"' {
                in_str = false;
            }
            i += 1;
            continue;
        }
        if b == b'"' {
            in_str = true;
            i += 1;
            continue;
        }
        if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
            return line[..i].to_string();
        }
        i += 1;
    }
    line.to_string()
}

fn count_ident_call(line: &str, needle: &str) -> usize {
    let bytes = line.as_bytes();
    let nlen = needle.len();
    let mut count = 0;
    let mut pos = 0;
    while let Some(found) = line[pos..].find(needle) {
        let start = pos + found;
        let prev_ok = start == 0 || {
            let prev = bytes[start - 1];
            !(prev.is_ascii_alphanumeric() || prev == b'_')
        };
        if prev_ok {
            count += 1;
        }
        pos = start + nlen;
    }
    count
}

/// La galería y los adaptadores son los únicos que tocan `SplitButton` directamente (y la barra de
/// navegación, cuyo menú es el panel «Crear»). Las pestañas a mano quedan para las zonas de la barra
/// (`main.rs`) y el selector de moneda con sus banderas (`negocio_view.rs`).
fn name_allows(file: &str, piece: &str) -> bool {
    match piece {
        "SplitButton::new(" => !matches!(file, "catalog_view.rs" | "shared.rs" | "main.rs"),
        "sliding_tabs(" => !matches!(file, "main.rs" | "negocio_view.rs"),
        _ => true,
    }
}

fn scan_desktop_src() -> Vec<FileMetrics> {
    let src_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut entries: Vec<_> = fs::read_dir(&src_dir)
        .expect("no se pudo leer schwarck-desktop/src")
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("rs"))
        .collect();
    entries.sort();

    let mut all = Vec::new();
    for path in entries {
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        let raw = fs::read_to_string(&path).expect("no se pudo leer archivo fuente");
        let lines = strip_tests_and_comments(&raw);
        let mut m = FileMetrics { name, ..Default::default() };
        for (line_no, code) in &lines {
            m.divs += count_ident_call(code, "div(");
            m.pxs += count_ident_call(code, "px(");
            m.colors += count_ident_call(code, "rgb(")
                + count_ident_call(code, "rgba(")
                + count_ident_call(code, "hsla(");
            m.fixed_h += code.matches(".h(px(").count();

            // Regla 6: sin atajos de teclado en la interfaz.
            for forbidden in ["Alt+1", "Ctrl+", "tip_kbd(", "kbd("] {
                if code.contains(forbidden) {
                    m.shortcuts.push((*line_no, code.trim().to_string()));
                }
            }
            // Regla fija (#41): todas las pestañas usan el estilo de píldora, nunca subrayado.
            if code.contains("TabsVariant::Underline") {
                m.underline_tabs.push((*line_no, code.trim().to_string()));
            }
            // Piezas que solo se dibujan en `schwarck-ui`: el botón con flecha (`shared::split_menu`)
            // y las barras repartidas (`SegmentBar`). A mano pierden las esquinas.
            for forbidden in ["split_button_shell(", "SplitButton::new(", ".flex().rounded_full().overflow_hidden()", "sliding_tabs("] {
                if code.contains(forbidden) && name_allows(&m.name, forbidden) {
                    m.hand_made.push((*line_no, code.trim().to_string()));
                }
            }
            // Una medida que existe como token (`Space`, `Radius`, `TextStyle`, `ControlSize`) se
            // escribe con él. La hoja de un documento es papel y tiene su propia escala.
            if m.name != "doc_sheet.rs" {
                for side in ["gap", "p", "px", "py", "pt", "pb"] {
                    for value in ["4.0", "8.0", "12.0", "16.0", "24.0", "32.0"] {
                        if code.contains(&format!(".{side}(px({value}))")) {
                            m.hand_made.push((*line_no, code.trim().to_string()));
                        }
                    }
                }
                for r in ["6.0", "7.0", "8.0", "9.0", "10.0", "11.0", "12.0", "14.0", "16.0", "18.0", "20.0", "22.0", "24.0"] {
                    if code.contains(&format!(".rounded(px({r}))")) {
                        m.hand_made.push((*line_no, code.trim().to_string()));
                    }
                }
                for ts in ["10.0", "11.0", "12.0", "14.0"] {
                    if code.contains(&format!(".text_size(px({ts}))")) {
                        m.hand_made.push((*line_no, code.trim().to_string()));
                    }
                }
                for ch in ["32.0", "36.0"] {
                    if code.contains(&format!(".h(px({ch}))")) {
                        m.hand_made.push((*line_no, code.trim().to_string()));
                    }
                }
            }
        }
        all.push(m);
    }
    all
}

#[test]
fn desktop_ui_metrics_do_not_regress() {
    let files = scan_desktop_src();
    let total_divs: usize = files.iter().map(|f| f.divs).sum();
    let total_pxs: usize = files.iter().map(|f| f.pxs).sum();
    let total_colors: usize = files.iter().map(|f| f.colors).sum();
    let total_fixed_h: usize = files.iter().map(|f| f.fixed_h).sum();

    println!(
        "schwarck-desktop UI metrics: div()={total_divs} (max {MAX_DIV_CALLS}), px()={total_pxs} (max {MAX_PX_CALLS}), colors={total_colors} (max {MAX_RAW_COLORS}), .h(px())={total_fixed_h} (max {MAX_FIXED_HEIGHTS})"
    );

    assert!(
        total_divs <= MAX_DIV_CALLS,
        "Subió el número de `div()` sueltos en schwarck-desktop: {total_divs} > {MAX_DIV_CALLS}. Usa un componente de `schwarck-ui`."
    );
    assert!(
        total_pxs <= MAX_PX_CALLS,
        "Subió el número de `px(` a mano en schwarck-desktop: {total_pxs} > {MAX_PX_CALLS}. Usa tokens (`Space`, `Radius`, `ControlSize`)."
    );
    assert!(
        total_colors <= MAX_RAW_COLORS,
        "Subió el número de colores manuales (`rgb`/`rgba`/`hsla`) en schwarck-desktop: {total_colors} > {MAX_RAW_COLORS}. Usa `Palette` y `Tone`."
    );
    assert!(
        total_fixed_h <= MAX_FIXED_HEIGHTS,
        "Subió el número de altos fijos `.h(px(..))` en schwarck-desktop: {total_fixed_h} > {MAX_FIXED_HEIGHTS}. Usa `fill_height()` o `ScrollArea`."
    );
}

#[test]
fn shared_pieces_are_not_redrawn_by_hand() {
    let found: Vec<String> = scan_desktop_src().into_iter().flat_map(|f| f.hand_made.into_iter().map(move |(n, s)| format!("{}:{n}: {s}", f.name)).collect::<Vec<_>>()).collect();
    assert!(found.is_empty(), "Estas piezas ya existen en `schwarck-ui` y se están dibujando a mano:\n{}", found.join("\n"));
}

#[test]
fn desktop_has_no_keyboard_shortcuts_in_ui() {
    let files = scan_desktop_src();
    let mut found = Vec::new();
    for f in files {
        for (line_no, snippet) in f.shortcuts {
            found.push(format!("{}:{}: {}", f.name, line_no, snippet));
        }
    }
    assert!(
        found.is_empty(),
        "Se encontraron referencias a atajos de teclado en schwarck-desktop (Regla 6):\n{}",
        found.join("\n")
    );
}

#[test]
fn desktop_uses_only_pill_tabs() {
    let files = scan_desktop_src();
    let mut found = Vec::new();
    for f in files {
        for (line_no, snippet) in f.underline_tabs {
            found.push(format!("{}:{}: {}", f.name, line_no, snippet));
        }
    }
    assert!(
        found.is_empty(),
        "Se encontraron pestañas subrayadas en schwarck-desktop (todas deben usar píldora):\n{}",
        found.join("\n")
    );
}
