//! El Markdown pequeño de la web (`src/ui/pro/markdown.js`) y `RichView` (`RichText.jsx`) con los
//! estilos `.sw-prose` de `pro.css`: bloques `#`, `##`, `###`, `>`, `-`/`*`, `1.` y ```` ``` ````; en
//! línea `**negrita**`, `*cursiva*`/`_cursiva_`, `~~tachado~~`, `` `código` ``, `[texto](https://…)`
//! y `<u>subrayado</u>`; la barra invertida protege un signo.

use gpui::{
    AnyElement, App, ElementId, FontStyle, FontWeight, HighlightStyle, InteractiveText, IntoElement, ParentElement, StrikethroughStyle, Styled,
    StyledText, UnderlineStyle, Window, div, px,
};
use schwarck_ui::{Palette, Radius, Space, UiTokenExt};
use std::ops::Range;

/// Un bloque de `mdToHtml`.
#[derive(Debug, Clone, PartialEq)]
pub enum Block {
    /// `<p>`: sus líneas, unidas con `<br>`.
    Para(Vec<String>),
    /// `<h1>`…`<h3>`.
    Heading(u8, String),
    /// `<blockquote><p>`.
    Quote(Vec<String>),
    /// `<ul>` (`false`) u `<ol>` (`true`) con sus elementos.
    List(bool, Vec<String>),
    /// `<pre><code>`.
    Code(String),
}

fn list_item(line: &str, ordered: bool) -> Option<&str> {
    let t = line.trim_start();
    if ordered {
        let digits = t.chars().take_while(|c| c.is_ascii_digit()).count();
        if digits == 0 {
            return None;
        }
        let rest = &t[digits..];
        let rest = rest.strip_prefix('.').or_else(|| rest.strip_prefix(')'))?;
        let body = rest.trim_start();
        (body.len() < rest.len()).then_some(body)
    } else {
        let rest = t.strip_prefix('-').or_else(|| t.strip_prefix('*'))?;
        let body = rest.trim_start();
        (body.len() < rest.len()).then_some(body)
    }
}

fn heading(line: &str) -> Option<(u8, &str)> {
    let hashes = line.chars().take_while(|c| *c == '#').count();
    if !(1..=3).contains(&hashes) {
        return None;
    }
    let rest = &line[hashes..];
    let body = rest.trim_start();
    (body.len() < rest.len()).then_some((hashes as u8, body))
}

fn quote(line: &str) -> Option<&str> {
    let rest = line.strip_prefix('>')?;
    Some(rest.strip_prefix(' ').or_else(|| rest.strip_prefix('\t')).unwrap_or(rest))
}

/// `mdToHtml`, en bloques.
pub fn blocks(md: &str) -> Vec<Block> {
    let text = md.replace("\r\n", "\n").replace('\r', "\n");
    let lines: Vec<&str> = text.split('\n').collect();
    let mut out = Vec::new();
    let mut para: Vec<String> = Vec::new();
    let flush = |para: &mut Vec<String>, out: &mut Vec<Block>| {
        if !para.is_empty() {
            out.push(Block::Para(std::mem::take(para)));
        }
    };
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        if line.starts_with("```") {
            flush(&mut para, &mut out);
            let mut code = Vec::new();
            i += 1;
            while i < lines.len() && !lines[i].starts_with("```") {
                code.push(lines[i]);
                i += 1;
            }
            i += 1;
            out.push(Block::Code(code.join("\n")));
            continue;
        }
        if let Some((level, body)) = heading(line) {
            flush(&mut para, &mut out);
            out.push(Block::Heading(level, body.to_string()));
            i += 1;
            continue;
        }
        if quote(line).is_some() {
            flush(&mut para, &mut out);
            let mut q = Vec::new();
            while i < lines.len()
                && let Some(body) = quote(lines[i])
            {
                q.push(body.to_string());
                i += 1;
            }
            out.push(Block::Quote(q));
            continue;
        }
        let ordered = if list_item(line, false).is_some() {
            Some(false)
        } else if list_item(line, true).is_some() {
            Some(true)
        } else {
            None
        };
        if let Some(ordered) = ordered {
            flush(&mut para, &mut out);
            let mut items = Vec::new();
            while i < lines.len()
                && let Some(body) = list_item(lines[i], ordered)
            {
                items.push(body.to_string());
                i += 1;
            }
            out.push(Block::List(ordered, items));
            continue;
        }
        if line.trim().is_empty() {
            flush(&mut para, &mut out);
            i += 1;
            continue;
        }
        para.push(line.to_string());
        i += 1;
    }
    flush(&mut para, &mut out);
    out
}

/* ── En línea (`inlineToHtml`) ─────────────────────────────────────────── */

/// Estilo de un tramo de texto.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Inline {
    pub bold: bool,
    pub italic: bool,
    pub strike: bool,
    pub underline: bool,
    pub code: bool,
    pub link: Option<String>,
}

// Marcas internas (caracteres de uso privado) en lugar de las etiquetas HTML de la web.
const SLOT: char = '\u{0}';
const B_ON: char = '\u{E000}';
const B_OFF: char = '\u{E001}';
const S_ON: char = '\u{E002}';
const S_OFF: char = '\u{E003}';
const I_ON: char = '\u{E004}';
const I_OFF: char = '\u{E005}';
const U_ON: char = '\u{E006}';
const U_OFF: char = '\u{E007}';
const L_ON: char = '\u{E008}';
const L_OFF: char = '\u{E009}';

fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

fn safe_url(u: &str) -> bool {
    let l = u.to_ascii_lowercase();
    l.starts_with("http://") || l.starts_with("https://") || l.starts_with("mailto:") || l.starts_with("tel:")
}

/// `s.replace(/X([^X]+?)X/g, '<tag>$1</tag>')` para `**` y `~~`.
fn pair(s: &[char], mark: [char; 2], on: char, off: char) -> Vec<char> {
    let mut out = Vec::with_capacity(s.len());
    let mut i = 0;
    while i < s.len() {
        if i + 1 < s.len() && s[i] == mark[0] && s[i + 1] == mark[1] {
            let start = i + 2;
            let mut j = start;
            while j < s.len() && s[j] != mark[0] {
                j += 1;
            }
            if j > start && j + 1 < s.len() && s[j + 1] == mark[1] {
                out.push(on);
                out.extend_from_slice(&s[start..j]);
                out.push(off);
                i = j + 2;
                continue;
            }
        }
        out.push(s[i]);
        i += 1;
    }
    out
}

/// `(^|[^m\w])m([^m\s][^m]*?)m(?!\w)` → `$1<em>$2</em>` para `*` y `_`.
fn emphasis(s: &[char], m: char) -> Vec<char> {
    let mut out = Vec::with_capacity(s.len());
    let mut i = 0;
    while i < s.len() {
        let before_ok = i == 0 || (s[i - 1] != m && !is_word(s[i - 1]));
        if s[i] == m && before_ok && i + 1 < s.len() && s[i + 1] != m && !s[i + 1].is_whitespace() {
            let mut j = i + 1;
            while j < s.len() && s[j] != m {
                j += 1;
            }
            if j < s.len() && !(j + 1 < s.len() && is_word(s[j + 1])) {
                out.push(I_ON);
                out.extend_from_slice(&s[i + 1..j]);
                out.push(I_OFF);
                i = j + 1;
                continue;
            }
        }
        out.push(s[i]);
        i += 1;
    }
    out
}

/// `inlineToHtml`: el texto que se ve, sus tramos con estilo y los enlaces (rango y dirección).
pub fn inline(text: &str) -> (String, Vec<(Range<usize>, Inline)>) {
    // Signos protegidos y código, antes que nada (`keep`).
    let mut slots: Vec<(String, bool)> = Vec::new();
    let src: Vec<char> = text.chars().collect();
    let mut s: Vec<char> = Vec::with_capacity(src.len());
    let mut i = 0;
    while i < src.len() {
        if src[i] == '\\' && i + 1 < src.len() && "\\*_~`[]<>#-".contains(src[i + 1]) {
            slots.push((src[i + 1].to_string(), false));
            s.push(SLOT);
            s.extend((slots.len() - 1).to_string().chars());
            s.push(SLOT);
            i += 2;
            continue;
        }
        s.push(src[i]);
        i += 1;
    }
    let mut t: Vec<char> = Vec::with_capacity(s.len());
    let mut i = 0;
    while i < s.len() {
        if s[i] == '`'
            && let Some(len) = s[i + 1..].iter().position(|c| *c == '`')
            && len > 0
        {
            slots.push((s[i + 1..i + 1 + len].iter().collect(), true));
            t.push(SLOT);
            t.extend((slots.len() - 1).to_string().chars());
            t.push(SLOT);
            i += len + 2;
            continue;
        }
        t.push(s[i]);
        i += 1;
    }
    // Enlaces `[texto](url)`: solo los seguros; los demás quedan tal cual.
    let mut links: Vec<String> = Vec::new();
    let mut l: Vec<char> = Vec::with_capacity(t.len());
    let mut i = 0;
    while i < t.len() {
        if t[i] == '['
            && let Some(close) = t[i + 1..].iter().position(|c| *c == ']')
            && close > 0
            && t.get(i + 1 + close + 1) == Some(&'(')
        {
            let text_end = i + 1 + close;
            let url_start = text_end + 2;
            let url_len = t[url_start..].iter().take_while(|c| **c != ')' && !c.is_whitespace()).count();
            if url_len > 0 && t.get(url_start + url_len) == Some(&')') {
                let url: String = t[url_start..url_start + url_len].iter().collect();
                let end = url_start + url_len + 1;
                if safe_url(&url) {
                    links.push(url);
                    l.push(L_ON);
                    l.extend((links.len() - 1).to_string().chars());
                    l.push(L_ON);
                    l.extend_from_slice(&t[i + 1..text_end]);
                    l.push(L_OFF);
                } else {
                    l.extend_from_slice(&t[i..end]);
                }
                i = end;
                continue;
            }
        }
        l.push(t[i]);
        i += 1;
    }
    let l = pair(&l, ['*', '*'], B_ON, B_OFF);
    let l = pair(&l, ['~', '~'], S_ON, S_OFF);
    let l = emphasis(&l, '*');
    let l = emphasis(&l, '_');
    // `<u>…</u>` (lo más corto).
    let mut u: Vec<char> = Vec::with_capacity(l.len());
    let open: Vec<char> = "<u>".chars().collect();
    let close: Vec<char> = "</u>".chars().collect();
    let mut i = 0;
    while i < l.len() {
        if l[i..].starts_with(&open)
            && let Some(rel) = (i + 3..=l.len().saturating_sub(4)).find(|&j| j > i + 3 && l[j..].starts_with(&close))
        {
            u.push(U_ON);
            u.extend_from_slice(&l[i + 3..rel]);
            u.push(U_OFF);
            i = rel + 4;
            continue;
        }
        u.push(l[i]);
        i += 1;
    }

    // Recorrido final: el texto visible y sus tramos.
    let mut out = String::new();
    let mut runs: Vec<(Range<usize>, Inline)> = Vec::new();
    let mut cur = Inline::default();
    let push = |out: &mut String, runs: &mut Vec<(Range<usize>, Inline)>, txt: &str, style: &Inline| {
        if txt.is_empty() {
            return;
        }
        let start = out.len();
        out.push_str(txt);
        if *style != Inline::default() {
            if let Some((r, last)) = runs.last_mut()
                && r.end == start
                && last == style
            {
                r.end = out.len();
                return;
            }
            runs.push((start..out.len(), style.clone()));
        }
    };
    let mut i = 0;
    while i < u.len() {
        let c = u[i];
        match c {
            SLOT => {
                let n: String = u[i + 1..].iter().take_while(|c| c.is_ascii_digit()).collect();
                let idx: usize = n.parse().unwrap_or(0);
                if let Some((txt, code)) = slots.get(idx) {
                    let mut st = cur.clone();
                    st.code = *code;
                    push(&mut out, &mut runs, txt, &st);
                }
                i += n.len() + 2;
                continue;
            }
            B_ON => cur.bold = true,
            B_OFF => cur.bold = false,
            S_ON => cur.strike = true,
            S_OFF => cur.strike = false,
            I_ON => cur.italic = true,
            I_OFF => cur.italic = false,
            U_ON => cur.underline = true,
            U_OFF => cur.underline = false,
            L_ON => {
                let n: String = u[i + 1..].iter().take_while(|c| c.is_ascii_digit()).collect();
                cur.link = n.parse::<usize>().ok().and_then(|k| links.get(k).cloned());
                i += n.len() + 2;
                continue;
            }
            L_OFF => cur.link = None,
            _ => {
                let mut buf = [0u8; 4];
                push(&mut out, &mut runs, c.encode_utf8(&mut buf), &cur);
            }
        }
        i += 1;
    }
    (out, runs)
}

/// Varias líneas, cada una con su `inlineToHtml`, unidas con `<br>` (un salto de línea).
pub fn inline_lines(lines: &[String]) -> (String, Vec<(Range<usize>, Inline)>) {
    let mut out = String::new();
    let mut runs = Vec::new();
    for (k, line) in lines.iter().enumerate() {
        if k > 0 {
            out.push('\n');
        }
        let base = out.len();
        let (t, r) = inline(line);
        out.push_str(&t);
        runs.extend(r.into_iter().map(|(range, st)| (range.start + base..range.end + base, st)));
    }
    (out, runs)
}

/* ── `RichView` (`.sw-prose`) ──────────────────────────────────────────── */

/// Texto en línea con sus estilos; los enlaces abren en el navegador.
fn inline_text(id: ElementId, lines: &[String], p: Palette) -> AnyElement {
    let (shown, runs) = inline_lines(lines);
    let mut links: Vec<(Range<usize>, String)> = Vec::new();
    let highlights: Vec<(Range<usize>, HighlightStyle)> = runs
        .into_iter()
        .map(|(r, st)| {
            let mut h = HighlightStyle::default();
            if st.bold {
                h.font_weight = Some(FontWeight::SEMIBOLD);
            }
            if st.italic {
                h.font_style = Some(FontStyle::Italic);
            }
            if st.strike {
                h.strikethrough = Some(StrikethroughStyle { thickness: px(1.0), color: None });
            }
            if st.underline {
                h.underline = Some(UnderlineStyle { thickness: px(1.0), color: None, wavy: false });
            }
            if st.code {
                h.background_color = Some(p.surface_secondary);
            }
            if let Some(url) = st.link {
                h.color = Some(p.accent);
                h.underline = Some(UnderlineStyle { thickness: px(1.0), color: Some(p.accent), wavy: false });
                links.push((r.clone(), url));
            }
            (r, h)
        })
        .collect();
    let styled = StyledText::new(shown).with_highlights(highlights);
    if links.is_empty() {
        return styled.into_any_element();
    }
    let ranges: Vec<Range<usize>> = links.iter().map(|(r, _)| r.clone()).collect();
    let urls: Vec<String> = links.into_iter().map(|(_, u)| u).collect();
    InteractiveText::new(id, styled)
        .on_click(ranges, move |ix, _w: &mut Window, cx: &mut App| {
            if let Some(u) = urls.get(ix) {
                cx.open_url(u);
            }
        })
        .into_any_element()
}

/// `RichView`: `.sw-prose` (15 px, interlineado 1,6, `> * + * { margin-top: .6em }`).
pub fn rich_view(id: &str, md: &str, p: Palette) -> gpui::Div {
    let mut col = div().w_full().min_w(px(0.0)).flex().flex_col().text_size(px(15.0)).line_height(px(24.0)).text_color(p.fg);
    for (bi, b) in blocks(md).into_iter().enumerate() {
        let eid = |k: usize| ElementId::Name(format!("{id}-{bi}-{k}").into());
        let (size, el): (f32, AnyElement) = match b {
            Block::Para(lines) => (15.0, div().child(inline_text(eid(0), &lines, p)).into_any_element()),
            Block::Heading(level, text) => {
                let (size, lh) = match level {
                    1 => (24.0, 30.0),
                    2 => (19.2, 24.96),
                    _ => (16.8, 26.88),
                };
                (size, div().text_size(px(size)).line_height(px(lh)).font_weight(FontWeight::SEMIBOLD).child(inline_text(eid(0), &[text], p)).into_any_element())
            }
            Block::Quote(lines) => (
                15.0,
                div()
                    .border_l(px(3.0))
                    .border_color(p.border)
                    .pl(px(13.5))
                    .text_color(p.muted)
                    .child(inline_text(eid(0), &lines, p))
                    .into_any_element(),
            ),
            Block::List(ordered, items) => (
                15.0,
                div()
                    .flex()
                    .flex_col()
                    .gap(px(3.75))
                    .children(items.iter().enumerate().map(|(k, it)| {
                        let marker = if ordered { format!("{}.", k + 1) } else { "\u{2022}".to_string() };
                        div()
                            .flex()
                            .items_start()
                            .child(div().w(px(21.0)).flex_none().flex().justify_end().pr(px(6.0)).child(marker))
                            .child(div().flex_1().min_w(px(0.0)).child(inline_text(eid(k), std::slice::from_ref(it), p)))
                    }))
                    .into_any_element(),
            ),
            Block::Code(code) => (
                15.0,
                div()
                    .rounded_token(Radius::Control)
                    .bg(p.surface_secondary)
                    .px(px(15.0))
                    .py_token(Space::M)
                    .font_family("Consolas")
                    .text_size(px(12.75))
                    .child(code)
                    .into_any_element(),
            ),
        };
        col = col.child(if bi == 0 { div().child(el) } else { div().mt(px(size * 0.6)).child(el) });
    }
    col
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_follow_md_to_html() {
        let md = "# Título\nUna línea\nOtra\n\n- uno\n* dos\n1. primero\n2) segundo\n> cita\n> sigue\n```\nlet x = 1;\n```\nfinal";
        assert_eq!(
            blocks(md),
            vec![
                Block::Heading(1, "Título".into()),
                Block::Para(vec!["Una línea".into(), "Otra".into()]),
                Block::List(false, vec!["uno".into(), "dos".into()]),
                Block::List(true, vec!["primero".into(), "segundo".into()]),
                Block::Quote(vec!["cita".into(), "sigue".into()]),
                Block::Code("let x = 1;".into()),
                Block::Para(vec!["final".into()]),
            ]
        );
        // `#` sin espacio o cuatro `#` no son título; un guion sin espacio no es lista.
        assert_eq!(blocks("#nada\n#### cuatro\n-x"), vec![Block::Para(vec!["#nada".into(), "#### cuatro".into(), "-x".into()])]);
        assert_eq!(blocks(""), Vec::<Block>::new());
        assert_eq!(blocks("a\r\nb"), vec![Block::Para(vec!["a".into(), "b".into()])]);
    }

    #[test]
    fn inline_follows_inline_to_html() {
        let (t, runs) = inline("Hola **fuerte** y *suave* con `x*y` ~~no~~ <u>sub</u>");
        assert_eq!(t, "Hola fuerte y suave con x*y no sub");
        let style = |txt: &str| runs.iter().find(|(r, _)| &t[r.clone()] == txt).map(|(_, s)| s.clone()).unwrap();
        assert!(style("fuerte").bold);
        assert!(style("suave").italic);
        assert!(style("x*y").code);
        assert!(style("no").strike);
        assert!(style("sub").underline);

        // Enlaces: solo http(s), mailto y tel.
        let (t, runs) = inline("[web](https://schwarck.dev) y [mal](javascript:alert)");
        assert_eq!(t, "web y [mal](javascript:alert)");
        assert_eq!(runs[0].1.link.as_deref(), Some("https://schwarck.dev"));
        assert_eq!(&t[runs[0].0.clone()], "web");

        // La barra invertida protege el signo; `snake_case` y `2*3*4` no son cursiva.
        let (t, runs) = inline(r"\*no\* snake_case_name 2*3*4");
        assert_eq!(t, "*no* snake_case_name 2*3*4");
        assert!(runs.is_empty());

        // Cada línea va por su cuenta: la negrita no cruza el salto.
        let (t, runs) = inline_lines(&["**a".into(), "b**".into(), "*c*".into()]);
        assert_eq!(t, "**a\nb**\nc");
        assert_eq!(runs.len(), 1);
        assert_eq!(&t[runs[0].0.clone()], "c");

        // `_cursiva_` y negrita dentro de un enlace.
        let (t, runs) = inline("_hola_ [**web**](https://a.b)");
        assert_eq!(t, "hola web");
        assert!(runs[0].1.italic);
        assert!(runs[1].1.bold && runs[1].1.link.is_some());
    }
}
