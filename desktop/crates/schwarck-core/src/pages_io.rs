//! Páginas: traer contenido de fuera (`paginasIO.js`). Convierte Markdown y HTML (lo que exportan
//! Notion, Google Docs, Obsidian o cualquier web al copiar) en bloques de página, saca el título de
//! un archivo y decide qué vídeos se pueden incrustar.

use crate::models::Page;
use crate::pages::{Token, absolute, b_checked, b_kind, b_str, b_text, block, find_page, page_by_title, page_title, table_rows, tokens};
use crate::work::Work;
use serde_json::{Value, json};

fn is_web(u: &str) -> bool {
    let u = u.trim().to_lowercase();
    u.starts_with("http://") || u.starts_with("https://")
}

/// `\p{Extended_Pictographic}`: los emojis y pictogramas (aproximado por sus bloques de Unicode).
fn is_pictographic(c: char) -> bool {
    matches!(c as u32,
        0x00A9 | 0x00AE | 0x203C | 0x2049 | 0x2122 | 0x2139 | 0x2194..=0x2199 | 0x21A9..=0x21AA | 0x231A..=0x231B | 0x2328 | 0x23CF
        | 0x23E9..=0x23F3 | 0x23F8..=0x23FA | 0x24C2 | 0x25AA..=0x25AB | 0x25B6 | 0x25C0 | 0x25FB..=0x25FE | 0x2600..=0x27BF
        | 0x2934..=0x2935 | 0x2B05..=0x2B07 | 0x2B1B..=0x2B1C | 0x2B50 | 0x2B55 | 0x3030 | 0x303D | 0x3297 | 0x3299 | 0x1F000..=0x1FAFF)
}

/// `EMOJI_START`: un emoji al principio (con su `FE0F`) seguido de espacio, y el resto.
fn emoji_start(text: &str) -> Option<(String, String)> {
    let mut chars = text.chars();
    let first = chars.next()?;
    if !is_pictographic(first) {
        return None;
    }
    let mut emoji = first.to_string();
    let mut rest = chars.as_str();
    if let Some(r) = rest.strip_prefix('\u{FE0F}') {
        emoji.push('\u{FE0F}');
        rest = r;
    }
    if !rest.starts_with(char::is_whitespace) {
        return None;
    }
    Some((emoji, rest.trim_start().to_string()))
}

fn with(mut b: Value, key: &str, v: Value) -> Value {
    b[key] = v;
    b
}

/* ── Markdown → bloques ────────────────────────────────────────────────── */

fn cells(line: &str) -> Vec<String> {
    let t = line.trim();
    let t = t.strip_prefix('|').unwrap_or(t);
    let t = t.strip_suffix('|').unwrap_or(t);
    t.split('|').map(|c| c.trim().to_string()).collect()
}

fn is_fence(line: &str) -> bool {
    let t = line.trim_start();
    t.starts_with("```") || t.starts_with("~~~")
}

/// `^(#{1,6})\s+(.*?)\s*#*\s*$`: el nivel y el texto.
fn heading(line: &str) -> Option<(usize, String)> {
    let n = line.chars().take_while(|c| *c == '#').count();
    if !(1..=6).contains(&n) {
        return None;
    }
    let rest = &line[n..];
    if !rest.starts_with(char::is_whitespace) {
        return None;
    }
    let text = rest.trim().trim_end_matches('#').trim_end();
    Some((n, text.to_string()))
}

/// `^\s*([-*_])(\s*\1){2,}\s*$`.
fn is_rule(line: &str) -> bool {
    let t: Vec<char> = line.chars().filter(|c| !c.is_whitespace()).collect();
    t.len() >= 3 && matches!(t[0], '-' | '*' | '_') && t.iter().all(|c| *c == t[0])
}

/// `^\s*[-*+]\s+(.*)$`: lo que va tras la viñeta.
fn bullet(line: &str) -> Option<&str> {
    let t = line.trim_start();
    let rest = t.strip_prefix(['-', '*', '+'])?;
    rest.starts_with(char::is_whitespace).then(|| rest.trim_start())
}

/// `^\s*\d+[.)]\s+(.*)$`.
fn numbered(line: &str) -> Option<&str> {
    let t = line.trim_start();
    let digits = t.chars().take_while(char::is_ascii_digit).count();
    if digits == 0 {
        return None;
    }
    let rest = t[digits..].strip_prefix(['.', ')'])?;
    rest.starts_with(char::is_whitespace).then(|| rest.trim_start())
}

/// `^\s*!\[alt\](<url> "título")\s*$`.
fn image(line: &str) -> Option<(String, String)> {
    let t = line.trim();
    let rest = t.strip_prefix("![")?;
    let close = rest.find(']')?;
    let alt = &rest[..close];
    let rest = rest[close + 1..].strip_prefix('(')?;
    let inner = rest.strip_suffix(')')?.trim();
    let inner = inner.strip_prefix('<').unwrap_or(inner);
    let url: String = inner.chars().take_while(|c| !c.is_whitespace() && *c != '>' && *c != ')').collect();
    (!url.is_empty()).then(|| (alt.to_string(), url))
}

fn is_table_row(line: &str) -> bool {
    let t = line.trim();
    t.len() >= 2 && t.starts_with('|') && t.ends_with('|')
}

/// `^\s*\|?\s*:?-{2,}`: la línea de debajo de la cabecera.
fn is_table_rule(line: &str) -> bool {
    let t = line.trim_start();
    let t = t.strip_prefix('|').unwrap_or(t).trim_start();
    let t = t.strip_prefix(':').unwrap_or(t);
    t.starts_with("--")
}

fn table_block(rows: Vec<Vec<String>>, header: bool) -> Value {
    let width = rows.iter().map(Vec::len).max().unwrap_or(0);
    let rows: Vec<Vec<String>> = rows.into_iter().map(|mut r| {
        r.resize(width, String::new());
        r
    }).collect();
    with(with(block("table", ""), "rows", json!(rows)), "header", json!(header))
}

/// `mdToBlocks`: Markdown (con tablas, pendientes, citas, código e imágenes) en bloques.
pub fn md_to_blocks(md: &str) -> Vec<Value> {
    let text = md.replace("\r\n", "\n").replace('\r', "\n");
    let lines: Vec<&str> = text.split('\n').collect();
    let mut out: Vec<Value> = Vec::new();
    let mut para: Vec<&str> = Vec::new();
    let flush = |para: &mut Vec<&str>, out: &mut Vec<Value>| {
        let t = para.join("\n");
        let t = t.trim();
        if !t.is_empty() {
            out.push(block("p", t));
        }
        para.clear();
    };
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        if is_fence(line) {
            flush(&mut para, &mut out);
            let mut code: Vec<&str> = Vec::new();
            i += 1;
            while i < lines.len() && !is_fence(lines[i]) {
                code.push(lines[i]);
                i += 1;
            }
            i += 1;
            out.push(block("code", &code.join("\n")));
            continue;
        }
        if line.trim().is_empty() {
            flush(&mut para, &mut out);
            i += 1;
            continue;
        }
        if let Some((n, t)) = heading(line) {
            flush(&mut para, &mut out);
            out.push(block(if n == 1 { "h1" } else if n == 2 { "h2" } else { "h3" }, &t));
            i += 1;
            continue;
        }
        if is_rule(line) {
            flush(&mut para, &mut out);
            out.push(block("divider", ""));
            i += 1;
            continue;
        }
        if let Some(rest) = bullet(line) {
            flush(&mut para, &mut out);
            let todo = rest.strip_prefix('[').and_then(|r| {
                let mark = r.chars().next()?;
                let after = r[mark.len_utf8()..].strip_prefix(']')?;
                (matches!(mark, ' ' | 'x' | 'X') && after.starts_with(char::is_whitespace)).then(|| (mark != ' ', after.trim_start()))
            });
            out.push(match todo {
                Some((checked, t)) => with(block("todo", t), "checked", json!(checked)),
                None => block("bullet", rest),
            });
            i += 1;
            continue;
        }
        if let Some(rest) = numbered(line) {
            flush(&mut para, &mut out);
            out.push(block("number", rest));
            i += 1;
            continue;
        }
        if line.trim_start().starts_with('>') {
            flush(&mut para, &mut out);
            let mut quote: Vec<String> = Vec::new();
            while i < lines.len() && lines[i].trim_start().starts_with('>') {
                let q = &lines[i].trim_start()[1..];
                quote.push(q.strip_prefix(' ').unwrap_or(q).to_string());
                i += 1;
            }
            let t = quote.join("\n");
            let t = t.trim();
            out.push(match emoji_start(t) {
                Some((emoji, rest)) => with(block("callout", &rest), "emoji", json!(emoji)),
                None => block("quote", t),
            });
            continue;
        }
        if let Some((alt, url)) = image(line) {
            flush(&mut para, &mut out);
            // Las imágenes con ruta relativa (las de una exportación) no se pueden ver aquí.
            out.push(if is_web(&url) {
                with(block("image", &alt), "url", json!(url))
            } else {
                block("p", &if alt.is_empty() { "Imagen".to_string() } else { format!("Imagen: {alt}") })
            });
            i += 1;
            continue;
        }
        if is_table_row(line) && lines.get(i + 1).is_some_and(|l| is_table_rule(l)) {
            flush(&mut para, &mut out);
            let mut rows = vec![cells(line)];
            i += 2;
            while i < lines.len() && is_table_row(lines[i]) {
                rows.push(cells(lines[i]));
                i += 1;
            }
            out.push(table_block(rows, true));
            continue;
        }
        para.push(line);
        i += 1;
    }
    flush(&mut para, &mut out);
    out
}

/* ── HTML → bloques ────────────────────────────────────────────────────── */

/// Un nodo del documento: etiqueta (vacía en el texto), atributos, texto e hijos.
#[derive(Debug, Default, Clone)]
pub struct Node {
    pub tag: String,
    pub attrs: Vec<(String, String)>,
    pub text: String,
    pub children: Vec<Node>,
}

impl Node {
    fn attr(&self, name: &str) -> Option<&str> {
        self.attrs.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str())
    }
    fn elements(&self) -> impl Iterator<Item = &Node> {
        self.children.iter().filter(|c| !c.tag.is_empty())
    }
    /// `querySelectorAll(tag)`: los descendientes con esa etiqueta, en orden.
    fn find_all<'a>(&'a self, tag: &str, out: &mut Vec<&'a Node>) {
        for c in &self.children {
            if c.tag == tag {
                out.push(c);
            }
            c.find_all(tag, out);
        }
    }
    fn find(&self, tag: &str) -> Option<&Node> {
        let mut v = Vec::new();
        self.find_all(tag, &mut v);
        v.into_iter().next()
    }
    /// `textContent`.
    fn text_content(&self) -> String {
        if self.tag.is_empty() {
            return self.text.clone();
        }
        self.children.iter().map(Node::text_content).collect()
    }
}

const VOID: [&str; 14] = ["br", "hr", "img", "input", "meta", "link", "area", "base", "col", "embed", "source", "track", "wbr", "param"];
const RAW: [&str; 4] = ["script", "style", "title", "textarea"];
const CLOSES_P: [&str; 21] = [
    "p", "h1", "h2", "h3", "h4", "h5", "h6", "ul", "ol", "table", "div", "blockquote", "pre", "hr", "figure", "details", "section", "article",
    "header", "footer", "aside",
];

fn decode_entities(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        let after = &rest[i + 1..];
        let end = after.find(';').filter(|e| *e <= 10);
        let decoded = end.and_then(|e| {
            let name = &after[..e];
            let c = match name {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" | "#39" => Some('\''),
                "nbsp" => Some(' '),
                _ if name.starts_with("#x") || name.starts_with("#X") => u32::from_str_radix(&name[2..], 16).ok().and_then(char::from_u32),
                _ if name.starts_with('#') => name[1..].parse::<u32>().ok().and_then(char::from_u32),
                _ => None,
            };
            c.map(|c| (c, e))
        });
        match decoded {
            Some((c, e)) => {
                out.push(c);
                rest = &after[e + 1..];
            }
            None => {
                out.push('&');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

fn parse_attrs(s: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        while i < chars.len() && (chars[i].is_whitespace() || chars[i] == '/') {
            i += 1;
        }
        let start = i;
        while i < chars.len() && !chars[i].is_whitespace() && chars[i] != '=' && chars[i] != '/' {
            i += 1;
        }
        if start == i {
            break;
        }
        let name: String = chars[start..i].iter().collect::<String>().to_lowercase();
        while i < chars.len() && chars[i].is_whitespace() {
            i += 1;
        }
        let mut value = String::new();
        if i < chars.len() && chars[i] == '=' {
            i += 1;
            while i < chars.len() && chars[i].is_whitespace() {
                i += 1;
            }
            if i < chars.len() && (chars[i] == '"' || chars[i] == '\'') {
                let q = chars[i];
                i += 1;
                let vs = i;
                while i < chars.len() && chars[i] != q {
                    i += 1;
                }
                value = chars[vs..i].iter().collect();
                i += 1;
            } else {
                let vs = i;
                while i < chars.len() && !chars[i].is_whitespace() {
                    i += 1;
                }
                value = chars[vs..i].iter().collect();
            }
        }
        out.push((name, decode_entities(&value)));
    }
    out
}

/// Un analizador de HTML pequeño y tolerante (lo justo para lo que se copia o se exporta).
pub fn parse_html(html: &str) -> Node {
    let mut stack: Vec<Node> = vec![Node { tag: "#root".into(), ..Default::default() }];
    let close_top = |stack: &mut Vec<Node>| {
        if stack.len() > 1 {
            let n = stack.pop().unwrap_or_default();
            if let Some(parent) = stack.last_mut() {
                parent.children.push(n);
            }
        }
    };
    let mut rest = html;
    while !rest.is_empty() {
        let Some(lt) = rest.find('<') else {
            let t = decode_entities(rest);
            if let Some(top) = stack.last_mut() {
                top.children.push(Node { text: t, ..Default::default() });
            }
            break;
        };
        if lt > 0 {
            let t = decode_entities(&rest[..lt]);
            if let Some(top) = stack.last_mut() {
                top.children.push(Node { text: t, ..Default::default() });
            }
        }
        rest = &rest[lt..];
        if let Some(r) = rest.strip_prefix("<!--") {
            rest = r.find("-->").map_or("", |e| &r[e + 3..]);
            continue;
        }
        if rest.starts_with("<!") || rest.starts_with("<?") {
            rest = rest.find('>').map_or("", |e| &rest[e + 1..]);
            continue;
        }
        let Some(gt) = rest.find('>') else { break };
        let inner = &rest[1..gt];
        rest = &rest[gt + 1..];
        if let Some(name) = inner.strip_prefix('/') {
            let name = name.trim().to_lowercase();
            if stack.iter().skip(1).any(|n| n.tag == name) {
                while stack.len() > 1 {
                    let done = stack.last().is_some_and(|n| n.tag == name);
                    close_top(&mut stack);
                    if done {
                        break;
                    }
                }
            }
            continue;
        }
        let name_end = inner.find(|c: char| c.is_whitespace() || c == '/').unwrap_or(inner.len());
        let tag = inner[..name_end].to_lowercase();
        if tag.is_empty() {
            continue;
        }
        let attrs = parse_attrs(&inner[name_end..]);
        let self_closing = inner.trim_end().ends_with('/');
        // Cierres implícitos: un bloque cierra el párrafo abierto; un `li`, `tr`, `td` o `th`, el suyo.
        if CLOSES_P.contains(&tag.as_str()) && stack.last().is_some_and(|n| n.tag == "p") {
            close_top(&mut stack);
        }
        if tag == "li" && stack.last().is_some_and(|n| n.tag == "li") {
            close_top(&mut stack);
        }
        if (tag == "td" || tag == "th") && stack.last().is_some_and(|n| n.tag == "td" || n.tag == "th") {
            close_top(&mut stack);
        }
        if tag == "tr" {
            while stack.last().is_some_and(|n| n.tag == "td" || n.tag == "th" || n.tag == "tr") {
                close_top(&mut stack);
            }
        }
        let node = Node { tag: tag.clone(), attrs, ..Default::default() };
        if RAW.contains(&tag.as_str()) {
            let end = format!("</{tag}");
            let lower = rest.to_lowercase();
            let stop = lower.find(&end).unwrap_or(rest.len());
            let mut n = node;
            n.children.push(Node { text: decode_entities(&rest[..stop]), ..Default::default() });
            rest = &rest[stop..];
            rest = rest.find('>').map_or("", |e| &rest[e + 1..]);
            if let Some(top) = stack.last_mut() {
                top.children.push(n);
            }
            continue;
        }
        if self_closing || VOID.contains(&tag.as_str()) {
            if let Some(top) = stack.last_mut() {
                top.children.push(node);
            }
        } else {
            stack.push(node);
        }
    }
    while stack.len() > 1 {
        close_top(&mut stack);
    }
    stack.pop().unwrap_or_default()
}

/// `inlineMd`: el texto de un nodo con su formato en Markdown.
fn inline_md(node: &Node) -> String {
    let mut s = String::new();
    for n in &node.children {
        if n.tag.is_empty() {
            // `textContent.replace(/\s+/g, ' ')`: cada tramo de espacios, uno solo.
            let mut space = false;
            for c in n.text.chars() {
                if c.is_whitespace() {
                    if !space {
                        s.push(' ');
                    }
                    space = true;
                } else {
                    s.push(c);
                    space = false;
                }
            }
            continue;
        }
        let inner = inline_md(n);
        let t = inner.trim();
        match n.tag.as_str() {
            "br" => s.push('\n'),
            "strong" | "b" if !t.is_empty() => s.push_str(&format!("**{t}**")),
            "em" | "i" if !t.is_empty() => s.push_str(&format!("*{t}*")),
            "s" | "del" | "strike" if !t.is_empty() => s.push_str(&format!("~~{t}~~")),
            "code" if !t.is_empty() => s.push_str(&format!("`{t}`")),
            "a" if n.attr("href").is_some_and(is_web) => {
                let href = n.attr("href").unwrap_or("");
                if !t.is_empty() && t != href {
                    s.push_str(&format!("[{t}]({href})"));
                } else {
                    s.push_str(href);
                }
            }
            "img" | "script" | "style" => {}
            _ => s.push_str(&inner),
        }
    }
    s
}

fn text_of(n: &Node) -> String {
    let md = inline_md(n);
    let mut out = String::new();
    for (i, line) in md.split('\n').enumerate() {
        if i > 0 {
            out.push('\n');
        }
        out.push_str(line.trim_end_matches([' ', '\t']));
    }
    out.trim().to_string()
}

const BLOCK_TAGS: [&str; 25] = [
    "p", "h1", "h2", "h3", "h4", "h5", "h6", "ul", "ol", "li", "blockquote", "pre", "hr", "img", "table", "figure", "details", "div", "section", "article",
    "main", "header", "footer", "aside", "body",
];

fn walk(node: &Node, out: &mut Vec<Value>) {
    for n in &node.children {
        if n.tag.is_empty() {
            let t = n.text.trim();
            if !t.is_empty() {
                out.push(block("p", t));
            }
            continue;
        }
        let tag = n.tag.as_str();
        if ["script", "style", "meta", "link", "title", "head", "noscript"].contains(&tag) {
            continue;
        }
        match tag {
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                let t = text_of(n);
                if !t.is_empty() {
                    out.push(block(if tag == "h1" { "h1" } else if tag == "h2" { "h2" } else { "h3" }, &t));
                }
            }
            "p" => {
                let mut imgs = Vec::new();
                n.find_all("img", &mut imgs);
                let t = text_of(n);
                if !t.is_empty() {
                    out.push(block("p", &t));
                }
                for img in imgs.into_iter().filter(|i| i.attr("src").is_some_and(is_web)) {
                    out.push(with(block("image", img.attr("alt").unwrap_or("")), "url", json!(img.attr("src").unwrap_or(""))));
                }
            }
            "ul" | "ol" => {
                for li in n.elements().filter(|c| c.tag == "li") {
                    let has_box = li.elements().any(|c| c.tag == "input" && c.attr("type") == Some("checkbox"))
                        || li.elements().any(|c| c.tag == "label" && c.elements().any(|x| x.tag == "input" && x.attr("type") == Some("checkbox")));
                    let checked = li
                        .elements()
                        .chain(li.elements().filter(|c| c.tag == "label").flat_map(|l| l.elements()))
                        .any(|c| c.tag == "input" && c.attrs.iter().any(|(k, _)| k == "checked"));
                    let mut own = li.clone();
                    own.children.retain(|c| c.tag != "ul" && c.tag != "ol");
                    let t = text_of(&own);
                    if has_box {
                        out.push(with(block("todo", &t), "checked", json!(checked)));
                    } else if !t.is_empty() {
                        out.push(block(if tag == "ol" { "number" } else { "bullet" }, &t));
                    }
                    for nested in li.elements().filter(|c| c.tag == "ul" || c.tag == "ol") {
                        walk(&Node { tag: "#wrap".into(), children: vec![nested.clone()], ..Default::default() }, out);
                    }
                }
            }
            "blockquote" => {
                let t = text_of(n);
                if !t.is_empty() {
                    out.push(match emoji_start(&t) {
                        Some((emoji, rest)) => with(block("callout", &rest), "emoji", json!(emoji)),
                        None => block("quote", &t),
                    });
                }
            }
            "pre" => {
                let t = n.text_content();
                out.push(block("code", t.strip_suffix('\n').unwrap_or(&t)));
            }
            "hr" => out.push(block("divider", "")),
            "img" => {
                if n.attr("src").is_some_and(is_web) {
                    out.push(with(block("image", n.attr("alt").unwrap_or("")), "url", json!(n.attr("src").unwrap_or(""))));
                }
            }
            "table" => {
                let mut trs = Vec::new();
                n.find_all("tr", &mut trs);
                let rows: Vec<Vec<String>> = trs.iter().map(|tr| tr.elements().filter(|c| c.tag == "th" || c.tag == "td").map(text_of).collect()).collect();
                if rows.iter().any(|r| !r.is_empty()) {
                    out.push(table_block(rows, n.find("th").is_some()));
                }
            }
            "details" => {
                let summary = n.elements().find(|c| c.tag == "summary");
                let title = summary.map(text_of).unwrap_or_default();
                let mut rest = n.clone();
                rest.children.retain(|c| c.tag != "summary");
                out.push(with(with(block("toggle", &title), "body", json!(text_of(&rest))), "open", json!(false)));
            }
            "figure" => {
                let img = n.find("img");
                let cap = n.find("figcaption");
                match img.filter(|i| i.attr("src").is_some_and(is_web)) {
                    Some(img) => {
                        let text = cap.map(text_of).unwrap_or_else(|| img.attr("alt").unwrap_or("").to_string());
                        out.push(with(block("image", &text), "url", json!(img.attr("src").unwrap_or(""))));
                    }
                    None if !n.text_content().trim().is_empty() => walk(n, out),
                    None => {}
                }
            }
            _ if n.elements().any(|c| BLOCK_TAGS.contains(&c.tag.as_str())) => walk(n, out),
            _ => {
                let t = text_of(n);
                if !t.is_empty() {
                    out.push(block("p", &t));
                }
            }
        }
    }
}

/// `htmlToBlocks`: HTML (una exportación o lo que se copia de una web) en bloques.
pub fn html_to_blocks(html: &str) -> Vec<Value> {
    let root = parse_html(html);
    let body = root.find("body").cloned().unwrap_or(root);
    let mut out = Vec::new();
    walk(&body, &mut out);
    out
}

/// `takeTitle`: si el primer bloque es un título, pasa a ser el título de la página.
pub fn take_title(blocks: &mut Vec<Value>, fallback: &str) -> String {
    if blocks.first().is_some_and(|b| crate::pages::b_kind(b) == "h1" && !crate::pages::b_text(b).trim().is_empty()) {
        return crate::pages::b_text(&blocks.remove(0)).trim().to_string();
    }
    fallback.to_string()
}

/// `readPageFile`: un archivo (.md, .txt, .html) en título y bloques. El nombre pierde su
/// extensión y el código de 32 letras que añade Notion al exportar.
pub fn read_page_file(file_name: &str, raw: &str) -> (String, Vec<Value>) {
    let mut name = match file_name.rfind('.') {
        Some(i) if i > 0 => file_name[..i].to_string(),
        _ => file_name.to_string(),
    };
    if let Some((head, tail)) = name.rsplit_once(char::is_whitespace)
        && tail.len() == 32
        && tail.chars().all(|c| c.is_ascii_hexdigit())
    {
        name = head.to_string();
    }
    let name = name.trim().to_string();
    let lower = file_name.to_lowercase();
    let start = raw.trim_start().to_lowercase();
    let is_html = lower.ends_with(".html")
        || lower.ends_with(".htm")
        || ["<!doctype", "<html", "<body", "<div", "<p", "<h1"].iter().any(|t| start.starts_with(t));
    let mut blocks = if is_html { html_to_blocks(raw) } else { md_to_blocks(raw) };
    let html_title = if is_html { parse_html(raw).find("title").map(|t| t.text_content().trim().to_string()).unwrap_or_default() } else { String::new() };
    let title = take_title(&mut blocks, if html_title.is_empty() { &name } else { &html_title });
    (title, blocks)
}

/// Lo que se pega en un bloque: si parece Markdown (varias líneas, títulos, listas, citas,
/// código o tablas), sus bloques; si no, nada (se pega como texto).
pub fn paste_blocks(plain: &str) -> Option<Vec<Value>> {
    let t = plain.trim_start();
    let looks = plain.contains('\n')
        || heading(t).is_some()
        || bullet(t).is_some()
        || numbered(t).is_some()
        || t.starts_with("> ")
        || t.starts_with("```")
        || t.starts_with('|');
    if !looks {
        return None;
    }
    let list = md_to_blocks(plain);
    (list.len() > 1 || list.first().is_some_and(|b| crate::pages::b_kind(b) != "p")).then_some(list)
}

/* ── Vídeos ────────────────────────────────────────────────────────────── */

/// La parte de una dirección: el servidor (sin `www.` ni `m.`), la ruta y la consulta.
fn url_parts(url: &str) -> Option<(String, String, String)> {
    let u = url.trim();
    let lower = u.to_lowercase();
    let rest = if lower.starts_with("https://") { &u[8..] } else if lower.starts_with("http://") { &u[7..] } else { return None };
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let host = rest[..end].to_lowercase();
    let host = host.strip_prefix("www.").or_else(|| host.strip_prefix("m.")).unwrap_or(&host).to_string();
    let after = &rest[end..];
    let after = after.split('#').next().unwrap_or("");
    let (path, query) = after.split_once('?').unwrap_or((after, ""));
    (!host.is_empty()).then(|| (host, path.to_string(), query.to_string()))
}

/// `hostOf`: el servidor de una dirección, sin `www.`.
pub fn host_of(url: &str) -> String {
    url_parts(url).map_or_else(|| url.to_string(), |(h, _, _)| h)
}

/// `embedUrl`: la dirección para incrustar un vídeo de YouTube, Vimeo o Loom (o nada).
pub fn embed_url(url: &str) -> Option<String> {
    let (host, path, query) = url_parts(url)?;
    if host == "youtu.be" {
        let id = path.trim_start_matches('/');
        return (!id.is_empty()).then(|| format!("https://www.youtube-nocookie.com/embed/{id}"));
    }
    if host.ends_with("youtube.com") {
        let from_query = query.split('&').find_map(|kv| kv.strip_prefix("v=")).filter(|v| !v.is_empty()).map(String::from);
        let from_path = || {
            let segs: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
            segs.windows(2).find(|w| matches!(w[0], "embed" | "shorts" | "live")).map(|w| w[1].to_string())
        };
        return from_query.or_else(from_path).map(|id| format!("https://www.youtube-nocookie.com/embed/{id}"));
    }
    if host == "vimeo.com" {
        let id = path.split('/').find(|s| !s.is_empty())?;
        return (id.chars().all(|c| c.is_ascii_digit())).then(|| format!("https://player.vimeo.com/video/{id}"));
    }
    if host == "loom.com" {
        let segs: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
        return segs.windows(2).find(|w| w[0] == "share" && w[1].chars().all(|c| c.is_ascii_alphanumeric())).map(|w| format!("https://www.loom.com/embed/{}", w[1]));
    }
    None
}

/// El nombre del sitio de un vídeo, para la tarjeta.
pub fn video_site(url: &str) -> &'static str {
    let host = host_of(url);
    if host == "youtu.be" || host.ends_with("youtube.com") {
        "YouTube"
    } else if host == "vimeo.com" {
        "Vimeo"
    } else if host == "loom.com" {
        "Loom"
    } else {
        "Vídeo"
    }
}

/// `safeHttpHref`: solo direcciones `http(s)` con servidor.
pub fn safe_http_href(raw: &str) -> Option<String> {
    url_parts(raw).map(|_| raw.trim().to_string())
}

/// `sizeText`: «1,2 MB», «340 KB» o «900 B».
pub fn size_text(n: f64) -> String {
    if n > 1_048_576.0 {
        format!("{:.1} MB", n / 1_048_576.0)
    } else if n > 1024.0 {
        format!("{} KB", (n / 1024.0).round())
    } else if n > 0.0 {
        format!("{n} B")
    } else {
        String::new()
    }
}

/* ── Imprimir o PDF (`printPage`) ──────────────────────────────────────── */

fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
    out
}

/// El texto con sus marcas (`Inline`): negritas, cursivas, tachados, código y enlaces.
fn inline_html(text: &str, w: &Work, pages: &[Page]) -> String {
    let mut out = String::new();
    for t in tokens(text) {
        match t {
            Token::Text(s) => out.push_str(&esc(s).replace('\n', "<br>")),
            Token::Code(s) => out.push_str(&format!("<code>{}</code>", esc(s))),
            Token::Bold(s) => out.push_str(&format!("<strong>{}</strong>", esc(s))),
            Token::Em(s) => out.push_str(&format!("<em>{}</em>", esc(s))),
            Token::Strike(s) => out.push_str(&format!("<s>{}</s>", esc(s))),
            Token::MdLink { label, href } => match safe_http_href(href) {
                Some(h) => out.push_str(&format!("<a href=\"{}\">{}</a>", esc(&h), esc(label))),
                None => out.push_str(&esc(label)),
            },
            Token::Url(u) => out.push_str(&format!("<a href=\"{0}\">{0}</a>", esc(u))),
            Token::Page(title) => {
                let shown = page_by_title(pages, title).map(page_title).unwrap_or_else(|| title.to_string());
                out.push_str(&format!("<span class=\"chip\">{}</span>", esc(&shown)));
            }
            Token::Task(key) => {
                let shown = w.tasks.iter().find(|t| w.task_key(t) == key).map(|t| format!("{key} {}", t.title)).unwrap_or_else(|| key.to_string());
                out.push_str(&format!("<span class=\"chip\">{}</span>", esc(&shown)));
            }
            Token::Doc(number) => out.push_str(&format!("<span class=\"chip\">{}</span>", esc(number))),
        }
    }
    out
}

const PRINT_CSS: &str = "\
@page{margin:18mm 16mm}\
*{box-sizing:border-box}\
body{margin:0 auto;max-width:720px;padding:32px 24px;font-family:Inter,'Segoe UI',system-ui,sans-serif;font-size:16.25px;line-height:1.5;color:#18181b;background:#fff}\
.cover{display:block;width:100%;height:208px;object-fit:cover;border-radius:24px;margin-bottom:24px;-webkit-print-color-adjust:exact;print-color-adjust:exact}\
h1.title{font-size:36px;line-height:1.15;font-weight:700;margin:0 0 16px}\
h1,h2,h3{margin:24px 0 4px}\
h1{font-size:30px;line-height:1.25;font-weight:700}\
h2{font-size:24px;line-height:1.375;font-weight:600;margin-top:20px}\
h3{font-size:18px;line-height:1.375;font-weight:600;margin-top:12px}\
p{margin:2px 0;min-height:1em}\
ul,ol{margin:2px 0;padding-left:26px}\
li{margin:2px 0}\
ul.todo{list-style:none;padding-left:0}\
ul.todo li{display:flex;gap:8px;align-items:flex-start}\
ul.todo input{margin-top:5px}\
li.done{color:#71717a;text-decoration:line-through}\
blockquote{margin:6px 0;padding:2px 0 2px 16px;border-left:3px solid #d4d4d8;font-style:italic}\
.callout{margin:6px 0;padding:12px 16px;border-radius:16px;background:#f4f4f5}\
pre{margin:6px 0;padding:12px 16px;border-radius:16px;background:#f4f4f5;font-family:Consolas,monospace;font-size:13px;line-height:1.625;white-space:pre-wrap}\
code{font-family:Consolas,monospace;font-size:.88em;background:#f4f4f5;border-radius:6px;padding:1px 4px}\
pre code{background:none;padding:0}\
hr{border:0;border-top:1px solid #e4e4e7;margin:16px 0}\
img{max-width:100%;border-radius:16px}\
figure{margin:8px 0}figcaption{font-size:12px;color:#71717a;margin-top:4px}\
table{border-collapse:separate;border-spacing:0;border:1px solid #e4e4e7;border-radius:12px;overflow:hidden;font-size:14px;margin:6px 0;width:100%}\
td,th{padding:8px 10px;text-align:left;vertical-align:top;border-bottom:1px solid #e4e4e7;border-right:1px solid #e4e4e7}\
tr:last-child td,tr:last-child th{border-bottom:0}td:last-child,th:last-child{border-right:0}\
th{background:#f4f4f5;font-weight:600}\
details{margin:4px 0}summary{font-weight:500}\
details .body{margin-left:12px;border-left:2px solid #e4e4e7;padding:4px 0 0 16px}\
.card{display:block;margin:6px 0;padding:10px 12px;border:1px solid #e4e4e7;border-radius:16px;color:inherit;text-decoration:none}\
.card b{display:block;font-size:14px}.card span{font-size:12px;color:#71717a}\
.toc{margin:6px 0;padding:8px 12px;border-radius:16px;background:#f4f4f5;font-size:14px}\
.toc div{padding:2px 0}.toc .h2{padding-left:20px}.toc .h3{padding-left:32px;color:#71717a}\
.chip{border-radius:8px;background:#f4f4f5;padding:0 6px;font-size:.88em;font-weight:500}\
a{color:#0485f7}\
";

/// `CoverArt`: la imagen subida o el color (`coverBg`).
fn cover_html(cover: &Value) -> Option<String> {
    if !cover.is_object() {
        return None;
    }
    if let Some(url) = cover.get("url").and_then(Value::as_str).filter(|u| !u.is_empty()) {
        return Some(format!("<img class=\"cover\" src=\"{}\" alt=\"\">", esc(&absolute(url))));
    }
    let c = cover.get("color").and_then(Value::as_str).filter(|c| !c.is_empty()).unwrap_or("sky");
    let bg = if c == "sky" {
        "linear-gradient(160deg, #cfe9f8 0%, #e6f3fb 55%, #fff6e6 100%)".to_string()
    } else {
        format!("linear-gradient(140deg, {0}, color-mix(in srgb, {0} 62%, #000))", esc(c))
    };
    Some(format!("<div class=\"cover\" style=\"background:{bg}\"></div>"))
}

/// La página lista para imprimir o guardar en PDF: el título, la portada y sus bloques (sin
/// asas, menús ni botones, como `print:hidden` en la web).
pub fn to_print_html(page: &Page, w: &Work, pages: &[Page]) -> String {
    let title = page_title(page);
    let mut body = String::new();
    if let Some(cover) = cover_html(&page.cover) {
        body.push_str(&cover);
    }
    body.push_str(&format!("<h1 class=\"title\">{}</h1>", esc(&title)));
    // Las listas seguidas van juntas.
    let mut open: Option<&'static str> = None;
    let close = |body: &mut String, open: &mut Option<&'static str>| {
        if let Some(tag) = open.take() {
            body.push_str(if tag == "ol" { "</ol>" } else { "</ul>" });
        }
    };
    for b in &page.blocks {
        let kind = b_kind(b);
        let t = b_text(b);
        let list = match kind {
            "bullet" => Some("ul"),
            "number" => Some("ol"),
            "todo" => Some("todo"),
            _ => None,
        };
        if list != open {
            close(&mut body, &mut open);
            if let Some(tag) = list {
                body.push_str(match tag {
                    "ol" => "<ol>",
                    "todo" => "<ul class=\"todo\">",
                    _ => "<ul>",
                });
                open = Some(tag);
            }
        }
        let text = inline_html(t, w, pages);
        let url = b_str(b, "url");
        match kind {
            "h1" | "h2" | "h3" => body.push_str(&format!("<{kind}>{text}</{kind}>")),
            "bullet" | "number" => body.push_str(&format!("<li>{text}</li>")),
            "todo" => {
                let on = b_checked(b);
                body.push_str(&format!(
                    "<li{}><input type=\"checkbox\" disabled{}><span>{text}</span></li>",
                    if on { " class=\"done\"" } else { "" },
                    if on { " checked" } else { "" }
                ));
            }
            "quote" => body.push_str(&format!("<blockquote>{text}</blockquote>")),
            "callout" => body.push_str(&format!("<div class=\"callout\">{text}</div>")),
            "code" => body.push_str(&format!("<pre><code>{}</code></pre>", esc(t))),
            "divider" => body.push_str("<hr>"),
            "image" => {
                if !url.is_empty() {
                    let cap = if t.is_empty() { String::new() } else { format!("<figcaption>{text}</figcaption>") };
                    body.push_str(&format!("<figure><img src=\"{}\" alt=\"{}\">{cap}</figure>", esc(&absolute(url)), esc(t)));
                }
            }
            "toggle" => {
                let inner = inline_html(b_str(b, "body"), w, pages);
                body.push_str(&format!("<details open><summary>{text}</summary><div class=\"body\">{inner}</div></details>"));
            }
            "table" => {
                let rows = table_rows(b);
                let header = b.get("header").and_then(Value::as_bool).unwrap_or(false);
                let cols = rows.iter().map(Vec::len).max().unwrap_or(0);
                if cols > 0 {
                    body.push_str("<table>");
                    for (r, row) in rows.iter().enumerate() {
                        let cell = if header && r == 0 { "th" } else { "td" };
                        body.push_str("<tr>");
                        for c in 0..cols {
                            let v = row.get(c).map(String::as_str).unwrap_or("");
                            body.push_str(&format!("<{cell}>{}</{cell}>", esc(v).replace('\n', "<br>")));
                        }
                        body.push_str("</tr>");
                    }
                    body.push_str("</table>");
                }
            }
            "bookmark" => {
                if let Some(href) = safe_http_href(url) {
                    let name = if t.is_empty() { host_of(&href) } else { t.to_string() };
                    body.push_str(&format!("<a class=\"card\" href=\"{0}\"><b>{1}</b><span>{0}</span></a>", esc(&href), esc(&name)));
                }
            }
            "video" => {
                if let Some(href) = safe_http_href(url) {
                    let name = if t.is_empty() { format!("Vídeo de {}", video_site(&href)) } else { t.to_string() };
                    body.push_str(&format!("<a class=\"card\" href=\"{0}\"><b>{1}</b><span>{0}</span></a>", esc(&href), esc(&name)));
                }
            }
            "file" => {
                if !url.is_empty() {
                    let href = absolute(url);
                    let name = if t.is_empty() { "Documento.pdf" } else { t };
                    let size = size_text(b.get("size").and_then(Value::as_f64).unwrap_or(0.0));
                    let sub = if size.is_empty() { "PDF".to_string() } else { format!("PDF · {size}") };
                    body.push_str(&format!("<a class=\"card\" href=\"{}\"><b>{}</b><span>{}</span></a>", esc(&href), esc(name), esc(&sub)));
                }
            }
            "toc" => {
                let heads: Vec<&Value> = page.blocks.iter().filter(|x| matches!(b_kind(x), "h1" | "h2" | "h3") && !b_text(x).trim().is_empty()).collect();
                if !heads.is_empty() {
                    body.push_str("<nav class=\"toc\">");
                    for h in heads {
                        body.push_str(&format!("<div class=\"{}\">{}</div>", b_kind(h), esc(b_text(h))));
                    }
                    body.push_str("</nav>");
                }
            }
            "link" => {
                let target = b_str(b, "target");
                let id = b_str(b, "ref");
                let line = match target {
                    "page" => find_page(pages, id).map(page_title),
                    "task" => w.task(id).map(|t| format!("{} {}", w.task_key(t), t.title)),
                    "doc" => w.doc(id).map(|d| d.number.clone()),
                    _ => None,
                };
                if let Some(l) = line {
                    body.push_str(&format!("<div class=\"card\"><b>{}</b></div>", esc(&l)));
                }
            }
            _ => body.push_str(&format!("<p>{text}</p>")),
        }
    }
    close(&mut body, &mut open);
    format!(
        "<!DOCTYPE html><html lang=\"es\"><head><meta charset=\"utf-8\"><title>{}</title><style>{PRINT_CSS}</style></head><body>{body}<script>addEventListener('load',()=>setTimeout(()=>print(),250))</script></body></html>",
        esc(&title)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(list: &[Value]) -> Vec<String> {
        list.iter().map(|b| format!("{}:{}", b_kind(b), b_text(b))).collect()
    }

    #[test]
    fn markdown_reads_like_md_to_blocks() {
        let md = "# Acta\n\nUn párrafo\nde dos líneas\n\n## Temas ##\n- uno\n* [x] hecho\n- [ ] falta\n2) dos\n> \u{1F4A1} Ojo\n> sigue\n> Cita\n\n---\n```\nlet a = 1;\n```\n![logo](https://x.com/a.png)\n![rel](img/a.png)\n| A | B |\n|---|:--|\n| 1 | 2 | 3 |";
        let b = md_to_blocks(md);
        assert_eq!(
            kinds(&b),
            [
                "h1:Acta",
                "p:Un párrafo\nde dos líneas",
                "h2:Temas",
                "bullet:uno",
                "todo:hecho",
                "todo:falta",
                "number:dos",
                "callout:Ojo\nsigue\nCita",
                "divider:",
                "code:let a = 1;",
                "image:logo",
                "p:Imagen: rel",
                "table:",
            ]
        );
        assert!(b_checked(&b[4]) && !b_checked(&b[5]));
        assert_eq!(b_str(&b[7], "emoji"), "\u{1F4A1}");
        assert_eq!(b[12]["rows"], json!([["A", "B", ""], ["1", "2", "3"]]));
        assert_eq!(b[12]["header"], json!(true));
    }

    #[test]
    fn html_reads_like_html_to_blocks() {
        let html = "<!doctype html><html><head><title>Guía</title><style>p{}</style></head><body>\
            <h1>Uno</h1><p>Hola <b>mundo</b> y <a href=\"https://a.com\">web</a><br>fin<img src=\"https://x.com/i.png\" alt=\"foto\"></p>\
            <ul><li><input type=\"checkbox\" checked> listo</li><li>punto<ul><li>dentro</li></ul></li></ul>\
            <ol><li>primero</ol><blockquote>&quot;cita&quot; &amp; más</blockquote><pre>a\n  b\n</pre><hr>\
            <table><tr><th>A</th><th>B</th></tr><tr><td>1</td></tr></table>\
            <details><summary>Más</summary><p>oculto</p></details><div><span>suelto</span></div><p>sin cerrar<p>otro</body></html>";
        let b = html_to_blocks(html);
        assert_eq!(
            kinds(&b),
            [
                "h1:Uno",
                "p:Hola **mundo** y [web](https://a.com)\nfin",
                "image:foto",
                "todo:listo",
                "bullet:punto",
                "bullet:dentro",
                "number:primero",
                "quote:\"cita\" & más",
                "code:a\n  b",
                "divider:",
                "table:",
                "toggle:Más",
                "p:suelto",
                "p:sin cerrar",
                "p:otro",
            ]
        );
        assert!(b_checked(&b[3]));
        assert_eq!(b[10]["rows"], json!([["A", "B"], ["1", ""]]));
        assert_eq!(b_str(&b[11], "body"), "oculto");
        let (title, rest) = read_page_file("Guía 0123456789abcdef0123456789abcdef.html", html);
        assert_eq!(title, "Uno");
        assert_eq!(b_kind(&rest[0]), "p");
        let (t2, _) = read_page_file("Notas de reunión.md", "Texto");
        assert_eq!(t2, "Notas de reunión");
    }

    #[test]
    fn print_html_has_title_lists_and_no_scripts_from_text() {
        let mut page = Page::default();
        page.title = "Plan <A>".into();
        page.blocks = vec![
            block("h1", "Uno"),
            block("bullet", "a **b**"),
            block("bullet", "c"),
            json!({"id": "t1", "kind": "todo", "text": "hecho", "checked": true}),
            block("p", "<script>x</script>"),
            json!({"id": "tb", "kind": "table", "text": "", "rows": [["A", "B"], ["1", "2"]], "header": true}),
        ];
        let w = Work::new(&[], &[], &[], &[], &[], &Default::default());
        let html = to_print_html(&page, &w, &[]);
        assert!(html.contains("<title>Plan &lt;A&gt;</title>"));
        assert!(html.contains("<ul><li>a <strong>b</strong></li><li>c</li></ul>"));
        assert!(html.contains("<li class=\"done\"><input type=\"checkbox\" disabled checked><span>hecho</span></li>"));
        assert!(html.contains("&lt;script&gt;x&lt;/script&gt;"));
        assert!(html.contains("<tr><th>A</th><th>B</th></tr><tr><td>1</td><td>2</td></tr>"));
        assert_eq!(html.matches("<script>").count(), 1);
    }

    #[test]
    fn videos_links_and_pastes() {
        assert_eq!(embed_url("https://www.youtube.com/watch?v=abc123&t=4").as_deref(), Some("https://www.youtube-nocookie.com/embed/abc123"));
        assert_eq!(embed_url("https://youtu.be/xyz").as_deref(), Some("https://www.youtube-nocookie.com/embed/xyz"));
        assert_eq!(embed_url("https://m.youtube.com/shorts/s1").as_deref(), Some("https://www.youtube-nocookie.com/embed/s1"));
        assert_eq!(embed_url("https://vimeo.com/76979871").as_deref(), Some("https://player.vimeo.com/video/76979871"));
        assert_eq!(embed_url("https://vimeo.com/canal"), None);
        assert_eq!(embed_url("https://www.loom.com/share/a1b2c3").as_deref(), Some("https://www.loom.com/embed/a1b2c3"));
        assert_eq!(embed_url("https://example.com/v.mp4"), None);
        assert_eq!(video_site("https://youtu.be/x"), "YouTube");
        assert_eq!(host_of("https://www.notion.so/x"), "notion.so");
        assert_eq!(safe_http_href("ftp://x"), None);
        assert_eq!(size_text(2_500_000.0), "2.4 MB");
        assert_eq!(size_text(2048.0), "2 KB");
        assert!(paste_blocks("una línea").is_none());
        assert_eq!(paste_blocks("- a\n- b").map(|l| l.len()), Some(2));
        assert_eq!(paste_blocks("## Título").map(|l| b_kind(&l[0]).to_string()).as_deref(), Some("h2"));
    }
}
