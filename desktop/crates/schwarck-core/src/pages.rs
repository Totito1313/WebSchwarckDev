//! Páginas: las reglas de `negocio-paginas.js`, `negocio-enlaces.js` y `Paginas.jsx`.
//!
//! Una página tiene icono, portada y bloques (texto, títulos, listas, pendientes, citas, destacados,
//! código, separadores, imágenes, enlaces y subpáginas), puede colgar de otra y enlazarse a un
//! cliente o a un proyecto. Dentro del texto, la clave de una tarea (CF-12), el número de un
//! documento (FAC-2026-0001) o `[[otra página]]` se leen como enlaces.
//!
//! Los bloques se guardan como el JSON de la web (`{ id, kind, text, checked, … }`) para no perder
//! nada de lo que añada la web. Los iconos de página y de destacado son emojis en los datos (como
//! en la web); aquí se escriben con su código para que el código fuente no lleve emojis.

use crate::editor::uid;
use crate::models::{Page, Task, locale_cmp_es};
use crate::work::Work;
use serde_json::{Value, json};
use std::cmp::Ordering;

/// `KINDS`: tipo, nombre, texto de ayuda dentro del bloque y lo que se ve en el buscador «/».
pub const KINDS: [(&str, &str, &str, &str); 28] = [
    ("p", "Texto", "Escribe, o pulsa «/» para elegir un bloque", "Párrafo"),
    ("h1", "Título", "Título", "#"),
    ("h2", "Subtítulo", "Subtítulo", "##"),
    ("h3", "Encabezado", "Encabezado", "###"),
    ("bullet", "Lista", "Elemento", "-"),
    ("number", "Lista numerada", "Elemento", "1."),
    ("todo", "Pendiente", "Por hacer", "[]"),
    ("quote", "Cita", "Cita", ">"),
    ("callout", "Destacado", "Algo que no se debe pasar por alto", "Con su icono"),
    ("code", "Código", "Código", "```"),
    ("divider", "Separador", "", "---"),
    ("image", "Imagen", "Pie de foto (opcional)", "Sube una foto o captura"),
    ("link", "Enlace", "", "A una tarea, página o documento"),
    ("subpage", "Subpágina", "", "Una página dentro de esta"),
    ("toggle", "Desplegable", "Título del desplegable", "Se abre y se cierra"),
    ("table", "Tabla", "", "Filas y columnas"),
    ("bookmark", "Enlace web", "", "Una dirección con su título"),
    ("video", "Vídeo", "Pie del vídeo (opcional)", "YouTube, Vimeo o Loom"),
    ("file", "PDF", "", "Un documento adjunto"),
    ("toc", "Índice", "", "Los títulos de esta página"),
    // Bloques visuales estructurados (paridad con el editor de propuestas y documentos).
    ("numbers", "Cifras clave", "", "KPIs y métricas destacadas en tarjetas"),
    ("gallery", "Galería", "", "Cuadrícula de imágenes con pie"),
    ("goals", "Objetivos", "", "Metas claras con descripción"),
    ("scope", "Alcance", "", "Entregables y qué incluye"),
    ("timeline", "Calendario", "", "Fases e hitos en línea temporal"),
    ("team", "Equipo", "", "Personas, roles y breve bio"),
    ("testimonials", "Testimonios", "", "Citas y opiniones de clientes"),
    ("work", "Trabajos", "", "Casos anteriores con imagen"),
];

/// Bloques visuales estructurados (comparten el mismo esquema JSON que `editor::block`).
pub const RICH_BLOCKS: [&str; 8] = ["numbers", "gallery", "goals", "scope", "timeline", "team", "testimonials", "work"];

pub fn is_rich(kind: &str) -> bool {
    RICH_BLOCKS.contains(&kind)
}

/// Extrae hasta `max_lines` líneas limpias de vista previa del contenido de una página.
pub fn page_preview_lines(page: &Page, max_lines: usize) -> Vec<String> {
    let mut out = Vec::new();
    for b in &page.blocks {
        if out.len() >= max_lines {
            break;
        }
        let kind = b_kind(b);
        let txt = b_text(b).trim();
        if !txt.is_empty() && !matches!(kind, "divider" | "toc") {
            let prefix = match kind {
                "todo" => if b_checked(b) { "✓ " } else { "○ " },
                "bullet" => "• ",
                _ => "",
            };
            let clean: String = txt.lines().next().unwrap_or("").trim().chars().take(90).collect();
            if !clean.is_empty() {
                out.push(format!("{prefix}{clean}"));
            }
            continue;
        }
        if is_rich(kind) {
            let t = b.get("title").and_then(Value::as_str).unwrap_or("").trim();
            let n = b.get("items").and_then(Value::as_array).map_or(0, Vec::len);
            let label = if t.is_empty() { kind_label(kind) } else { t };
            out.push(if n > 0 { format!("{label} ({n})") } else { label.to_string() });
        } else if kind == "table" {
            let rows = b.get("rows").and_then(Value::as_array).map_or(0, Vec::len);
            out.push(format!("Tabla · {rows} filas"));
        }
    }
    out
}

/// `TEXTUAL`: los bloques que se escriben (y se pueden convertir entre sí, `CONVERTIBLE`).
pub const TEXTUAL: [&str; 11] = ["p", "h1", "h2", "h3", "bullet", "number", "todo", "quote", "callout", "code", "toggle"];

/// `LISTS`: Intro sigue la lista; vacía, vuelve a texto.
pub const LISTS: [&str; 3] = ["bullet", "number", "todo"];

pub fn kind_label(kind: &str) -> &'static str {
    KINDS.iter().find(|k| k.0 == kind).map_or("Texto", |k| k.1)
}

pub fn kind_placeholder(kind: &str) -> &'static str {
    KINDS.iter().find(|k| k.0 == kind).map_or("", |k| k.2)
}

pub fn is_textual(kind: &str) -> bool {
    TEXTUAL.contains(&kind)
}

pub fn is_list(kind: &str) -> bool {
    LISTS.contains(&kind)
}

/// Los emojis que pone la web (página en blanco, plantillas y destacado), con su código.
pub const EMOJI_PAGE: &str = "\u{1F4C4}";
pub const EMOJI_CALLOUT: &str = "\u{1F4A1}";
const EMOJI_MEETING: &str = "\u{1F91D}";
const EMOJI_TARGET: &str = "\u{1F3AF}";
const EMOJI_BOOKS: &str = "\u{1F4DA}";
const EMOJI_ROCKET: &str = "\u{1F680}";
const EMOJI_MEGAPHONE: &str = "\u{1F4E3}";
const EMOJI_REPEAT: &str = "\u{1F501}";
const EMOJI_CALENDAR: &str = "\u{1F4C5}";

/* ── Bloques ───────────────────────────────────────────────────────────── */

/// `block(kind, text, extra)`: `{ id, kind, text, checked: false, …extra }`.
pub fn block(kind: &str, text: &str) -> Value {
    json!({ "id": uid(), "kind": kind, "text": text, "checked": false })
}

fn block_with(kind: &str, text: &str, key: &str, value: &str) -> Value {
    let mut b = block(kind, text);
    b[key] = json!(value);
    b
}

/// Lo que se lee de un bloque.
pub fn b_str<'a>(b: &'a Value, key: &str) -> &'a str {
    b.get(key).and_then(Value::as_str).unwrap_or("")
}

pub fn b_kind(b: &Value) -> &str {
    let k = b_str(b, "kind");
    if k.is_empty() { "p" } else { k }
}

pub fn b_text(b: &Value) -> &str {
    b_str(b, "text")
}

pub fn b_checked(b: &Value) -> bool {
    b.get("checked").and_then(Value::as_bool).unwrap_or(false)
}

/* ── Plantillas (`PAGE_TEMPLATES`) ─────────────────────────────────────── */

/// Clave, nombre, emoji y nota de cada plantilla, en el orden de la web.
pub const TEMPLATES: [(&str, &str, &str, &str); 7] = [
    ("blank", "En blanco", EMOJI_PAGE, "Una página vacía."),
    ("meeting", "Notas de reunión", EMOJI_MEETING, "Asistentes, temas, acuerdos y próximos pasos."),
    ("brief", "Brief de proyecto", EMOJI_TARGET, "Objetivos, público, alcance y fechas clave."),
    ("guide", "Guía o proceso", EMOJI_BOOKS, "Cómo se hace algo, paso a paso."),
    ("launch", "Checklist de lanzamiento", EMOJI_ROCKET, "Lo que hay que tener listo antes, durante y después."),
    ("content", "Idea de contenido", EMOJI_MEGAPHONE, "Gancho, guion y copy para una publicación."),
    ("retro", "Retrospectiva", EMOJI_REPEAT, "Qué salió bien, qué mejorar y qué cambiar."),
];

/// Los bloques con los que empieza cada plantilla.
pub fn template_blocks(key: &str) -> Vec<Value> {
    let b = block;
    match key {
        "meeting" => vec![
            block_with("callout", "Fecha, lugar y objetivo de la reunión.", "emoji", EMOJI_CALENDAR),
            b("h2", "Asistentes"),
            b("bullet", ""),
            b("h2", "Temas"),
            b("bullet", ""),
            b("h2", "Acuerdos"),
            b("todo", ""),
            b("h2", "Próximos pasos"),
            b("todo", "Crear las tareas: escribe su clave (CF-12) para enlazarlas"),
        ],
        "brief" => vec![
            block_with("callout", "En una frase: qué vamos a hacer y para quién.", "emoji", EMOJI_TARGET),
            b("h2", "Objetivos"),
            b("number", ""),
            b("h2", "Público"),
            b("p", ""),
            b("h2", "Qué incluye"),
            b("bullet", ""),
            b("h2", "Qué no incluye"),
            b("bullet", ""),
            b("h2", "Fechas clave"),
            b("bullet", ""),
            b("h2", "Enlaces"),
            b("p", "Tareas, documentos o páginas: escribe su clave, su número o [[su título]]."),
        ],
        "guide" => vec![
            b("p", "Para qué sirve esta guía y cuándo usarla."),
            b("h2", "Pasos"),
            b("number", ""),
            b("h2", "Herramientas"),
            b("bullet", ""),
            b("h2", "Preguntas frecuentes"),
            b("h3", ""),
            b("p", ""),
        ],
        "launch" => vec![
            b("h2", "Antes"),
            b("todo", "Textos y capturas listos"),
            b("todo", "Pruebas en teléfonos reales"),
            b("todo", "Ficha de la tienda revisada"),
            b("h2", "El día"),
            b("todo", "Publicar"),
            b("todo", "Anunciarlo en redes"),
            b("h2", "Después"),
            b("todo", "Responder reseñas y mensajes"),
            b("todo", "Medir resultados"),
        ],
        "content" => vec![
            block_with("callout", "Marca, formato y objetivo (atraer, enseñar, vender o cuidar a la comunidad).", "emoji", EMOJI_MEGAPHONE),
            b("h2", "Gancho"),
            b("p", ""),
            b("h2", "Guion"),
            b("number", ""),
            b("h2", "Copy"),
            b("p", ""),
            b("h2", "Llamada a la acción"),
            b("p", ""),
        ],
        "retro" => vec![
            b("h2", "Qué salió bien"),
            b("bullet", ""),
            b("h2", "Qué mejorar"),
            b("bullet", ""),
            b("h2", "Qué haremos distinto"),
            b("todo", ""),
        ],
        _ => Vec::new(),
    }
}

/// Dónde se crea una página: título, la página madre y su cliente o proyecto.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PageScope {
    pub title: String,
    pub parent_id: String,
    pub customer_id: String,
    pub project_id: String,
}

/// `createPage`: icono de la plantilla (salvo en blanco); el cliente y el proyecto se heredan de
/// la página madre; sin bloques, uno de texto. `order` es la hora de creación (`Date.now()`).
pub fn create_page(pages: &[Page], scope: &PageScope, template: &str, now_ms: i64) -> Page {
    let tpl = TEMPLATES.iter().find(|t| t.0 == template).unwrap_or(&TEMPLATES[0]);
    let parent = pages.iter().find(|p| !scope.parent_id.is_empty() && p.id == scope.parent_id);
    let inherit = |own: &str, from: Option<&str>| if own.is_empty() { from.unwrap_or("").to_string() } else { own.to_string() };
    let mut blocks = template_blocks(tpl.0);
    if blocks.is_empty() {
        blocks.push(block("p", ""));
    }
    Page {
        id: uid(),
        title: scope.title.clone(),
        icon: if tpl.0 == "blank" { String::new() } else { tpl.2.to_string() },
        cover: Value::Null,
        parent_id: scope.parent_id.clone(),
        customer_id: inherit(&scope.customer_id, parent.map(|p| p.customer_id.as_str())),
        project_id: inherit(&scope.project_id, parent.map(|p| p.project_id.as_str())),
        favorite: false,
        order: now_ms as f64,
        blocks,
        ..Default::default()
    }
}

/// «Duplicar»: copia con «(copia)», sin favorita, bloques con id nuevo y sin fechas.
pub fn duplicate_page(page: &Page, now_ms: i64) -> Page {
    let mut copy = page.clone();
    copy.id = uid();
    copy.title = format!("{} (copia)", page_title(page));
    copy.favorite = false;
    copy.order = now_ms as f64;
    copy.created_at.clear();
    copy.updated_at.clear();
    for b in &mut copy.blocks {
        b["id"] = json!(uid());
    }
    copy
}

/* ── El árbol ──────────────────────────────────────────────────────────── */

/// `pageTitle`.
pub fn page_title(p: &Page) -> String {
    let t = p.title.trim();
    if t.is_empty() { "Sin título".into() } else { t.to_string() }
}

/// `byOrder`: por su orden y, si empatan, por el título.
pub fn by_order(a: &Page, b: &Page) -> Ordering {
    a.order.partial_cmp(&b.order).unwrap_or(Ordering::Equal).then_with(|| locale_cmp_es(&page_title(a), &page_title(b)))
}

/// `byUpdated`: lo último editado primero.
pub fn by_updated(a: &Page, b: &Page) -> Ordering {
    b.updated_at.cmp(&a.updated_at)
}

pub fn find_page<'a>(pages: &'a [Page], id: &str) -> Option<&'a Page> {
    pages.iter().find(|p| !id.is_empty() && p.id == id)
}

/// `isRoot`: sin madre o con una madre que ya no existe.
pub fn is_root(p: &Page, pages: &[Page]) -> bool {
    find_page(pages, &p.parent_id).is_none()
}

pub fn roots(pages: &[Page]) -> Vec<&Page> {
    let mut out: Vec<&Page> = pages.iter().filter(|p| is_root(p, pages)).collect();
    out.sort_by(|a, b| by_order(a, b));
    out
}

pub fn children_of<'a>(id: &str, pages: &'a [Page]) -> Vec<&'a Page> {
    let mut out: Vec<&Page> = pages.iter().filter(|p| !id.is_empty() && p.parent_id == id).collect();
    out.sort_by(|a, b| by_order(a, b));
    out
}

/// `ancestors`: de la raíz a la madre (sin vueltas aunque los datos las tengan).
pub fn ancestors<'a>(p: &Page, pages: &'a [Page]) -> Vec<&'a Page> {
    let mut out: Vec<&Page> = Vec::new();
    let mut cur = find_page(pages, &p.parent_id);
    while let Some(c) = cur {
        if out.iter().any(|x| x.id == c.id) || c.id == p.id {
            break;
        }
        out.insert(0, c);
        cur = find_page(pages, &c.parent_id);
    }
    out
}

/// `familyOf`: la página y todo lo que cuelga de ella.
pub fn family_of<'a>(p: &'a Page, pages: &'a [Page]) -> Vec<&'a Page> {
    let mut out: Vec<&Page> = vec![p];
    let mut i = 0;
    while i < out.len() {
        let kids = children_of(&out[i].id, pages);
        for k in kids {
            if !out.iter().any(|x| x.id == k.id) {
                out.push(k);
            }
        }
        i += 1;
    }
    out
}

/// El buscador del árbol: en el título y en el texto de los bloques, lo último editado primero.
pub fn search<'a>(pages: &'a [Page], query: &str) -> Vec<&'a Page> {
    let q = query.trim().to_lowercase();
    let mut out: Vec<&Page> = pages
        .iter()
        .filter(|p| {
            let text = std::iter::once(page_title(p)).chain(p.blocks.iter().map(|b| b_text(b).to_string())).collect::<Vec<_>>().join(" ");
            text.to_lowercase().contains(&q)
        })
        .collect();
    out.sort_by(|a, b| by_updated(a, b));
    out
}

/// Favoritas por su orden.
pub fn favorites(pages: &[Page]) -> Vec<&Page> {
    let mut out: Vec<&Page> = pages.iter().filter(|p| p.favorite).collect();
    out.sort_by(|a, b| by_order(a, b));
    out
}

/// Recientes: las doce últimas editadas.
pub fn recent(pages: &[Page]) -> Vec<&Page> {
    let mut out: Vec<&Page> = pages.iter().collect();
    out.sort_by(|a, b| by_updated(a, b));
    out.truncate(12);
    out
}

/// `plural(n, one, many)`: «1 subpágina», «3 subpáginas».
pub fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/* ── Enlaces dentro del texto (`TOKENS`) ───────────────────────────────── */

/// Un trozo del texto: suelto o con su forma.
#[derive(Clone, Debug, PartialEq)]
pub enum Token<'a> {
    Text(&'a str),
    Code(&'a str),
    MdLink { label: &'a str, href: &'a str },
    /// `[[título]]` (ya sin espacios alrededor).
    Page(&'a str),
    Url(&'a str),
    Doc(&'a str),
    Task(&'a str),
    Bold(&'a str),
    Strike(&'a str),
    Em(&'a str),
}

fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// Las piezas del texto, con las mismas reglas y el mismo orden que `TOKENS` de la web.
pub fn tokens(text: &str) -> Vec<Token<'_>> {
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let n = chars.len();
    let byte = |k: usize| if k < n { chars[k].0 } else { text.len() };
    let at = |k: usize| chars.get(k).map(|c| c.1);
    // Un trozo `open … close` sin `stop` dentro y con algo en medio: devuelve el final (exclusivo).
    let pair = |k: usize, open: &str, close: char, close_len: usize, stop: &dyn Fn(char) -> bool| -> Option<usize> {
        let open: Vec<char> = open.chars().collect();
        if (0..open.len()).any(|j| at(k + j) != Some(open[j])) {
            return None;
        }
        let mut i = k + open.len();
        let start = i;
        while let Some(c) = at(i) {
            if c == close {
                break;
            }
            if stop(c) {
                return None;
            }
            i += 1;
        }
        if i == start || (0..close_len).any(|j| at(i + j) != Some(close)) {
            return None;
        }
        Some(i + close_len)
    };
    let code = |k: usize| pair(k, "`", '`', 1, &|c| c == '\n');
    let mdlink = |k: usize| -> Option<usize> {
        let end_label = pair(k, "[", ']', 1, &|c| c == '\n')?;
        if at(end_label) != Some('(') {
            return None;
        }
        let rest: String = chars[end_label + 1..].iter().map(|c| c.1).collect();
        let scheme = if rest.starts_with("https://") { 8 } else if rest.starts_with("http://") { 7 } else { return None };
        let mut i = end_label + 1 + scheme;
        let start = i;
        while let Some(c) = at(i) {
            if c.is_whitespace() || c == ')' {
                break;
            }
            i += 1;
        }
        (i > start && at(i) == Some(')')).then_some(i + 1)
    };
    let page = |k: usize| -> Option<usize> {
        if at(k) != Some('[') || at(k + 1) != Some('[') {
            return None;
        }
        let mut i = k + 2;
        while let Some(c) = at(i) {
            if c == ']' || c == '\n' {
                break;
            }
            i += 1;
        }
        let len = i - (k + 2);
        ((1..=120).contains(&len) && at(i) == Some(']') && at(i + 1) == Some(']')).then_some(i + 2)
    };
    let url = |k: usize| -> Option<usize> {
        let rest: String = chars[k..].iter().take(8).map(|c| c.1).collect();
        let scheme = if rest.starts_with("https://") { 8 } else if rest.starts_with("http://") { 7 } else { return None };
        let mut i = k + scheme;
        while let Some(c) = at(i) {
            if c.is_whitespace() || c == '<' || c == '>' {
                break;
            }
            i += 1;
        }
        // El último no puede ser puntuación (`[^\s<>().,;:!?'"\]]`) y antes hace falta uno.
        let mut end = i;
        while end > k + scheme + 1 {
            let last = chars[end - 1].1;
            if !"().,;:!?'\"]".contains(last) {
                return Some(end);
            }
            end -= 1;
        }
        None
    };
    let boundary_before = |k: usize| k == 0 || !is_word(chars[k - 1].1);
    let digits_from = |i: usize| {
        let mut j = i;
        while at(j).is_some_and(|c| c.is_ascii_digit()) {
            j += 1;
        }
        j
    };
    let doc = |k: usize| -> Option<usize> {
        if !boundary_before(k) {
            return None;
        }
        let head: String = chars[k..].iter().take(4).map(|c| c.1).collect();
        if !["FAC-", "COT-", "REC-", "PRO-"].contains(&head.as_str()) {
            return None;
        }
        let year_end = digits_from(k + 4);
        if year_end - (k + 4) != 4 || at(year_end) != Some('-') {
            return None;
        }
        let end = digits_from(year_end + 1);
        (end - (year_end + 1) >= 4 && !at(end).is_some_and(is_word)).then_some(end)
    };
    let task = |k: usize| -> Option<usize> {
        if !boundary_before(k) || !at(k).is_some_and(|c| c.is_ascii_uppercase()) {
            return None;
        }
        let mut i = k + 1;
        while at(i).is_some_and(|c| c.is_ascii_uppercase() || c.is_ascii_digit()) {
            i += 1;
        }
        if i - k > 6 || at(i) != Some('-') {
            return None;
        }
        let end = digits_from(i + 1);
        let count = end - (i + 1);
        ((1..=5).contains(&count) && !at(end).is_some_and(is_word)).then_some(end)
    };
    let bold = |k: usize| pair(k, "**", '*', 2, &|c| c == '\n');
    let strike = |k: usize| pair(k, "~~", '~', 2, &|c| c == '\n');
    let em = |k: usize| -> Option<usize> {
        if k > 0 && (is_word(chars[k - 1].1) || chars[k - 1].1 == '*') {
            return None;
        }
        let end = pair(k, "*", '*', 1, &|c| c == '\n')?;
        (!at(end).is_some_and(|c| is_word(c) || c == '*')).then_some(end)
    };

    let mut out: Vec<Token> = Vec::new();
    let mut last = 0usize;
    let mut k = 0usize;
    while k < n {
        let found: Option<(usize, u8)> = code(k)
            .map(|e| (e, 0))
            .or_else(|| mdlink(k).map(|e| (e, 1)))
            .or_else(|| page(k).map(|e| (e, 2)))
            .or_else(|| url(k).map(|e| (e, 3)))
            .or_else(|| doc(k).map(|e| (e, 4)))
            .or_else(|| task(k).map(|e| (e, 5)))
            .or_else(|| bold(k).map(|e| (e, 6)))
            .or_else(|| strike(k).map(|e| (e, 7)))
            .or_else(|| em(k).map(|e| (e, 8)));
        let Some((end, kind)) = found else {
            k += 1;
            continue;
        };
        if k > last {
            out.push(Token::Text(&text[byte(last)..byte(k)]));
        }
        let raw = &text[byte(k)..byte(end)];
        let inner = |a: usize, b: usize| &raw[a..raw.len() - b];
        out.push(match kind {
            0 => Token::Code(inner(1, 1)),
            1 => {
                let close = raw.find("](").unwrap_or(0);
                Token::MdLink { label: &raw[1..close], href: &raw[close + 2..raw.len() - 1] }
            }
            2 => Token::Page(inner(2, 2).trim()),
            3 => Token::Url(raw),
            4 => Token::Doc(raw),
            5 => Token::Task(raw),
            6 => Token::Bold(inner(2, 2)),
            7 => Token::Strike(inner(2, 2)),
            _ => Token::Em(inner(1, 1)),
        });
        k = end;
        last = end;
    }
    if last < n {
        out.push(Token::Text(&text[byte(last)..]));
    }
    out
}

/// `pageByTitle`: sin distinguir mayúsculas.
pub fn page_by_title<'a>(pages: &'a [Page], title: &str) -> Option<&'a Page> {
    let t = title.trim().to_lowercase();
    (!t.is_empty()).then(|| pages.iter().find(|p| p.title.trim().to_lowercase() == t)).flatten()
}

/// Lo que nombra un texto (`mentionsIn`): ids de tareas, páginas y documentos.
#[derive(Debug, Default, PartialEq)]
pub struct Mentions {
    pub tasks: Vec<String>,
    pub pages: Vec<String>,
    pub docs: Vec<String>,
}

pub fn mentions_in(text: &str, w: &Work, pages: &[Page]) -> Mentions {
    let mut m = Mentions::default();
    let add = |list: &mut Vec<String>, id: &str| {
        if !list.iter().any(|x| x == id) {
            list.push(id.to_string());
        }
    };
    for t in tokens(text) {
        match t {
            Token::Task(key) => {
                if let Some(task) = w.find_task_by_key(key) {
                    add(&mut m.tasks, &task.id);
                }
            }
            Token::Doc(number) => {
                if let Some(d) = w.docs.iter().find(|d| d.number == number) {
                    add(&mut m.docs, &d.id);
                }
            }
            Token::Page(title) => {
                if let Some(p) = page_by_title(pages, title) {
                    add(&mut m.pages, &p.id);
                }
            }
            _ => {}
        }
    }
    m
}

/// `pageText`: el título y el texto de sus bloques.
pub fn page_text(p: &Page) -> String {
    std::iter::once(p.title.clone()).chain(p.blocks.iter().map(|b| b_text(b).to_string())).collect::<Vec<_>>().join("\n")
}

/// `taskText`: la descripción y los comentarios.
pub fn task_text(t: &Task) -> String {
    std::iter::once(t.description.clone()).chain(t.comments.iter().map(|c| c.text.clone())).collect::<Vec<_>>().join("\n")
}

/// Quién nombra una página (`backlinks('page', id)`): páginas y tareas, por su texto o un bloque enlace.
#[derive(Debug)]
pub enum Backlink<'a> {
    Page(&'a Page),
    Task(&'a Task),
}

pub fn page_backlinks<'a>(id: &str, w: &Work<'a>, pages: &'a [Page]) -> Vec<Backlink<'a>> {
    let mut out: Vec<Backlink> = Vec::new();
    for p in pages.iter().filter(|p| p.id != id) {
        let named = mentions_in(&page_text(p), w, pages).pages.iter().any(|x| x == id)
            || p.blocks.iter().any(|b| b_kind(b) == "link" && b_str(b, "target") == "page" && b_str(b, "ref") == id);
        if named {
            out.push(Backlink::Page(p));
        }
    }
    for t in w.tasks {
        let named = mentions_in(&task_text(t), w, pages).pages.iter().any(|x| x == id)
            || t.refs.iter().any(|r| r.get("kind").and_then(Value::as_str) == Some("page") && r.get("ref").and_then(Value::as_str) == Some(id));
        if named {
            out.push(Backlink::Task(t));
        }
    }
    out
}

/// `renamePageRefs`: los `[[título viejo]]` (con espacios dentro y sin distinguir mayúsculas)
/// pasan a `[[título nuevo]]`. Devuelve el texto cambiado, o nada si no cambió.
pub fn rename_refs_in(text: &str, from: &str, to: &str) -> Option<String> {
    let old = from.trim().to_lowercase();
    let now = to.trim();
    if old.is_empty() || now.is_empty() || old == now.to_lowercase() || !text.contains("[[") {
        return None;
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    let mut changed = false;
    while let Some(start) = rest.find("[[") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        match after.find("]]") {
            Some(end) if after[..end].trim().to_lowercase() == old && !after[..end].contains('\n') => {
                out.push_str("[[");
                out.push_str(now);
                out.push_str("]]");
                rest = &after[end + 2..];
                changed = true;
            }
            _ => {
                out.push_str("[[");
                rest = after;
            }
        }
    }
    out.push_str(rest);
    changed.then_some(out)
}

/// Las páginas y tareas cambiadas al renombrar una página.
pub fn rename_page_refs(pages: &[Page], tasks: &[Task], from: &str, to: &str) -> (Vec<Page>, Vec<Task>) {
    let mut changed_pages: Vec<Page> = Vec::new();
    for p in pages {
        let mut copy = p.clone();
        let mut changed = false;
        for b in &mut copy.blocks {
            if let Some(next) = rename_refs_in(b_text(b), from, to) {
                b["text"] = json!(next);
                changed = true;
            }
        }
        if changed {
            changed_pages.push(copy);
        }
    }
    let mut changed_tasks: Vec<Task> = Vec::new();
    for t in tasks {
        let mut copy = t.clone();
        let mut changed = false;
        if let Some(next) = rename_refs_in(&t.description, from, to) {
            copy.description = next;
            changed = true;
        }
        for c in &mut copy.comments {
            if let Some(next) = rename_refs_in(&c.text, from, to) {
                c.text = next;
                changed = true;
            }
        }
        if changed {
            changed_tasks.push(copy);
        }
    }
    (changed_pages, changed_tasks)
}

/* ── Markdown (`toMarkdown` y `tableMd`) ───────────────────────────────── */

/// La dirección pública del panel (las imágenes y archivos subidos van con su dirección completa).
pub const WEB_ORIGIN: &str = "https://schwarckdev.com";

pub(crate) fn absolute(url: &str) -> String {
    if url.starts_with("http://") || url.starts_with("https://") {
        url.to_string()
    } else if url.starts_with('/') {
        format!("{WEB_ORIGIN}{url}")
    } else {
        format!("{WEB_ORIGIN}/{url}")
    }
}

/// `tableMd`: la tabla en Markdown (con cabecera o sin ella).
pub fn table_md(rows: &[Vec<String>], header: bool) -> String {
    let Some(first) = rows.first() else { return String::new() };
    let esc = |c: &str| c.replace('|', "\\|").replace('\n', " ");
    let line = |r: &[String]| format!("| {} |", r.iter().map(|c| esc(c)).collect::<Vec<_>>().join(" | "));
    let head: Vec<String> = if header { first.clone() } else { first.iter().map(|_| String::new()).collect() };
    let body = if header { &rows[1..] } else { rows };
    let mut out = vec![line(&head), format!("| {} |", head.iter().map(|_| "---").collect::<Vec<_>>().join(" | "))];
    out.extend(body.iter().map(|r| line(r)));
    out.join("\n")
}

pub(crate) fn table_rows(b: &Value) -> Vec<Vec<String>> {
    b.get("rows")
        .and_then(Value::as_array)
        .map(|rows| {
            rows.iter()
                .map(|r| r.as_array().map(|cells| cells.iter().map(|c| c.as_str().unwrap_or("").to_string()).collect()).unwrap_or_default())
                .collect()
        })
        .unwrap_or_default()
}

/// `toMarkdown`: la página en Markdown (para pegarla en otro sitio).
pub fn to_markdown(page: &Page, w: &Work, pages: &[Page]) -> String {
    let mut lines: Vec<String> = vec![format!("# {}", page_title(page)), String::new()];
    let mut n = 0usize;
    let push = |lines: &mut Vec<String>, items: &[&str]| lines.extend(items.iter().map(|s| s.to_string()));
    for b in &page.blocks {
        let kind = b_kind(b);
        n = if kind == "number" { n + 1 } else { 0 };
        let t = b_text(b);
        let url = b_str(b, "url");
        match kind {
            "h1" => push(&mut lines, &[&format!("## {t}"), ""]),
            "h2" => push(&mut lines, &[&format!("### {t}"), ""]),
            "h3" => push(&mut lines, &[&format!("#### {t}"), ""]),
            "bullet" => push(&mut lines, &[&format!("- {t}")]),
            "number" => push(&mut lines, &[&format!("{n}. {t}")]),
            "todo" => push(&mut lines, &[&format!("- [{}] {t}", if b_checked(b) { "x" } else { " " })]),
            "quote" => push(&mut lines, &[&format!("> {}", t.split('\n').collect::<Vec<_>>().join("\n> ")), ""]),
            "callout" => {
                let emoji = b_str(b, "emoji");
                let emoji = if emoji.is_empty() { EMOJI_CALLOUT } else { emoji };
                push(&mut lines, &[&format!("> {emoji} {}", t.split('\n').collect::<Vec<_>>().join("\n> ")), ""]);
            }
            "code" => push(&mut lines, &["```", t, "```", ""]),
            "divider" => push(&mut lines, &["---", ""]),
            "image" => push(&mut lines, &[&format!("![{t}]({})", absolute(url)), ""]),
            "toggle" => push(&mut lines, &["<details>", &format!("<summary>{t}</summary>"), "", b_str(b, "body"), "", "</details>", ""]),
            "table" => push(&mut lines, &[&table_md(&table_rows(b), b.get("header").and_then(Value::as_bool) != Some(false)), ""]),
            "bookmark" => {
                if !url.is_empty() {
                    push(&mut lines, &[&format!("[{}]({url})", if t.is_empty() { url } else { t }), ""]);
                }
            }
            "video" => {
                if !url.is_empty() {
                    push(&mut lines, &[url, t, ""]);
                }
            }
            "file" => {
                if !url.is_empty() {
                    push(&mut lines, &[&format!("[{}]({})", if t.is_empty() { "Documento" } else { t }, absolute(url)), ""]);
                }
            }
            "toc" => {}
            "link" => {
                let target = b_str(b, "target");
                let id = b_str(b, "ref");
                let line = match target {
                    "page" => find_page(pages, id).map(|p| format!("[[{}]]", page_title(p))),
                    "task" => w.task(id).map(|t| format!("{} {}", w.task_key(t), t.title)),
                    "doc" => w.doc(id).map(|d| d.number.clone()),
                    _ => None,
                };
                if let Some(l) = line {
                    push(&mut lines, &[&l, ""]);
                }
            }
            _ => push(&mut lines, &[t, ""]),
        }
    }
    let mut text = lines.join("\n");
    while text.contains("\n\n\n") {
        text = text.replace("\n\n\n", "\n\n");
    }
    text.trim().to_string()
}

/// Los atajos al empezar una línea (`SHORTCUTS`): el tipo y cuánto texto se come.
pub fn shortcut(text: &str) -> Option<(&'static str, usize)> {
    const RULES: [(&str, &str); 11] =
        [("### ", "h3"), ("## ", "h2"), ("# ", "h1"), ("- ", "bullet"), ("* ", "bullet"), ("1. ", "number"), ("1) ", "number"), ("[] ", "todo"), ("[ ] ", "todo"), ("> ", "quote"), ("---", "divider")];
    if text == "```" {
        return Some(("code", 3));
    }
    if text == "---" {
        return Some(("divider", 3));
    }
    // `\s` del atajo: un espacio, un tabulador o un salto.
    for (prefix, kind) in RULES.iter().filter(|r| r.1 != "divider") {
        let head = &prefix[..prefix.len() - 1];
        if let Some(rest) = text.strip_prefix(head)
            && rest.chars().next().is_some_and(char::is_whitespace)
        {
            let ws = rest.chars().next().map_or(1, char::len_utf8);
            return Some((kind, head.len() + ws));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{Customer, DocRecord, Project, TaskComment, TimeEntry};

    fn page(id: &str, title: &str, parent: &str, order: f64) -> Page {
        Page { id: id.into(), title: title.into(), parent_id: parent.into(), order, ..Default::default() }
    }

    #[test]
    fn templates_and_new_pages_follow_create_page() {
        assert_eq!(TEMPLATES.iter().map(|t| t.0).collect::<Vec<_>>(), ["blank", "meeting", "brief", "guide", "launch", "content", "retro"]);
        let meeting = template_blocks("meeting");
        assert_eq!(meeting.len(), 9);
        assert_eq!((b_kind(&meeting[0]), b_str(&meeting[0], "emoji")), ("callout", EMOJI_CALENDAR));
        assert_eq!(b_text(&meeting[8]), "Crear las tareas: escribe su clave (CF-12) para enlazarlas");
        let mut mother = page("m", "Madre", "", 1.0);
        mother.customer_id = "c1".into();
        mother.project_id = "p1".into();
        let pages = vec![mother];
        let blank = create_page(&pages, &PageScope { parent_id: "m".into(), ..Default::default() }, "blank", 42);
        assert_eq!((blank.icon.as_str(), blank.customer_id.as_str(), blank.project_id.as_str(), blank.order), ("", "c1", "p1", 42.0));
        assert_eq!(blank.blocks.len(), 1);
        assert_eq!(b_kind(&blank.blocks[0]), "p");
        let brief = create_page(&pages, &PageScope { project_id: "p2".into(), ..Default::default() }, "brief", 1);
        assert_eq!((brief.icon.as_str(), brief.project_id.as_str(), brief.blocks.len()), (EMOJI_TARGET, "p2", 13));
    }

    #[test]
    fn tree_orders_finds_family_and_ancestors() {
        let pages = vec![page("a", "Beta", "", 2.0), page("b", "alfa", "", 2.0), page("c", "Hija", "a", 1.0), page("d", "Nieta", "c", 1.0), page("e", "Huérfana", "x", 0.0)];
        assert_eq!(roots(&pages).iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["e", "b", "a"]);
        assert_eq!(family_of(&pages[0], &pages).iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["a", "c", "d"]);
        assert_eq!(ancestors(&pages[3], &pages).iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["a", "c"]);
        let mut looped = pages.clone();
        looped[0].parent_id = "d".into();
        assert!(ancestors(&looped[3], &looped).len() <= 3);
        assert_eq!(plural(1, "subpágina", "subpáginas"), "1 subpágina");
        assert_eq!(page_title(&Page::default()), "Sin título");
    }

    #[test]
    fn tokens_read_like_the_web() {
        let t = tokens("Ver CF-12 y FAC-2026-0001 en [[Brief]] o https://a.com/x. **ya** *bien* ~~no~~ `x` [web](https://b.com)");
        assert_eq!(
            t,
            vec![
                Token::Text("Ver "),
                Token::Task("CF-12"),
                Token::Text(" y "),
                Token::Doc("FAC-2026-0001"),
                Token::Text(" en "),
                Token::Page("Brief"),
                Token::Text(" o "),
                Token::Url("https://a.com/x"),
                Token::Text(". "),
                Token::Bold("ya"),
                Token::Text(" "),
                Token::Em("bien"),
                Token::Text(" "),
                Token::Strike("no"),
                Token::Text(" "),
                Token::Code("x"),
                Token::Text(" "),
                Token::MdLink { label: "web", href: "https://b.com" },
            ]
        );
        assert_eq!(tokens("ABCDEFG-1 x-1 CF-123456 a*b*c"), vec![Token::Text("ABCDEFG-1 x-1 CF-123456 a*b*c")]);
        assert_eq!(tokens("[[ Notas ]]"), vec![Token::Page("Notas")]);
    }

    #[test]
    fn mentions_backlinks_and_renames() {
        let projects = vec![Project { id: "p1".into(), name: "Web".into(), code: "WEB".into(), ..Default::default() }];
        let mut t = Task { id: "t1".into(), num: 3, project_id: "p1".into(), ..Default::default() };
        t.description = "Mira [[brief]]".into();
        t.comments = vec![TaskComment { text: "y el [[ Brief ]]".into(), ..Default::default() }];
        let tasks = vec![t];
        let time: Vec<TimeEntry> = Vec::new();
        let docs: Vec<DocRecord> = Vec::new();
        let customers: Vec<Customer> = Vec::new();
        let w = Work::new(&projects, &tasks, &time, &docs, &customers, &Default::default());
        let mut a = page("a", "Brief", "", 1.0);
        a.blocks = vec![block("p", "Tarea WEB-3")];
        let mut b = page("b", "Otra", "", 2.0);
        b.blocks = vec![block("p", "Ver [[Brief]]")];
        let pages = vec![a, b];
        assert_eq!(mentions_in("WEB-3 y [[otra]]", &w, &pages), Mentions { tasks: vec!["t1".into()], pages: vec!["b".into()], docs: vec![] });
        let back = page_backlinks("a", &w, &pages);
        assert_eq!(back.len(), 2);
        assert!(matches!(back[0], Backlink::Page(p) if p.id == "b"));
        assert_eq!(rename_refs_in("x [[ brief ]] y [[Otra]]", "Brief", "Plan"), Some("x [[Plan]] y [[Otra]]".into()));
        assert_eq!(rename_refs_in("x [[Brief]]", "Brief", "brief"), None);
        let (pp, tt) = rename_page_refs(&pages, &tasks, "Brief", "Plan");
        assert_eq!((pp.len(), tt.len()), (1, 1));
        assert_eq!(tt[0].comments[0].text, "y el [[Plan]]");
    }

    #[test]
    fn markdown_and_shortcuts_follow_paginas_jsx() {
        let mut p = page("a", "Acta", "", 1.0);
        let mut todo = block("todo", "Hecho");
        todo["checked"] = json!(true);
        p.blocks = vec![block("h1", "Uno"), block("number", "a"), block("number", "b"), block("bullet", "x"), todo, block("divider", ""), block("quote", "l1\nl2")];
        let projects: Vec<Project> = Vec::new();
        let tasks: Vec<Task> = Vec::new();
        let time: Vec<TimeEntry> = Vec::new();
        let docs: Vec<DocRecord> = Vec::new();
        let customers: Vec<Customer> = Vec::new();
        let w = Work::new(&projects, &tasks, &time, &docs, &customers, &Default::default());
        assert_eq!(to_markdown(&p, &w, &[]), "# Acta\n\n## Uno\n\n1. a\n2. b\n- x\n- [x] Hecho\n---\n\n> l1\n> l2");
        assert_eq!(table_md(&[vec!["A".into(), "B|C".into()], vec!["1".into(), "2".into()]], true), "| A | B\\|C |\n| --- | --- |\n| 1 | 2 |");
        assert_eq!(shortcut("## "), Some(("h2", 3)));
        assert_eq!(shortcut("- x"), Some(("bullet", 2)));
        assert_eq!(shortcut("[ ] "), Some(("todo", 4)));
        assert_eq!(shortcut("```"), Some(("code", 3)));
        assert_eq!(shortcut("---"), Some(("divider", 3)));
        assert_eq!(shortcut("#x"), None);
    }
}
