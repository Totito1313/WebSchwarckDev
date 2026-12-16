//! `RichText` de `src/ui/pro/RichText.jsx`: la tarjeta `rounded-3xl bg-surface` con la barra de
//! formato (deshacer, negrita, cursiva, subrayado, tachado, código, títulos, cita, bloque de código,
//! listas, enlace, limpiar y borrar), el texto y el pie con «Se guarda como texto con formato» y la
//! cuenta de caracteres y palabras. Lo que se guarda es el mismo Markdown pequeño de la web
//! (`markdown.js`); aquí se escribe tal cual y cada botón pone o quita sus marcas.

use crate::SchwarckApp;
use gpui::{
    AnyElement, AppContext, Context, Div, ElementId, Entity, FontWeight, InteractiveElement, IntoElement, MouseButton, ParentElement,
    Stateful, StatefulInteractiveElement, Styled, Window, div, px,
};
use gpui_component::input::{Input, InputState, Textarea, TextareaState};
use schwarck_ui::*;
use std::ops::Range;

/// Lo que hace cada botón de la barra.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RichCmd {
    Undo,
    Redo,
    Bold,
    Italic,
    Underline,
    Strike,
    Code,
    H1,
    H2,
    H3,
    Quote,
    CodeBlock,
    Ul,
    Ol,
    Link,
    Clear,
    ClearAll,
}

/* ── Marcas sobre el texto (sin interfaz, con pruebas) ───────────────────── */

fn floor(s: &str, i: usize) -> usize {
    let mut i = i.min(s.len());
    while !s.is_char_boundary(i) {
        i -= 1;
    }
    i
}

/// `**negrita**` y compañía: envuelve lo elegido (o deja el cursor entre las marcas); si ya estaba
/// envuelto, las quita.
pub fn wrap(text: &str, sel: Range<usize>, open: &str, close: &str) -> (String, Range<usize>) {
    let (a, b) = (floor(text, sel.start), floor(text, sel.end.max(sel.start)));
    let before = &text[..a];
    let after = &text[b..];
    if a < b && before.ends_with(open) && after.starts_with(close) {
        let out = format!("{}{}{}", &before[..before.len() - open.len()], &text[a..b], &after[close.len()..]);
        return (out, a - open.len()..b - open.len());
    }
    let inner = &text[a..b];
    if inner.len() >= open.len() + close.len() && inner.starts_with(open) && inner.ends_with(close) {
        let bare = &inner[open.len()..inner.len() - close.len()];
        return (format!("{before}{bare}{after}"), a..a + bare.len());
    }
    let out = format!("{before}{open}{inner}{close}{after}");
    (out, a + open.len()..b + open.len())
}

/// El prefijo de bloque que ya tiene una línea (`# `, `> `, `- `, `1. `…).
fn block_prefix(line: &str) -> usize {
    let t = line.trim_start();
    let lead = line.len() - t.len();
    for p in ["### ", "## ", "# ", "> ", "- ", "* "] {
        if t.starts_with(p) {
            return lead + p.len();
        }
    }
    let digits = t.chars().take_while(|c| c.is_ascii_digit()).count();
    if digits > 0 {
        let rest = &t[digits..];
        if rest.starts_with(". ") || rest.starts_with(") ") {
            return lead + digits + 2;
        }
    }
    0
}

/// Títulos, cita y listas: cada línea tocada lleva el prefijo (las numeradas, 1., 2., 3.); si todas lo
/// tenían, se quita. El bloque de código va entre dos líneas ```` ``` ````.
pub fn block(text: &str, sel: Range<usize>, cmd: RichCmd) -> (String, Range<usize>) {
    let a = floor(text, sel.start);
    let b = floor(text, sel.end.max(a));
    let start = text[..a].rfind('\n').map_or(0, |i| i + 1);
    let end = text[b..].find('\n').map_or(text.len(), |i| b + i);
    let lines: Vec<&str> = text[start..end].split('\n').collect();
    let body: String = if cmd == RichCmd::CodeBlock {
        let fenced = lines.len() >= 2 && lines[0].trim_start().starts_with("```") && lines[lines.len() - 1].trim() == "```";
        if fenced { lines[1..lines.len() - 1].join("\n") } else { format!("```\n{}\n```", lines.join("\n")) }
    } else {
        let want = |i: usize| -> String {
            match cmd {
                RichCmd::H1 => "# ".into(),
                RichCmd::H2 => "## ".into(),
                RichCmd::H3 => "### ".into(),
                RichCmd::Quote => "> ".into(),
                RichCmd::Ul => "- ".into(),
                _ => format!("{}. ", i + 1),
            }
        };
        let has = |l: &str, i: usize| {
            let t = l.trim_start();
            match cmd {
                RichCmd::Ol => block_prefix(l) > 0 && t.chars().next().is_some_and(|c| c.is_ascii_digit()),
                RichCmd::Ul => t.starts_with("- ") || t.starts_with("* "),
                _ => t.starts_with(&want(i)) && (cmd != RichCmd::H1 || !t.starts_with("## ")) && (cmd != RichCmd::H2 || !t.starts_with("### ")),
            }
        };
        let all = lines.iter().enumerate().all(|(i, l)| has(l, i));
        lines
            .iter()
            .enumerate()
            .map(|(i, l)| {
                let bare = &l[block_prefix(l)..];
                if all { bare.to_string() } else { format!("{}{bare}", want(i)) }
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    let out = format!("{}{body}{}", &text[..start], &text[end..]);
    (out, start..start + body.len())
}

/// «Limpiar el formato»: quita las marcas en línea de lo elegido.
pub fn strip_inline(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '[' {
            // `[texto](dirección)` → `texto`.
            if let Some(close) = chars[i + 1..].iter().position(|&x| x == ']').map(|j| i + 1 + j)
                && chars.get(close + 1) == Some(&'(')
                && let Some(end) = chars[close + 2..].iter().position(|&x| x == ')').map(|j| close + 2 + j)
            {
                out.extend(&chars[i + 1..close]);
                i = end + 1;
                continue;
            }
        }
        if c == '<' {
            let rest: String = chars[i..chars.len().min(i + 4)].iter().collect();
            if rest.starts_with("<u>") {
                i += 3;
                continue;
            }
            if rest.starts_with("</u>") {
                i += 4;
                continue;
            }
        }
        if matches!(c, '*' | '_' | '~' | '`') {
            i += 1;
            continue;
        }
        out.push(c);
        i += 1;
    }
    out
}

/// `mdToText`: el texto sin marcas (para contar).
pub fn md_to_text(md: &str) -> String {
    let mut s = String::new();
    let mut in_code = false;
    for line in md.split('\n') {
        if line.trim_start().starts_with("```") {
            in_code = !in_code;
            s.push(' ');
            continue;
        }
        if in_code {
            continue;
        }
        let bare = &line[block_prefix(line)..];
        s.push_str(&strip_inline(bare).replace(['#', '>'], ""));
        s.push('\n');
    }
    s.trim().to_string()
}

/// La cuenta del pie: caracteres y palabras del texto visible, con los espacios juntos.
pub fn stats(md: &str) -> (usize, usize) {
    let text = md_to_text(md).split_whitespace().collect::<Vec<_>>().join(" ");
    let chars = text.chars().count();
    (chars, if text.is_empty() { 0 } else { text.split(' ').count() })
}

/* ── La tarjeta ──────────────────────────────────────────────────────────── */

/// El enlace que se está poniendo: en qué editor y sobre qué parte del texto.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct LinkDraft {
    pub editor: &'static str,
    pub sel: Range<usize>,
}

/// `Tool`: `isIconOnly size="sm" variant="ghost"` de `size-8 rounded-lg`; encendido, `bg-accent/15 text-accent`.
fn tool(id: String, content: AnyElement, p: Palette) -> Stateful<Div> {
    let hover = p.surface_tertiary;
    div()
        .id(ElementId::Name(id.into()))
        .size(px(32.0))
        .flex_none()
        .rounded_token(Radius::Sm)
        .flex()
        .items_center()
        .justify_center()
        .text_color(p.fg)
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(content)
        .ripple(ripple_color(p), 8.0)
}

fn sep(p: Palette) -> Div {
    div().mx(px(4.0)).h(px(20.0)).w(px(1.0)).flex_none().bg(p.separator)
}

/// El editor entero. `key` distingue sus botones (`desc`, `page`…); `area` es su texto.
pub fn rich_text(
    app: &SchwarckApp,
    key: &'static str,
    area: &Entity<TextareaState>,
    min_h: f32,
    p: Palette,
    cx: &mut Context<SchwarckApp>,
) -> Div {
    let btn = |cmd: RichCmd, ico: Option<IconName>, text: &'static str, cx: &mut Context<SchwarckApp>| -> AnyElement {
        let content = match ico {
            Some(i) => icon(i, 16.0, p.fg).into_any_element(),
            None => div().text_xs().font_weight(FontWeight::SEMIBOLD).child(text).into_any_element(),
        };
        let area = area.clone();
        tool(format!("rt-{key}-{cmd:?}"), content, p)
            .on_click(cx.listener(move |this, _ev, window, cx| this.rich_cmd(key, &area, cmd, window, cx)))
            .into_any_element()
    };
    let toolbar = div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(2.0))
        .border_b_1()
        .border_color(p.separator)
        .px_token(Space::S)
        .py(px(6.0))
        .child(btn(RichCmd::Undo, Some(IconName::ArrowRotateLeft), "", cx))
        .child(btn(RichCmd::Redo, Some(IconName::ArrowRotateRight), "", cx))
        .child(sep(p))
        .child(btn(RichCmd::Bold, Some(IconName::Bold), "", cx))
        .child(btn(RichCmd::Italic, Some(IconName::Italic), "", cx))
        .child(btn(RichCmd::Underline, Some(IconName::Underline), "", cx))
        .child(btn(RichCmd::Strike, Some(IconName::Strikethrough), "", cx))
        .child(btn(RichCmd::Code, Some(IconName::Code), "", cx))
        .child(sep(p))
        .child(btn(RichCmd::H1, None, "H1", cx))
        .child(btn(RichCmd::H2, None, "H2", cx))
        .child(btn(RichCmd::H3, None, "H3", cx))
        .child(btn(RichCmd::Quote, Some(IconName::QuoteOpen), "", cx))
        .child(btn(RichCmd::CodeBlock, None, "{ }", cx))
        .child(sep(p))
        .child(btn(RichCmd::Ul, Some(IconName::ListUl), "", cx))
        .child(btn(RichCmd::Ol, Some(IconName::ListOl), "", cx))
        .child(btn(RichCmd::Link, Some(IconName::Link), "", cx))
        .child(
            div()
                .ml_auto()
                .flex()
                .items_center()
                .gap(px(2.0))
                .child(btn(RichCmd::Clear, Some(IconName::BroomMotion), "", cx))
                .child(btn(RichCmd::ClearAll, Some(IconName::TrashBin), "", cx)),
        );

    let mut card = div()
        .w_full()
        .min_w(px(0.0))
        .flex()
        .flex_col()
        .overflow_hidden()
        .rounded_token(Radius::Panel)
        .bg(p.surface)
        .shadow(p.surface_shadow())
        .child(toolbar);

    // El formulario del enlace (`border-b bg-surface-secondary px-3 py-2`).
    if app.rich_link.as_ref().is_some_and(|l| l.editor == key) {
        let input = Input::new(&app.rich_link_url).appearance(false).px_token(Space::M).py(px(6.0)).size_full();
        let field = hero_field_group(input.into_any_element(), app.focused_input == Some(app.rich_link_url.entity_id()), false, p);
        card = card.child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_token(Space::S)
                .border_b_1()
                .border_color(p.separator)
                .bg(p.surface_secondary)
                .px_token(Space::M)
                .py_token(Space::S)
                .child(icon(IconName::Link, 16.0, p.muted))
                .child(div().flex_1().min_w(px(160.0)).child(field))
                .child(
                    hero_button(ElementId::Name(format!("rt-{key}-put").into()), "Poner", BtnVariant::Primary, p)
                        .on_click(cx.listener(|this, _ev, window, cx| this.rich_apply_link(window, cx))),
                )
                .child(hero_button(ElementId::Name(format!("rt-{key}-cancel").into()), "Cancelar", BtnVariant::Ghost, p).on_click(cx.listener(
                    |this, _ev, _w, cx| {
                        this.rich_link = None;
                        cx.notify();
                    },
                )))
                .child(div().w_full().text_xs().text_color(p.muted).child("Déjalo vacío para quitar el enlace.")),
        );
    }

    let value = area.read(cx).value().to_string();
    let (chars, words) = stats(&value);
    card.child(
        div()
            .px(px(20.0))
            .py_token(Space::L)
            .min_h(px(min_h))
            .text_sm()
            .child(Textarea::new(area).appearance(false)),
    )
    .child(
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap_token(Space::M)
            .border_t_1()
            .border_color(p.separator)
            .px(px(20.0))
            .py_token(Space::S)
            .text_xs()
            .text_color(p.muted)
            .child("Se guarda como texto con formato")
            .child(format!("{chars} caracteres, {words} palabras")),
    )
}

impl SchwarckApp {
    /// Lo que hace cada botón de la barra sobre el texto y lo elegido.
    pub fn rich_cmd(&mut self, key: &'static str, area: &Entity<TextareaState>, cmd: RichCmd, window: &mut Window, cx: &mut Context<Self>) {
        area.update(cx, |s, cx| s.focus(window, cx));
        let (text, sel) = {
            let s = area.read(cx);
            (s.value().to_string(), s.selected_range())
        };
        let next = match cmd {
            RichCmd::Undo => {
                window.dispatch_action(Box::new(gpui_component::input::Undo), cx);
                None
            }
            RichCmd::Redo => {
                window.dispatch_action(Box::new(gpui_component::input::Redo), cx);
                None
            }
            RichCmd::Bold => Some(wrap(&text, sel, "**", "**")),
            RichCmd::Italic => Some(wrap(&text, sel, "*", "*")),
            RichCmd::Underline => Some(wrap(&text, sel, "<u>", "</u>")),
            RichCmd::Strike => Some(wrap(&text, sel, "~~", "~~")),
            RichCmd::Code => Some(wrap(&text, sel, "`", "`")),
            RichCmd::H1 | RichCmd::H2 | RichCmd::H3 | RichCmd::Quote | RichCmd::CodeBlock | RichCmd::Ul | RichCmd::Ol => Some(block(&text, sel, cmd)),
            RichCmd::Link => {
                self.rich_link = Some(LinkDraft { editor: key, sel });
                self.rich_link_url.update(cx, |s, cx| s.set_value("https://", window, cx));
                self.rich_link_url.update(cx, |s, cx| s.focus(window, cx));
                cx.notify();
                None
            }
            RichCmd::Clear => {
                if sel.start < sel.end {
                    let (a, b) = (floor(&text, sel.start), floor(&text, sel.end));
                    let bare = strip_inline(&text[a..b]);
                    Some((format!("{}{bare}{}", &text[..a], &text[b..]), a..a + bare.len()))
                } else {
                    None
                }
            }
            RichCmd::ClearAll => Some((String::new(), 0..0)),
        };
        if let Some((out, range)) = next {
            area.update(cx, |s, cx| {
                s.replace_all(out, window, cx);
                s.set_selected_range(range, cx);
            });
            self.rich_changed(key, cx);
        }
    }

    /// «Poner»: `[texto](dirección)`; vacía, quita el enlace de lo elegido.
    pub fn rich_apply_link(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(draft) = self.rich_link.take() else { return };
        let Some(area) = self.rich_area(draft.editor) else { return };
        let url = self.rich_link_url.read(cx).value().trim().to_string();
        let text = area.read(cx).value().to_string();
        let (a, b) = (floor(&text, draft.sel.start), floor(&text, draft.sel.end.max(draft.sel.start)));
        let picked = &text[a..b];
        let replaced = if url.is_empty() || url == "https://" {
            strip_inline(picked)
        } else {
            format!("[{}]({url})", if picked.is_empty() { url.as_str() } else { picked })
        };
        let out = format!("{}{replaced}{}", &text[..a], &text[b..]);
        area.update(cx, |s, cx| {
            s.replace_all(out, window, cx);
            s.set_selected_range(a..a + replaced.len(), cx);
            s.focus(window, cx);
        });
        self.rich_changed(draft.editor, cx);
    }

    /// El texto de cada editor.
    pub fn rich_area(&self, key: &str) -> Option<Entity<TextareaState>> {
        match key {
            "task-desc" => Some(self.task_in.desc.clone()),
            _ => None,
        }
    }

    /// Un cambio hecho con la barra se guarda como si se hubiera escrito.
    fn rich_changed(&mut self, key: &str, cx: &mut Context<Self>) {
        if key == "task-desc" {
            self.save_task_desc(cx);
        }
        cx.notify();
    }
}

/// El campo de la dirección del enlace (`autoFocus`, Intro pone el enlace).
pub fn link_input(window: &mut Window, cx: &mut Context<SchwarckApp>) -> Entity<InputState> {
    let st = cx.new(|cx| InputState::new(window, cx));
    cx.subscribe_in(&st, window, |this, _st, ev: &gpui_component::input::InputEvent, window, cx| match ev {
        gpui_component::input::InputEvent::PressEnter { .. } => this.rich_apply_link(window, cx),
        _ => cx.notify(),
    })
    .detach();
    st
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inline_marks_wrap_and_unwrap() {
        assert_eq!(wrap("hola mundo", 5..10, "**", "**"), ("hola **mundo**".into(), 7..12));
        assert_eq!(wrap("hola **mundo**", 7..12, "**", "**"), ("hola mundo".into(), 5..10));
        assert_eq!(wrap("hola **mundo**", 5..14, "**", "**"), ("hola mundo".into(), 5..10));
        assert_eq!(wrap("ab", 1..1, "<u>", "</u>"), ("a<u></u>b".into(), 4..4));
    }

    #[test]
    fn blocks_prefix_each_line_and_toggle() {
        assert_eq!(block("uno\ndos", 0..7, RichCmd::Ol).0, "1. uno\n2. dos");
        assert_eq!(block("1. uno\n2. dos", 0..3, RichCmd::Ol).0, "uno\n2. dos");
        assert_eq!(block("- uno", 2..2, RichCmd::H2).0, "## uno");
        assert_eq!(block("## uno", 0..0, RichCmd::H2).0, "uno");
        assert_eq!(block("### uno", 0..0, RichCmd::H1).0, "# uno");
        assert_eq!(block("a\nb", 0..3, RichCmd::CodeBlock).0, "```\na\nb\n```");
        assert_eq!(block("```\na\n```", 0..9, RichCmd::CodeBlock).0, "a");
    }

    #[test]
    fn text_and_stats_follow_md_to_text() {
        assert_eq!(strip_inline("**Hola** [web](https://x.com) <u>ya</u>"), "Hola web ya");
        assert_eq!(md_to_text("# Título\n- uno\n```\ncódigo\n```"), "Título\nuno");
        assert_eq!(stats("# Hola  mundo\n\n- dos"), (14, 3));
        assert_eq!(stats(""), (0, 0));
    }
}
