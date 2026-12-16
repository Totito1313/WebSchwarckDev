//! El editor de facturas, cotizaciones, propuestas y recibos (`src/ui/negocio/editor/Editor.jsx`).
//!
//! Como en la web, el editor tiene tres piezas:
//! - esta (`Editor.jsx`): el estado del documento abierto, la barra de cristal fija de arriba (tipo,
//!   estado, cliente, proyecto, moneda, paneles, imprimir y la acción principal con su menú), el
//!   buscador flotante de cliente y proyecto (`PointPicker`) y los `ConfirmDialog`;
//! - la hoja interactiva (`doc_sheet.rs`, `Hoja.jsx` + `sheet.css`), que se edita escribiendo sobre ella;
//! - los paneles de la derecha (`doc_panels.rs`, `Paneles.jsx`): Personalizar, Compartir y Pagos.
//!
//! El documento se edita entero como JSON (el `doc` mutable de la web): escribir lo guarda con un
//! pequeño retardo y repinta las cifras («touch»); un cambio de estructura (añadir una línea, quitar
//! un impuesto…) lo guarda al momento y vuelve a montar la hoja («change» → «redraw»).

use crate::{ModalKind, SchwarckApp, Section, documents, forms};
use gpui::prelude::FluentBuilder;
use gpui::AppContext;
use gpui::{
    Anchor, AnchoredPositionMode, AnyElement, App, Bounds, Context, Div, Edges, ElementId, Entity, Focusable, FontWeight, Hsla,
    InteractiveElement, IntoElement, KeyDownEvent, MouseButton, ParentElement, Pixels, SharedString, Stateful,
    StatefulInteractiveElement, Styled, Subscription, TextAlign, Window, anchored, canvas, deferred, div, point, px, relative,
    size,
};
use gpui_base::input::{Input as FlatInput, InputEditorStyle, Textarea as FlatTextarea};
use gpui_component::input::{Input, InputEvent, InputState, TextareaState};
use schwarck_core::editor::{self as ed, Settings};
use schwarck_core::models::{CatalogItem, DocRecord, money};
use schwarck_ui::*;
use serde_json::{Value, json};
use std::cell::Cell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::time::Duration;

/// `PANEL_KEY` (`negocio-editor-panel`): el panel que se dejó abierto la última vez.
pub const PANEL_KEY: &str = "ui:editor-panel:v1";
/// `WIDE = (min-width: 1280px)`: el panel va al lado de la hoja; si no, en una hoja desde abajo.
pub const WIDE: f32 = 1280.0;
/// `lg:` de Tailwind: la barra lleva todo y desaparece la barra flotante de abajo.
pub const LG: f32 = 1024.0;

/// `TITLE` de `Hoja.jsx:46`.
pub fn title_of(kind: &str) -> &'static str {
    match kind {
        "invoice" => "Factura",
        "quote" => "Cotización",
        "receipt" => "Recibo",
        "proposal" => "Propuesta",
        _ => "Documento",
    }
}

/* ── Estado ────────────────────────────────────────────────────────────── */

/// Los paneles del editor (`panels` de `Editor.jsx:254` ampliado con Plantillas, Bloques y Orden).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EdPanel {
    Templates,
    Blocks,
    Order,
    Style,
    Share,
    Pay,
}

impl EdPanel {
    pub fn key(self) -> &'static str {
        match self {
            EdPanel::Templates => "templates",
            EdPanel::Blocks => "blocks",
            EdPanel::Order => "order",
            EdPanel::Style => "style",
            EdPanel::Share => "share",
            EdPanel::Pay => "pay",
        }
    }

    fn from_key(k: &str) -> Option<Self> {
        match k {
            "templates" => Some(EdPanel::Templates),
            "blocks" => Some(EdPanel::Blocks),
            "order" => Some(EdPanel::Order),
            "style" => Some(EdPanel::Style),
            "share" => Some(EdPanel::Share),
            "pay" => Some(EdPanel::Pay),
            _ => None,
        }
    }

    pub(crate) fn icon(self) -> IconName {
        match self {
            EdPanel::Templates => IconName::LayoutHeaderCellsLarge,
            EdPanel::Blocks => IconName::LayoutCellsLarge,
            EdPanel::Order => IconName::Bars,
            EdPanel::Style => IconName::Palette,
            EdPanel::Share => IconName::Link,
            EdPanel::Pay => IconName::Wallet,
        }
    }
}

/// Cómo se escribe un campo de la hoja: `Flat`, `FlatArea` o `NumIn` (con o sin decimales fijos).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EdKind {
    Text,
    Area,
    /// `NumIn`: «1.450,00».
    Amount,
    /// `NumIn whole`: «16» o «2,5».
    Whole,
}

pub enum EdEntity {
    Line(Entity<InputState>),
    Area(Entity<TextareaState>),
}

/// Un campo plano montado en la hoja, por su ruta JSON (`/items/0/name`).
pub struct EdField {
    pub ent: EdEntity,
    pub kind: EdKind,
    _sub: Subscription,
}

/// Los menús flotantes del editor (`Dropdown` de la barra y `PointMenu` de la hoja).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EdMenu {
    Type,
    Template,
    Currency,
    More,
    /// El asa de una línea.
    Line(usize),
    /// «Elegir forma de cobro».
    Pay,
    /// El «⋮» de una sección del pie.
    Section(usize),
    AddBlock,
    /// El `select` de la moneda de la equivalencia.
    EquivCur,
    /// El `select` de la fuente de la tasa.
    RateSource,
    /// El calendario de una fecha de la hoja (`issueDate`, `dueDate`, `validUntil`).
    Date(&'static str),
}

/// Lo que busca el `PointPicker` abierto.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EdPick {
    Customer,
    Project,
    Catalog,
    Library,
    Hours,
}

/// El `ConfirmDialog` abierto.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EdAsk {
    Delete,
    Template(&'static str),
    UserTemplate(String, String),
    Unshare,
    DeletePayment(String),
}

/// «App del cliente» en Compartir (`PortalPublish`): mirándolo, lo que se vio o el error.
#[derive(Debug, Clone, PartialEq)]
pub enum EdPortal {
    Loading,
    Ready(schwarck_core::portal_io::DocPortal),
    Error(String),
}

/// Qué hacer cuando se guarda el formulario que se abrió desde el editor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AfterForm {
    /// `CustomerForm onSaved={(c) => change(() => setCustomer(doc, c))}`.
    Customer,
    /// `ServiceForm then: (it) => addItem(it)`.
    CatalogAdd,
    /// «Guardar en el catálogo» desde una línea (sin más).
    CatalogSave,
    /// `PayForm then: (tp) => doc.payment = snapshotPayment(tp)`.
    PayTemplate,
}

/// El editor abierto: el documento entero, los campos montados y lo que está desplegado.
pub struct DocEdit {
    pub id: Option<String>,
    pub doc: Value,
    pub settings: Settings,
    /// `ver` de la web: cambia cada vez que la hoja se vuelve a montar.
    pub ver: u64,
    pub fields: BTreeMap<String, EdField>,
    pub save_seq: u64,
    pub dirty: bool,
    /// `updatedAt` de lo último leído o guardado (para notar cambios hechos fuera del editor).
    pub stamp: String,
    pub panel: Option<EdPanel>,
    /// Panel saliente durante su animación de cierre (`380 -> 0 px`).
    pub aside_closing: Option<EdPanel>,
    pub aside_anim_seq: u64,
    pub aside_opening: bool,
    pub aside_swap_seq: u64,
    pub sheet_anim_seq: u64,
    pub blocks_tab: &'static str,
    pub templates_tab: &'static str,
    /// Arrastre dentro de «Orden de secciones»: `(is_footer, from_idx, y0, moved)`.
    pub order_drag: Option<(bool, usize, f32, bool)>,
    pub order_drop: Option<(bool, usize)>,
    pub order_bounds: Rc<std::cell::RefCell<BTreeMap<(bool, usize), Bounds<Pixels>>>>,
    pub menu: Option<EdMenu>,
    pub menu_seq: u64,
    pub pick: Option<EdPick>,
    pub pick_q: Entity<InputState>,
    pub pick_active: usize,
    pub ask: Option<EdAsk>,
    /// Compartir: la contraseña (visible, como en la web) y la caducidad elegida.
    pub share_pass: Entity<InputState>,
    pub share_days: u32,
    /// Mes que enseña el calendario de la fecha abierta.
    pub cal: (i32, u32),
    pub after_form: Option<AfterForm>,
    /// Alto medido de la barra (el hueco que deja en la columna).
    pub bar_h: Rc<Cell<f32>>,
    /// Borde de arriba de la rejilla en coordenadas del contenido, y su alto.
    pub grid_top: Rc<Cell<f32>>,
    pub grid_h: Rc<Cell<f32>>,
    pub aside_h: Rc<Cell<f32>>,
    /// Arrastre de una línea por su asa: la línea, dónde empezó y si ya se movió.
    pub drag: Option<(usize, f32, bool)>,
    pub drop_at: Option<usize>,
    pub row_bounds: Rc<std::cell::RefCell<BTreeMap<usize, Bounds<Pixels>>>>,
    /// Campo que debe recibir el foco cuando se monte (la línea o la sección nueva).
    pub pending_focus: Option<String>,
    /// Ancho medido de la hoja (para las rejillas de los bloques; de entrada, 860).
    pub sheet_w: Rc<Cell<f32>>,
    /// Ancho del carril del control deslizante del logo.
    pub logo_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    pub logo_drag: bool,
    /// El enlace en línea (`Link` dentro de un párrafo) con el ratón encima.
    pub link_hover: Option<&'static str>,
    /// «App del cliente»: de qué hoja y cliente es lo mirado (`id|cliente`) y cómo está; y si se
    /// está publicando o quitando.
    pub portal: Option<(String, EdPortal)>,
    pub portal_busy: bool,
}

impl DocEdit {
    pub fn new(window: &mut Window, cx: &mut Context<SchwarckApp>) -> Self {
        let pick_q = cx.new(|cx| InputState::new(window, cx).placeholder("Buscar…"));
        cx.subscribe_in(&pick_q, window, |this: &mut SchwarckApp, _st, ev: &InputEvent, window, cx| match ev {
            InputEvent::Change => {
                this.doc_edit.pick_active = 0;
                cx.notify();
            }
            InputEvent::PressEnter { .. } => {
                let rows = this.ed_pick_rows(cx);
                if let Some(row) = rows.get(this.doc_edit.pick_active).cloned() {
                    this.ed_pick_apply(&row.id, window, cx);
                }
            }
            _ => cx.notify(),
        })
        .detach();
        let share_pass = cx.new(|cx| InputState::new(window, cx).placeholder("Opcional"));
        cx.subscribe_in(&share_pass, window, |_this: &mut SchwarckApp, _st, _ev: &InputEvent, _window, cx| cx.notify()).detach();
        Self {
            id: None,
            doc: Value::Null,
            settings: ed::default_settings(),
            ver: 0,
            fields: BTreeMap::new(),
            save_seq: 0,
            dirty: false,
            stamp: String::new(),
            panel: None,
            aside_closing: None,
            aside_anim_seq: 0,
            aside_opening: false,
            aside_swap_seq: 0,
            sheet_anim_seq: 1,
            blocks_tab: "all",
            templates_tab: "lib",
            order_drag: None,
            order_drop: None,
            order_bounds: Rc::new(std::cell::RefCell::new(BTreeMap::new())),
            menu: None,
            menu_seq: 0,
            pick: None,
            pick_q,
            pick_active: 0,
            ask: None,
            share_pass,
            share_days: 0,
            cal: (2026, 1),
            after_form: None,
            bar_h: Rc::new(Cell::new(48.0)),
            grid_top: Rc::new(Cell::new(0.0)),
            grid_h: Rc::new(Cell::new(0.0)),
            aside_h: Rc::new(Cell::new(0.0)),
            drag: None,
            drop_at: None,
            row_bounds: Rc::new(std::cell::RefCell::new(BTreeMap::new())),
            pending_focus: None,
            sheet_w: Rc::new(Cell::new(860.0)),
            logo_bounds: Rc::new(Cell::new(None)),
            logo_drag: false,
            portal: None,
            portal_busy: false,
            link_hover: None,
        }
    }

    /// Las entradas del editor que pintan el anillo de foco HeroUI (buscador y contraseña).
    pub fn ui_inputs(&self) -> [&Entity<InputState>; 2] {
        [&self.pick_q, &self.share_pass]
    }

    /// El documento como `DocRecord` (totales y estado calculado, como `totals(doc)` / `docStatus(doc)`).
    pub fn record(&self) -> DocRecord {
        serde_json::from_value(self.doc.clone()).unwrap_or_default()
    }

    /// Un texto del documento (`doc.a.b || ''`).
    pub fn text(&self, ptr: &str) -> String {
        ed::text_of(self.doc.pointer(ptr))
    }
}

/* ── Acciones según el tipo y el estado (`actionsOf`, `Editor.jsx:143`) ── */

#[derive(Debug, Clone)]
pub struct EdAction {
    pub id: &'static str,
    pub label: String,
    pub icon: IconName,
    pub danger: bool,
    pub disabled: bool,
    pub target: Option<String>,
}

impl EdAction {
    fn new(id: &'static str, label: &str, icon: IconName) -> Self {
        Self { id, label: label.to_string(), icon, danger: false, disabled: false, target: None }
    }
}

/// Una entrada del menú «Más acciones»: una acción o el separador `'-'`.
#[derive(Debug, Clone)]
pub enum MenuNode {
    Item(EdAction),
    Sep,
}

/// `pubOf(doc)?.acceptedAt || pubOf(doc)?.declinedAt`: el cliente ya respondió desde el enlace.
fn answered(rec: &DocRecord) -> bool {
    let p = rec.extra.get("pub");
    let has = |k: &str| p.and_then(|v| v.get(k)).is_some_and(|v| !ed::text_of(Some(v)).is_empty());
    has("acceptedAt") || has("declinedAt")
}

/// `actionsOf(doc)`: la acción principal y el resto en el menú, como en el editor de siempre.
/// `exists(id)` dice si un documento sigue existiendo (`find('docs', id)`).
pub fn actions_of(rec: &DocRecord, status: &str, exists: impl Fn(&str) -> bool) -> (Option<EdAction>, Vec<MenuNode>) {
    use MenuNode::{Item, Sep};
    let dup = EdAction::new("dup", "Duplicar", IconName::Copy);
    let del = EdAction { danger: true, ..EdAction::new("delete", "Eliminar", IconName::TrashBin) };
    let send = EdAction::new("send", "Marcar como enviada", IconName::PaperPlane);
    let goinvoice = |target: &str| EdAction { target: Some(target.to_string()), ..EdAction::new("goinvoice", "Ver la factura", IconName::FileText) };
    let linked = !rec.invoice_id.is_empty() && exists(&rec.invoice_id);
    if rec.doc_type == "receipt" {
        return (linked.then(|| goinvoice(&rec.invoice_id)), vec![Item(del)]);
    }
    if rec.signable() {
        let convert = if linked { goinvoice(&rec.invoice_id) } else { EdAction::new("convert", "Convertir en factura", IconName::FileText) };
        let with_project = (!linked).then(|| EdAction::new("convert-project", "Factura y proyecto", IconName::Folder));
        let answered = answered(rec);
        let reopen = EdAction::new("reopen", "Reabrir", IconName::ArrowRotateLeft);
        let list = |items: Vec<Option<EdAction>>| -> Vec<MenuNode> {
            let mut out: Vec<MenuNode> = items.into_iter().flatten().map(Item).collect();
            out.push(Sep);
            out.push(Item(del.clone()));
            out
        };
        return match status {
            "draft" => (Some(send), list(vec![Some(convert), with_project, Some(dup)])),
            "accepted" => (Some(convert), list(vec![with_project, (!answered).then_some(reopen), Some(dup)])),
            "declined" => ((!answered).then_some(reopen), list(vec![Some(dup)])),
            _ => (
                Some(convert),
                list(vec![
                    with_project,
                    Some(EdAction::new("accepted", "Marcar como aceptada", IconName::CircleCheck)),
                    Some(EdAction::new("declined", "Marcar como rechazada", IconName::Xmark)),
                    Some(EdAction::new("draft", "Volver a borrador", IconName::ArrowRotateLeft)),
                    Some(dup),
                ]),
            ),
        };
    }
    if status == "draft" {
        return (Some(send), vec![Item(dup), Sep, Item(del)]);
    }
    if status == "void" {
        return (Some(EdAction::new("reopen", "Reactivar", IconName::ArrowRotateLeft)), vec![Item(dup), Sep, Item(del)]);
    }
    let has_payments = !rec.payments.is_empty();
    let primary = if rec.totals().due > 0.0 {
        EdAction::new("pay", "Registrar pago", IconName::CircleDollar)
    } else {
        EdAction::new("pay", "Ver pagos", IconName::Wallet)
    };
    let to_draft = EdAction {
        disabled: has_payments,
        ..EdAction::new("draft", if has_payments { "Volver a borrador (tiene pagos)" } else { "Volver a borrador" }, IconName::ArrowRotateLeft)
    };
    let void = EdAction { disabled: has_payments, ..EdAction::new("void", if has_payments { "Anular (tiene pagos)" } else { "Anular" }, IconName::Ban) };
    (Some(primary), vec![Item(to_draft), Item(void), Item(dup), Sep, Item(del)])
}

/// `menuNodes(more)` de `ContextMenu.jsx`: sin separador al principio, ni repetido, ni al final.
pub fn menu_nodes(more: &[MenuNode]) -> Vec<MenuNode> {
    let mut out: Vec<MenuNode> = Vec::new();
    for (i, n) in more.iter().enumerate() {
        if matches!(n, MenuNode::Sep) && (out.is_empty() || more.get(i + 1).is_none_or(|x| matches!(x, MenuNode::Sep))) {
            continue;
        }
        out.push(n.clone());
    }
    out
}

/// Etiqueta corta de la acción principal en ventanas estrechas (`shortPrimary`).
fn short_primary(a: &EdAction) -> String {
    match a.id {
        "send" => "Enviar".into(),
        "convert" => "A factura".into(),
        "pay" => if a.label == "Ver pagos" { "Pagos".into() } else { "Cobrar".into() },
        "goinvoice" => "Factura".into(),
        "reopen" => "Reabrir".into(),
        _ => a.label.clone(),
    }
}

/* ── Utilidades del JSON ───────────────────────────────────────────────── */

/// `obj.key = v` sobre una ruta JSON (`/items/2/price`).
pub(crate) fn set_path(doc: &mut Value, ptr: &str, v: Value) {
    let Some((parent, last)) = ptr.rsplit_once('/') else { return };
    let target = if parent.is_empty() { Some(doc) } else { doc.pointer_mut(parent) };
    match target {
        Some(Value::Object(m)) => {
            m.insert(last.to_string(), v);
        }
        Some(Value::Array(a)) => {
            if let Ok(i) = last.parse::<usize>()
                && i < a.len()
            {
                a[i] = v;
            }
        }
        _ => {}
    }
}

/// Un número como lo guardaría JS: entero si no tiene decimales.
pub(crate) fn num_value(n: f64) -> Value {
    if n.is_finite() && n.fract() == 0.0 && n.abs() < 9.0e15 { json!(n as i64) } else { json!(n) }
}

/// Lo que enseña un campo al montarse (`defaultValue`, y `show(value)` en los `NumIn`).
fn field_text(doc: &Value, ptr: &str, kind: EdKind) -> String {
    let v = doc.pointer(ptr);
    match kind {
        EdKind::Text | EdKind::Area => ed::text_of(v),
        EdKind::Amount => ed::amount_text(ed::number_of(v).unwrap_or(0.0)),
        EdKind::Whole => ed::num_text(ed::number_of(v).unwrap_or(0.0)),
    }
}

/// Campo plano sobre papel: su color de texto, marcador `#b5bbc1` y selección azul; sin márgenes propios.
fn paper_style(fg: u32) -> InputEditorStyle {
    InputEditorStyle {
        foreground: color_from_hex(fg),
        muted_foreground: color_from_hex(0xb5bbc1),
        background: Palette::white(),
        border: color_from_hex(0xe6eaee),
        selection: color_from_rgba(0x0071bc33),
        caret: color_from_hex(0x16181b),
        ..Default::default()
    }
}

/// Una fila del `PointPicker`.
#[derive(Debug, Clone)]
pub struct PickRow {
    pub id: String,
    pub label: String,
    pub sub: String,
    pub lead: PickLead,
}

#[derive(Debug, Clone)]
pub enum PickLead {
    Person(String),
    Briefcase,
    /// La foto de un servicio (o su icono, si no tiene).
    Photo(String),
    None,
}

/* ── Botones de la barra (HeroUI `Button size="sm"`) ───────────────────── */

/// `Button size="sm"`: `h-8 px-3 gap-2 rounded-3xl text-sm font-medium`, iconos `size-4`.
/// Las imágenes de una hoja: las de las líneas y las de los bloques de una propuesta (la imagen
/// suelta y las de «Trabajos»), sin repetir.
pub(crate) fn image_uris(doc: &Value) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut push = |v: Option<&Value>| {
        let t = ed::text_of(v);
        if !t.is_empty() && !out.contains(&t) {
            out.push(t);
        }
    };
    for it in doc.get("items").and_then(Value::as_array).into_iter().flatten() {
        push(it.get("image"));
    }
    for b in doc.get("blocks").and_then(Value::as_array).into_iter().flatten() {
        push(b.get("image"));
        for it in b.get("items").and_then(Value::as_array).into_iter().flatten() {
            push(it.get("image"));
        }
    }
    out
}

pub(crate) fn sm_btn(id: impl Into<ElementId>, variant: BtnVariant, icon_only: bool, p: Palette) -> Stateful<Div> {
    sm_btn_colors(id, resolve_button_colors(variant, p), icon_only, p)
}

/// `sm_btn` con sus colores ya elegidos (fondo, hover, texto y borde): el hover se pone una sola vez.
pub(crate) fn sm_btn_colors(id: impl Into<ElementId>, colors: (Hsla, Hsla, Hsla, Option<Hsla>), icon_only: bool, p: Palette) -> Stateful<Div> {
    let (bg, hover, fg, border) = colors;
    let mut b = div()
        .id(id)
        .h_control(ControlSize::Sm)
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .gap_token(Space::S)
        .rounded_full()
        .bg(bg)
        .text_color(fg)
        .text_sm()
        .font_weight(FontWeight::MEDIUM)
        .whitespace_nowrap()
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());
    b = if icon_only { b.w(px(32.0)) } else { b.px_token(Space::M) };
    if let Some(c) = border {
        b = b.border_1().border_color(c);
    }
    b.ripple(ripple_color(p), 999.0)
}

/// El color del texto de un botón (para pintar sus iconos igual).
pub(crate) fn btn_fg(variant: BtnVariant, p: Palette) -> gpui::Hsla {
    resolve_button_colors(variant, p).2
}

/* ── Menús y buscador flotantes ────────────────────────────────────────── */

/// `Dropdown.Popover` / `PointMenu`: misma estética que `schwarck_ui::Menu` (`bg-overlay`,
/// borde fino, radio `Panel`, sombra de superposición).
pub(crate) fn ed_menu_panel(min_w: f32, items: Vec<AnyElement>, p: Palette) -> Div {
    div()
        .min_w(px(min_w))
        .rounded_token(Radius::Panel)
        .bg(p.overlay)
        .border_1()
        .border_color(p.border)
        .shadow(p.overlay_shadow())
        .occlude()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .p(px(6.0))
        .flex()
        .flex_col()
        .gap(px(2.0))
        .children(items)
}

/// Coloca un panel flotante debajo de su disparador (`placement="bottom start|end"`, `offset`), con
/// `shouldFlip` y `keep_in_window` para que nunca se corte en los bordes de la ventana.
pub(crate) fn ed_float(id: &str, seq: u64, trigger_h: f32, gap: f32, right: bool, panel: Div) -> Div {
    let span = trigger_h + gap * 2.0;
    let target = Bounds::new(point(px(0.0), px(-span)), size(px(0.0), px(span)));
    let (anchor, corner) = if right { (Anchor::TopRight, Anchor::BottomRight) } else { (Anchor::TopLeft, Anchor::BottomLeft) };
    let holder = div().absolute().top(px(trigger_h + gap));
    let holder = if right { holder.right_0() } else { holder.left_0() };
    holder.child(
        deferred(
            anchored()
                .position_mode(AnchoredPositionMode::Local)
                .anchor(anchor)
                .attach(target, corner)
                .child(keep_in_window(
                    animate_popover_enter(ElementId::Name(format!("edf-{id}-{seq}").into()), panel),
                )),
        )
        .with_priority(22),
    )
}

/// `Dropdown.Item` / `MenuItem`: `min-h-9 gap-3 rounded-2xl px-2 py-1.5 text-sm`, iconos `size-4` en
/// el color del texto; con `ItemIndicator` deja `ps-7` y pinta la marca a la izquierda si está elegido.
/// `danger` tiñe solo la etiqueta; deshabilitado, al 50 %.
#[allow(clippy::too_many_arguments)]
pub(crate) fn ed_item_rich(
    id: impl Into<ElementId>,
    lead: Option<AnyElement>,
    label: impl Into<SharedString>,
    desc: Option<SharedString>,
    selected: Option<bool>,
    danger: bool,
    disabled: bool,
    p: Palette,
) -> Stateful<Div> {
    let hover = p.surface_tertiary;
    let mut row = div()
        .id(id)
        .relative()
        .w_full()
        .min_h(px(36.0))
        .px_token(Space::S)
        .py(px(6.0))
        .rounded_token(Radius::Card)
        .flex()
        .items_center()
        .gap_token(Space::M)
        .text_sm()
        .text_color(p.fg)
        .whitespace_nowrap()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());
    if let Some(sel) = selected {
        row = row.pl(px(28.0));
        if sel {
            row = row.child(div().absolute().left(px(8.0)).top_0().bottom_0().flex().items_center().child(icon(IconName::Check, 16.0, p.muted)));
        }
    }
    row = if disabled { row.opacity(0.5) } else { row.cursor_pointer().hover(move |s| s.bg(hover)) };
    let mut text = div().flex().flex_col().min_w(px(0.0)).child(
        div().font_weight(FontWeight::MEDIUM).text_color(if danger { p.danger } else { p.fg }).child(label.into()),
    );
    if let Some(d) = desc {
        text = text.child(div().text_xs().text_color(p.muted).child(d));
    }
    row.children(lead).child(text)
        .ripple(ripple_color(p), 16.0)
}

/// Un `Dropdown.Item` con icono y etiqueta.
pub(crate) fn ed_item(
    id: impl Into<ElementId>,
    ico: Option<IconName>,
    label: impl Into<SharedString>,
    selected: Option<bool>,
    danger: bool,
    disabled: bool,
    p: Palette,
) -> Stateful<Div> {
    let lead = ico.map(|i| div().flex_none().child(icon(i, 16.0, p.fg)).into_any_element());
    ed_item_rich(id, lead, label, None, selected, danger, disabled, p)
}

/// `Separator` de un menú.
pub(crate) fn ed_sep(p: Palette) -> AnyElement {
    div().py_token(Space::Xs).child(separator_h(p)).into_any_element()
}

/* ── El editor ─────────────────────────────────────────────────────────── */

impl SchwarckApp {
    /// Al pintar: si cambió el documento abierto se guarda lo pendiente del anterior y se carga el
    /// nuevo; si otro sitio guardó este documento (un pago, un enlace) y aquí no hay nada sin guardar,
    /// se vuelve a leer y la hoja se monta otra vez.
    pub(crate) fn ed_sync(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let want = self.editing_doc_id.clone();
        if want != self.doc_edit.id {
            if self.doc_edit.dirty {
                self.ed_save_now(cx);
            }
            {
                let e = &mut self.doc_edit;
                e.id = want.clone();
                e.pick = None;
                e.ask = None;
                e.after_form = None;
                e.pending_focus = None;
                e.share_days = 0;
                e.logo_drag = false;
            }
            self.doc_edit.share_pass.update(cx, |s, cx| s.set_value("", window, cx));
            self.ed_remount();
            self.doc_edit.doc = Value::Null;
            if let Some(id) = want {
                self.ed_load(&id);
                self.ed_fetch_images(cx);
                self.doc_edit.sheet_anim_seq += 1;
                self.doc_edit.aside_closing = None;
                let saved = self.db.get_meta(PANEL_KEY).ok().flatten();
                // En pantalla ancha el panel se abre como se dejó (de entrada, el diseño); en una
                // estrecha sería una hoja encima del documento: empieza cerrado.
                self.doc_edit.panel = if self.view_w >= WIDE {
                    match saved.as_deref() {
                        Some("none") => None,
                        Some(k) => EdPanel::from_key(k).or(Some(EdPanel::Style)),
                        None => Some(EdPanel::Style),
                    }
                } else {
                    None
                };
                if self.doc_edit.panel.is_some() {
                    self.doc_edit.aside_anim_seq += 1;
                    self.doc_edit.aside_opening = true;
                }
            }
            return;
        }
        let Some(id) = want else { return };
        if self.doc_edit.dirty {
            return;
        }
        match self.snapshot.docs.iter().find(|d| d.id == id).map(|d| d.updated_at.clone()) {
            Some(stamp) if stamp != self.doc_edit.stamp => {
                self.ed_load(&id);
                self.ed_fetch_images(cx);
                self.ed_remount();
            }
            None if !self.doc_edit.doc.is_null() => {
                self.doc_edit.doc = Value::Null;
                self.ed_remount();
            }
            _ => {}
        }
    }

    /// Lee los ajustes y el documento (`normalize(doc)`).
    /// Baja las imágenes de la hoja que no estén en este equipo (subidas desde otro).
    fn ed_fetch_images(&mut self, cx: &mut Context<Self>) {
        let uris = image_uris(&self.doc_edit.doc);
        if !uris.is_empty() {
            self.fetch_local_copies(uris, cx);
        }
    }

    /// «Poner una imagen» o «Cambiar»: se elige del equipo, se sube a Supabase Storage (bucket
    /// `negocio`, a nombre de la hoja) y su `storage://…` queda en `ptr`. Antes solo se podía desde
    /// la web; la página pública la enseña con un enlace firmado y el PDF la pinta en su línea.
    pub(crate) fn ed_pick_image(&mut self, ptr: String, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.doc_edit.id.clone() else { return };
        if self.doc_edit.dirty {
            self.ed_save_now(cx);
        }
        self.pick_and_stage(crate::files::UploadSpec::new("photo").images().owner("crm_docs", id), window, cx, move |this, file, _w, cx| {
            let uri = file.uri();
            this.ed_change(cx, move |d, _| set_path(d, &ptr, json!(uri)));
        });
    }

    fn ed_load(&mut self, id: &str) {
        let settings = self.db.load_settings().unwrap_or_else(|_| ed::effective_settings(&Settings::new()));
        match self.db.doc_value(id) {
            Ok(Some(mut v)) => {
                ed::normalize(&mut v, &settings);
                self.doc_edit.stamp = ed::text_of(v.get("updatedAt"));
                self.doc_edit.doc = v;
            }
            _ => {
                self.doc_edit.doc = Value::Null;
                self.doc_edit.stamp = String::new();
            }
        }
        self.doc_edit.settings = settings;
    }

    /// `put('docs', doc)`: guarda ya (numerándolo si hace falta) y trae el número y las fechas.
    pub(crate) fn ed_save_now(&mut self, cx: &mut Context<Self>) {
        self.doc_edit.save_seq += 1;
        if self.doc_edit.doc.is_null() {
            self.doc_edit.dirty = false;
            return;
        }
        match self.db.save_doc_value(&self.doc_edit.doc) {
            Ok(rec) => {
                let d = &mut self.doc_edit.doc;
                d["number"] = json!(rec.number);
                d["updatedAt"] = json!(rec.updated_at);
                if !rec.created_at.is_empty() {
                    d["createdAt"] = json!(rec.created_at);
                }
                self.doc_edit.stamp = rec.updated_at;
                self.doc_edit.dirty = false;
                self.refresh_data();
            }
            Err(e) => {
                self.doc_edit.dirty = false;
                self.push_toast(format!("No se pudo guardar: {e}"), Tone::Danger, cx);
            }
        }
    }

    /// `touch()`: se guarda (con un pequeño retardo mientras se escribe) y se repintan las cifras.
    pub(crate) fn ed_touch(&mut self, cx: &mut Context<Self>) {
        self.doc_edit.dirty = true;
        self.doc_edit.save_seq += 1;
        let seq = self.doc_edit.save_seq;
        cx.notify();
        cx.spawn(async move |weak, cx| {
            cx.background_executor().timer(Duration::from_millis(500)).await;
            let _ = weak.update(cx, |this, cx| {
                if this.doc_edit.save_seq == seq && this.doc_edit.dirty {
                    this.ed_save_now(cx);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// `change(fn)`: cambio de estructura; se guarda y la hoja se vuelve a montar con lo nuevo.
    pub(crate) fn ed_change(&mut self, cx: &mut Context<Self>, f: impl FnOnce(&mut Value, &Settings)) {
        {
            let DocEdit { doc, settings, .. } = &mut self.doc_edit;
            if doc.is_null() {
                return;
            }
            f(doc, settings);
        }
        self.ed_save_now(cx);
        self.ed_remount();
        cx.notify();
    }

    /// `redrawTick()`: los campos se crean otra vez con lo que diga el documento.
    pub(crate) fn ed_remount(&mut self) {
        let e = &mut self.doc_edit;
        e.ver += 1;
        e.fields.clear();
        e.menu = None;
        e.pick = None;
        e.drag = None;
        e.drop_at = None;
    }

    /// Un campo plano de la hoja: se monta la primera vez que se pinta, con lo que hay en `ptr`.
    /// Devuelve el elemento y si tiene el foco. Va con el color del texto (`is-soft`, el acento del título, el azul del enlace) y,
    /// si `center`, el texto centrado (`.pb-person .sh-in`, `.pb-caption`).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn ed_input_styled(
        &mut self,
        ptr: &str,
        kind: EdKind,
        placeholder: &str,
        fg: u32,
        center: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (AnyElement, bool) {
        if !self.doc_edit.fields.contains_key(ptr) {
            let text = field_text(&self.doc_edit.doc, ptr, kind);
            let ph: SharedString = placeholder.to_string().into();
            let key = ptr.to_string();
            let focus_now = self.doc_edit.pending_focus.as_deref() == Some(ptr);
            let field = match kind {
                EdKind::Area => {
                    let st = cx.new(|cx| {
                        let mut s = TextareaState::new(window, cx).auto_grow(1, 60).placeholder(ph.clone());
                        s.set_value(text.clone(), window, cx);
                        s.set_editor_style(paper_style(fg));
                        s.set_editor_paddings(Edges::default());
                        s
                    });
                    let k = key.clone();
                    let sub = cx.subscribe_in(&st, window, move |this: &mut SchwarckApp, _st, ev: &InputEvent, window, cx| {
                        this.ed_field_event(&k, ev, window, cx);
                    });
                    if focus_now {
                        let st2 = st.clone();
                        cx.defer_in(window, move |_, window, cx| st2.update(cx, |s, cx| s.focus(window, cx)));
                    }
                    EdField { ent: EdEntity::Area(st), kind, _sub: sub }
                }
                _ => {
                    let numeric = kind != EdKind::Text;
                    let st = cx.new(|cx| {
                        let mut s = InputState::new(window, cx).placeholder(ph.clone());
                        s.set_value(text.clone(), window, cx);
                        s.set_editor_style(paper_style(fg));
                        s.set_editor_paddings(Edges::default());
                        if center {
                            s.set_text_align(TextAlign::Center, cx);
                        } else if numeric {
                            s.set_text_align(TextAlign::Right, cx);
                        }
                        s
                    });
                    let k = key.clone();
                    let sub = cx.subscribe_in(&st, window, move |this: &mut SchwarckApp, st: &Entity<InputState>, ev: &InputEvent, window, cx| {
                        if numeric {
                            match ev {
                                // `onFocus={(e) => e.currentTarget.select()}`.
                                InputEvent::Focus => st.update(cx, |s, cx| s.select_all(window, cx)),
                                // `onBlur`: vuelve a escribirse con su formato («1.450,00»).
                                InputEvent::Blur => {
                                    let shown = field_text(&this.doc_edit.doc, &k, kind);
                                    st.update(cx, |s, cx| s.set_value(shown, window, cx));
                                }
                                _ => {}
                            }
                        }
                        this.ed_field_event(&k, ev, window, cx);
                    });
                    if focus_now {
                        let st2 = st.clone();
                        cx.defer_in(window, move |_, window, cx| st2.update(cx, |s, cx| s.focus(window, cx)));
                    }
                    EdField { ent: EdEntity::Line(st), kind, _sub: sub }
                }
            };
            if focus_now {
                self.doc_edit.pending_focus = None;
            }
            self.doc_edit.fields.insert(key, field);
        }
        let f = &self.doc_edit.fields[ptr];
        match &f.ent {
            EdEntity::Line(e) => (FlatInput::new(e).into_any_element(), e.read(cx).focus_handle(cx).is_focused(window)),
            EdEntity::Area(e) => (FlatTextarea::new(e).into_any_element(), e.read(cx).focus_handle(cx).is_focused(window)),
        }
    }

    /// `onChange` de `Flat`, `FlatArea` y `NumIn`: escribe en el documento y lo guarda («touch»).
    fn ed_field_event(&mut self, key: &str, ev: &InputEvent, _window: &mut Window, cx: &mut Context<Self>) {
        match ev {
            InputEvent::Change => {
                let Some(f) = self.doc_edit.fields.get(key) else { return };
                let kind = f.kind;
                let text = match &f.ent {
                    EdEntity::Line(e) => e.read(cx).value().to_string(),
                    EdEntity::Area(e) => e.read(cx).value().to_string(),
                };
                let doc = &mut self.doc_edit.doc;
                let now = doc.pointer(key);
                let next = match kind {
                    EdKind::Text | EdKind::Area => {
                        if now.is_some_and(|v| ed::text_of(Some(v)) == text) {
                            return;
                        }
                        Value::String(text)
                    }
                    EdKind::Amount | EdKind::Whole => {
                        let n = ed::parse_num(&text);
                        if now.and_then(|v| ed::number_of(Some(v))) == Some(n) {
                            return;
                        }
                        num_value(n)
                    }
                };
                set_path(doc, key, next);
                // La tasa vale para la fecha de emisión (`e.date = doc.issueDate`).
                if key == "/equiv/rate" {
                    let issue = doc.get("issueDate").cloned().unwrap_or(Value::Null);
                    if let Some(e) = doc.get_mut("equiv").filter(|e| e.is_object()) {
                        e["date"] = issue;
                    }
                }
                self.ed_touch(cx);
            }
            InputEvent::Focus | InputEvent::Blur => cx.notify(),
            _ => {}
        }
    }

    /// Abre o cierra un menú del editor (y cierra los demás).
    pub(crate) fn ed_toggle_menu(&mut self, m: EdMenu, cx: &mut Context<Self>) {
        let open = self.doc_edit.menu.as_ref() != Some(&m);
        self.close_floating_menus(cx);
        if open {
            if let EdMenu::Date(field) = m {
                let iso = self.doc_edit.text(&format!("/{field}"));
                self.doc_edit.cal = forms::iso_year_month(&iso).unwrap_or_else(|| forms::iso_year_month(&forms::local_today()).unwrap_or((2026, 1)));
            }
            self.doc_edit.menu = Some(m);
            self.doc_edit.menu_seq += 1;
        }
        cx.notify();
    }

    /// Cierra el menú abierto del editor (tras elegir algo).
    pub(crate) fn ed_close_menu(&mut self, cx: &mut Context<Self>) {
        self.doc_edit.menu = None;
        self.doc_edit.pick = None;
        cx.notify();
    }

    /// Escape en el editor (debajo de los formularios): cierra el menú o el buscador abiertos y, en
    /// ventanas estrechas, el panel que sale como hoja desde abajo. Devuelve si cerró algo.
    pub(crate) fn ed_escape(&mut self, cx: &mut Context<Self>) -> bool {
        if self.editing_doc_id.is_none() {
            return false;
        }
        if self.doc_edit.menu.is_some() || self.doc_edit.pick.is_some() {
            self.ed_close_menu(cx);
            return true;
        }
        if let Some(panel) = self.doc_edit.panel
            && self.view_w < WIDE
        {
            self.ed_set_panel(panel, cx);
            return true;
        }
        false
    }

    /// `setPanel(p)`: abre, cambia o cierra un panel con animación fluida de ancho y opacidad.
    pub(crate) fn ed_set_panel(&mut self, panel: EdPanel, cx: &mut Context<Self>) {
        self.close_floating_menus(cx);
        let prev = self.doc_edit.panel;
        let next = if prev == Some(panel) { None } else { Some(panel) };
        self.doc_edit.panel = next;
        let _ = self.db.set_meta(PANEL_KEY, next.map(EdPanel::key).unwrap_or("none"));
        self.drawer_seq += 1;
        match (prev, next) {
            (None, Some(_)) => {
                self.doc_edit.aside_closing = None;
                self.doc_edit.aside_opening = true;
                self.doc_edit.aside_anim_seq += 1;
                self.doc_edit.aside_swap_seq += 1;
            }
            (Some(old), None) => {
                self.doc_edit.aside_closing = Some(old);
                self.doc_edit.aside_opening = false;
                self.doc_edit.aside_anim_seq += 1;
                let seq = self.doc_edit.aside_anim_seq;
                cx.spawn(async move |weak, cx| {
                    cx.background_executor().timer(Duration::from_millis(215)).await;
                    let _ = weak.update(cx, |this, cx| {
                        if this.doc_edit.aside_anim_seq == seq && this.doc_edit.panel.is_none() {
                            this.doc_edit.aside_closing = None;
                            cx.notify();
                        }
                    });
                })
                .detach();
            }
            (Some(_), Some(_)) => {
                self.doc_edit.aside_closing = None;
                self.doc_edit.aside_swap_seq += 1;
            }
            (None, None) => {}
        }
        cx.notify();
    }

    /// Abre el `PointPicker` (cliente, proyecto, catálogo o biblioteca) con el buscador enfocado.
    pub(crate) fn ed_open_pick(&mut self, k: EdPick, window: &mut Window, cx: &mut Context<Self>) {
        let open = self.doc_edit.pick != Some(k);
        self.close_floating_menus(cx);
        if !open {
            cx.notify();
            return;
        }
        self.doc_edit.pick = Some(k);
        self.doc_edit.pick_active = 0;
        self.doc_edit.menu_seq += 1;
        let ph = match k {
            EdPick::Customer => "Buscar cliente…",
            EdPick::Project => "Buscar proyecto…",
            EdPick::Catalog => "Buscar en el catálogo…",
            EdPick::Library => "Buscar en la biblioteca…",
            EdPick::Hours => "Buscar horas sin facturar…",
        };
        self.doc_edit.pick_q.update(cx, |s, cx| {
            s.set_value("", window, cx);
            s.set_placeholder(ph, window, cx);
            s.focus(window, cx);
        });
        cx.notify();
    }

    /// `pickItems()` / `items` de cada `PointPicker`, ya filtrados por lo escrito (`plain`, 80 como mucho).
    pub(crate) fn ed_pick_rows(&self, cx: &App) -> Vec<PickRow> {
        let Some(kind) = self.doc_edit.pick else { return Vec::new() };
        let doc = &self.doc_edit.doc;
        let by_name = |a: &str, b: &str| forms::plain(a).cmp(&forms::plain(b));
        let mut rows: Vec<PickRow> = match kind {
            EdPick::Customer => {
                let mut cs: Vec<_> = self.snapshot.customers.iter().collect();
                cs.sort_by(|a, b| by_name(&a.name, &b.name));
                cs.into_iter()
                    .map(|c| PickRow {
                        id: c.id.clone(),
                        label: if c.name.is_empty() { "Sin nombre".into() } else { c.name.clone() },
                        sub: if c.company.is_empty() { c.email.clone() } else { c.company.clone() },
                        lead: PickLead::Person(c.name.clone()),
                    })
                    .collect()
            }
            EdPick::Project => {
                let cid = ed::text_of(doc.get("customerId"));
                let pid = ed::text_of(doc.get("projectId"));
                let mut ps: Vec<_> = self
                    .snapshot
                    .projects
                    .iter()
                    .filter(|p| cid.is_empty() || p.customer_id == cid || p.id == pid)
                    .collect();
                ps.sort_by(|a, b| by_name(&a.name, &b.name));
                ps.into_iter()
                    .map(|p| PickRow {
                        id: p.id.clone(),
                        label: if p.name.is_empty() { "Sin nombre".into() } else { p.name.clone() },
                        sub: self
                            .snapshot
                            .customers
                            .iter()
                            .find(|c| c.id == p.customer_id)
                            .map(|c| c.name.clone())
                            .filter(|n| !n.is_empty())
                            .unwrap_or_else(|| "Sin cliente".into()),
                        lead: PickLead::Briefcase,
                    })
                    .collect()
            }
            EdPick::Catalog => self
                .snapshot
                .catalog
                .iter()
                .filter(|it| !it.archived)
                .map(|it| PickRow {
                    id: it.id.clone(),
                    label: if it.name.is_empty() { "Sin nombre".into() } else { it.name.clone() },
                    sub: [schwarck_core::catalog::price_text(it), it.category.clone(), it.description.clone()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · "),
                    lead: PickLead::Photo(it.image.clone()),
                })
                .collect(),
            EdPick::Library => self
                .doc_edit
                .settings
                .get("sections")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .map(|x| {
                    let title = ed::text_of(x.get("title"));
                    let body = ed::text_of(x.get("body")).split_whitespace().collect::<Vec<_>>().join(" ");
                    PickRow {
                        id: ed::text_of(x.get("id")),
                        label: if title.is_empty() { "Sin título".into() } else { title },
                        sub: body.chars().take(90).collect(),
                        lead: PickLead::None,
                    }
                })
                .collect(),
            EdPick::Hours => {
                let doc_pid = ed::text_of(doc.get("projectId"));
                self.snapshot
                    .time_entries
                    .iter()
                    .filter(|e| !e.running && e.billable && e.invoice_id.is_empty() && e.minutes > 0.0 && (doc_pid.is_empty() || e.project_id == doc_pid))
                    .map(|e| {
                        let task_title = self.snapshot.tasks.iter().find(|t| t.id == e.task_id).map(|t| t.title.clone()).unwrap_or_default();
                        let proj_name = self.snapshot.projects.iter().find(|p| p.id == e.project_id).map(|p| p.name.clone()).unwrap_or_default();
                        let label = if !task_title.is_empty() {
                            task_title
                        } else if !e.note.trim().is_empty() {
                            e.note.clone()
                        } else if !proj_name.is_empty() {
                            format!("Horas · {proj_name}")
                        } else {
                            "Tiempo registrado".into()
                        };
                        let hrs = ((e.minutes / 60.0) * 100.0).round() / 100.0;
                        PickRow {
                            id: e.id.clone(),
                            label,
                            sub: format!("{} h · {} · {}", ed::num_text(hrs), e.date, proj_name),
                            lead: PickLead::Briefcase,
                        }
                    })
                    .collect()
            }
        };
        let q = forms::plain(self.doc_edit.pick_q.read(cx).value().trim());
        if !q.is_empty() {
            rows.retain(|r| forms::plain(&format!("{} {}", r.label, r.sub)).contains(&q));
        }
        rows.truncate(80);
        rows
    }

    /// `onPick` de cada `PointPicker`.
    pub(crate) fn ed_pick_apply(&mut self, id: &str, _window: &mut Window, cx: &mut Context<Self>) {
        let Some(kind) = self.doc_edit.pick else { return };
        self.doc_edit.pick = None;
        match kind {
            EdPick::Customer => {
                if let Some(c) = self.snapshot.customers.iter().find(|c| c.id == id).cloned() {
                    self.ed_change(cx, |d, _| ed::set_customer(d, &c));
                }
            }
            EdPick::Project => {
                let customer = self
                    .snapshot
                    .projects
                    .iter()
                    .find(|p| p.id == id)
                    .and_then(|p| self.snapshot.customers.iter().find(|c| !p.customer_id.is_empty() && c.id == p.customer_id))
                    .cloned();
                let pid = id.to_string();
                self.ed_change(cx, move |d, _| {
                    d["projectId"] = json!(pid);
                    if ed::text_of(d.get("customerId")).is_empty()
                        && let Some(c) = &customer
                    {
                        ed::set_customer(d, c);
                    }
                });
            }
            EdPick::Catalog => {
                if let Some(it) = self.snapshot.catalog.iter().find(|x| x.id == id).cloned() {
                    self.ed_add_item(Some(it), cx);
                }
            }
            EdPick::Library => {
                let entry = self
                    .doc_edit
                    .settings
                    .get("sections")
                    .and_then(Value::as_array)
                    .and_then(|l| l.iter().find(|x| ed::text_of(x.get("id")) == id))
                    .cloned();
                if let Some(x) = entry {
                    self.ed_add_section(ed::text_of(x.get("title")), ed::text_of(x.get("body")), ed::text_of(x.get("id")), cx);
                }
            }
            EdPick::Hours => {
                if let Some(e) = self.snapshot.time_entries.iter().find(|x| x.id == id).cloned() {
                    let task_title = self.snapshot.tasks.iter().find(|t| t.id == e.task_id).map(|t| t.title.clone()).unwrap_or_default();
                    let proj = self.snapshot.projects.iter().find(|p| p.id == e.project_id).cloned();
                    let rate = proj
                        .as_ref()
                        .map(|p| p.rate)
                        .filter(|r| *r > 0.0)
                        .or_else(|| ed::number_of(self.doc_edit.settings.get("hourlyRate")).filter(|r| *r > 0.0))
                        .unwrap_or(0.0);
                    let name = if !task_title.is_empty() {
                        task_title
                    } else if !e.note.trim().is_empty() {
                        e.note.clone()
                    } else {
                        proj.as_ref().map(|p| p.name.clone()).unwrap_or_else(|| "Horas trabajadas".into())
                    };
                    let desc = if !e.note.trim().is_empty() && e.note.trim() != name.trim() {
                        format!("{} · {}", e.date, e.note.trim())
                    } else {
                        e.date.clone()
                    };
                    let hrs = ((e.minutes / 60.0) * 100.0).round() / 100.0;
                    self.ed_change(cx, move |d, _| {
                        if !d.get("items").is_some_and(Value::is_array) {
                            d["items"] = json!([]);
                        }
                        let new_line = json!({
                            "id": ed::uid(),
                            "name": name,
                            "description": desc,
                            "qty": hrs.max(0.01),
                            "unit": "hora",
                            "price": rate,
                        });
                        if let Some(items) = d["items"].as_array_mut() {
                            let blank_only = items.len() == 1
                                && ed::text_of(items[0].get("name")).trim().is_empty()
                                && ed::number_of(items[0].get("price")).unwrap_or(0.0) == 0.0;
                            if blank_only {
                                items[0] = new_line;
                            } else {
                                items.push(new_line);
                            }
                        }
                    });
                }
            }
        }
        cx.notify();
    }

    /// `addItem(from)`: una línea nueva (o el servicio del catálogo, que ocupa la única línea vacía).
    pub(crate) fn ed_add_item(&mut self, from: Option<CatalogItem>, cx: &mut Context<Self>) {
        let Some(it) = from else {
            self.ed_change(cx, |d, _| {
                if !d.get("items").is_some_and(Value::is_array) {
                    d["items"] = json!([]);
                }
                if let Some(items) = d["items"].as_array_mut() {
                    items.push(json!({ "id": ed::uid(), "name": "", "description": "", "qty": 1, "price": 0, "image": "" }));
                }
            });
            let n = self.doc_edit.doc["items"].as_array().map_or(0, Vec::len);
            self.doc_edit.pending_focus = Some(format!("/items/{}/name", n.saturating_sub(1)));
            return;
        };
        let mut notes = Vec::new();
        self.ed_change(cx, |d, s| notes = schwarck_core::catalog::add_to_doc(d, &it, &ed::tax_of(s)));
        self.catalog_tell(notes, cx);
        if !it.image.is_empty() {
            self.fetch_local_copies(vec![it.image.clone()], cx);
        }
    }

    /// `addSection(title, body, libId)`: la sección nueva, con el cursor en su texto.
    pub(crate) fn ed_add_section(&mut self, title: String, body: String, lib_id: String, cx: &mut Context<Self>) {
        self.ed_change(cx, move |d, _| {
            if !d.get("sections").is_some_and(Value::is_array) {
                d["sections"] = json!([]);
            }
            if let Some(s) = d["sections"].as_array_mut() {
                s.push(json!({ "id": ed::uid(), "title": title, "body": body, "libId": lib_id }));
            }
        });
        let n = self.doc_edit.doc["sections"].as_array().map_or(0, Vec::len);
        self.doc_edit.pending_focus = Some(format!("/sections/{}/body", n.saturating_sub(1)));
    }

    /// Guarda los ajustes del negocio (biblioteca, estilo) y los vuelve a leer.
    pub(crate) fn ed_save_settings(&mut self, next: Settings, cx: &mut Context<Self>) -> bool {
        match self.db.save_settings(next) {
            Ok(()) => {
                self.doc_edit.settings = self.db.load_settings().unwrap_or_else(|_| ed::effective_settings(&Settings::new()));
                true
            }
            Err(e) => {
                self.push_toast(format!("No se pudo guardar: {e}"), Tone::Danger, cx);
                false
            }
        }
    }

    /// Abre un formulario desde el editor; al guardarse vuelve aquí (`after`).
    pub(crate) fn ed_open_form(&mut self, kind: ModalKind, after: AfterForm, values: Option<BTreeMap<&'static str, String>>, window: &mut Window, cx: &mut Context<Self>) {
        self.close_floating_menus(cx);
        match values {
            Some(v) => self.prefill_form(kind, v, window, cx),
            None => self.open_modal(kind, window, cx),
        }
        self.doc_edit.after_form = Some(after);
    }

    /// Lo que pasa al guardar el formulario abierto desde el editor (`onSaved` / `then`).
    pub(crate) fn ed_after_customer(&mut self, c: &schwarck_core::models::Customer, cx: &mut Context<Self>) {
        let c = c.clone();
        self.ed_change(cx, move |d, _| ed::set_customer(d, &c));
    }

    pub(crate) fn ed_after_pay_template(&mut self, tp: &schwarck_core::models::PayTemplate, cx: &mut Context<Self>) {
        let snap = ed::snapshot_payment(Some(tp));
        self.ed_change(cx, move |d, _| d["payment"] = snap);
    }

    /// `run(k, item)` de `Editor.jsx:271`.
    pub(crate) fn ed_run(&mut self, key: &str, target: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        self.close_floating_menus(cx);
        let Some(id) = self.doc_edit.id.clone() else { return };
        match key {
            "send" => {
                self.ed_change(cx, |d, _| d["status"] = json!("sent"));
                self.push_toast("Marcada como enviada", Tone::Default, cx);
            }
            "goinvoice" => {
                if let Some(t) = target {
                    self.open_doc_editor(&t, cx);
                }
            }
            "convert" | "convert-project" => {
                let project = key == "convert-project";
                if self.doc_edit.dirty {
                    self.ed_save_now(cx);
                }
                match self.db.doc_to_invoice(&id, project) {
                    Ok(Some(inv)) => {
                        self.refresh_data();
                        self.push_toast(if project { "Listo: ya tienes la factura y el proyecto" } else { "Aceptada. Ya tienes la factura." }, Tone::Success, cx);
                        self.open_doc_editor(&inv.id, cx);
                    }
                    Ok(None) => cx.notify(),
                    Err(e) => self.push_toast(format!("No se pudo guardar: {e}"), Tone::Danger, cx),
                }
            }
            "reopen" => self.ed_change(cx, |d, _| d["status"] = json!("sent")),
            "accepted" | "declined" | "draft" | "void" => {
                let k = key.to_string();
                self.ed_change(cx, move |d, _| d["status"] = json!(k));
            }
            "dup" => {
                if self.doc_edit.dirty {
                    self.ed_save_now(cx);
                }
                let copy = ed::duplicate(&self.doc_edit.doc, &self.doc_edit.settings);
                let kind = ed::text_of(copy.get("type"));
                match self.db.save_doc_value(&copy) {
                    Ok(rec) => {
                        self.refresh_data();
                        self.push_toast(format!("{} duplicada", title_of(&kind)), Tone::Success, cx);
                        self.open_doc_editor(&rec.id, cx);
                    }
                    Err(e) => self.push_toast(format!("No se pudo guardar: {e}"), Tone::Danger, cx),
                }
            }
            "delete" => {
                self.alert_seq += 1;
                self.doc_edit.ask = Some(EdAsk::Delete);
                cx.notify();
            }
            "pay" => {
                self.doc_edit.panel = Some(EdPanel::Pay);
                let _ = self.db.set_meta(PANEL_KEY, "pay");
                self.drawer_seq += 1;
                cx.notify();
            }
            _ => {}
        }
        let _ = window;
    }

    /// «Imprimir o PDF»: la hoja en PDF, abierta con el visor del sistema.
    pub(crate) fn ed_print(&mut self, cx: &mut Context<Self>) {
        self.close_floating_menus(cx);
        if self.doc_edit.dirty {
            self.ed_save_now(cx);
        }
        if let Some(id) = self.doc_edit.id.clone() {
            self.export_and_open_pdf(&id, cx);
        }
    }

    /// Confirma el `ConfirmDialog` abierto.
    fn ed_confirm(&mut self, cx: &mut Context<Self>) {
        let Some(ask) = self.doc_edit.ask.take() else { return };
        let Some(id) = self.doc_edit.id.clone() else { return };
        match ask {
            EdAsk::Delete => {
                let kind = self.doc_edit.text("/type");
                self.doc_edit.dirty = false;
                match self.db.destroy_doc(&id) {
                    Ok(_) => {
                        self.go_section(documents::list_section(&kind), cx);
                        self.reload("Eliminado", Tone::Default, cx);
                    }
                    Err(e) => self.push_toast(format!("No se pudo eliminar: {e}"), Tone::Danger, cx),
                }
            }
            EdAsk::Template(key) => {
                self.doc_edit.sheet_anim_seq += 1;
                self.ed_change(cx, move |d, _| ed::apply_template(d, key));
                self.push_toast("Plantilla aplicada", Tone::Success, cx);
            }
            EdAsk::UserTemplate(tid, _) => {
                let kind = self.doc_edit.text("/type");
                if let Some(ut) = ed::user_templates(&self.doc_edit.settings, &kind).into_iter().find(|t| t.id == tid) {
                    let payload = ut.payload;
                    self.doc_edit.sheet_anim_seq += 1;
                    self.ed_change(cx, move |d, _| ed::apply_user_template(d, &payload));
                    self.push_toast("Plantilla aplicada", Tone::Success, cx);
                }
            }
            EdAsk::Unshare => self.ed_unshare(cx),
            EdAsk::DeletePayment(pid) => {
                if self.doc_edit.dirty {
                    self.ed_save_now(cx);
                }
                match self.db.delete_payment(&id, &pid) {
                    Ok(_) => {
                        self.refresh_data();
                        self.ed_load(&id);
                        self.ed_remount();
                        self.push_toast("Pago borrado", Tone::Default, cx);
                    }
                    Err(e) => self.push_toast(format!("No se pudo borrar: {e}"), Tone::Danger, cx),
                }
            }
        }
        cx.notify();
    }

    /* ── Pintado ── */

    /// La columna del editor (dentro del contenido desplazable): el cielo, el hueco de la barra fija,
    /// la tira de metadatos en ventanas estrechas y la rejilla hoja + panel.
    pub(crate) fn render_doc_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let p = self.theme.palette();
        if self.doc_edit.doc.is_null() {
            return div()
                .pt_token(Space::Xl)
                .child(empty_state(
                    IconName::FileText,
                    "Ese documento ya no existe",
                    "",
                    Some(
                        hero_button_md("ed-gone", None, "Ver facturas", BtnVariant::Primary, p)
                            .on_click(cx.listener(|this, _ev, _w, cx| this.go_section(Section::Facturas, cx)))
                            .into_any_element(),
                    ),
                    p,
                ))
                .into_any_element();
        }
        let lg = self.view_w >= LG;
        let wide = self.view_w >= WIDE;
        let panels = self.ed_panels();
        let open = self.doc_edit.panel.filter(|x| panels.contains(x));
        let bar_h = self.doc_edit.bar_h.get().max(40.0);

        // `sw-sky`: manchas de color muy suaves detrás de la hoja (`blur(70px)`, 45 % / 16 % en oscuro).
        let sky_alpha = if p.dark { 0.16 } else { 0.45 };
        let blob = |top: f32, left: Option<f32>, right: Option<f32>, w: f32, h: f32, color: u32, alpha: f32| {
            let c: gpui::Hsla = color_from_hex(color);
            let mut b = div()
                .absolute()
                .top(relative(top))
                .w(relative(w))
                .h(relative(h))
                .rounded_full()
                .shadow(vec![gpui::BoxShadow {
                    color: c.opacity(alpha),
                    offset: point(px(0.0), px(0.0)),
                    blur_radius: px(140.0),
                    spread_radius: px(0.0),
                    inset: false,
                }]);
            if let Some(l) = left {
                b = b.left(relative(l));
            }
            if let Some(r) = right {
                b = b.right(relative(r));
            }
            b
        };
        let sky = div()
            .absolute()
            .top(px(-32.0))
            .left(px(-16.0))
            .right(px(-16.0))
            .h(px(460.0))
            .overflow_hidden()
            .child(blob(0.10, Some(0.04), None, 0.38, 0.70, 0x86e6f2, sky_alpha))
            .child(blob(0.0, None, Some(0.06), 0.34, 0.60, 0x95bcff, sky_alpha))
            .child(blob(0.40, Some(0.38), None, 0.30, 0.55, 0xffe3a3, if p.dark { 0.16 } else { 0.35 }));

        let sheet_anim_id = ElementId::Name(format!("ed-sheet-anim-{}", self.doc_edit.sheet_anim_seq).into());
        let sheet = animate_sheet_enter(sheet_anim_id, div().w_full().flex().justify_center().child(self.render_sheet(window, cx)));
        let main_scroll = self.main_scroll.clone();
        let grid_top = self.doc_edit.grid_top.clone();
        let grid_h = self.doc_edit.grid_h.clone();
        let mut grid = div()
            .relative()
            .w_full()
            .flex()
            .gap(px(20.0))
            .child(
                canvas(
                    move |b, _w, _cx| {
                        grid_top.set(f32::from(b.origin.y) - f32::from(main_scroll.offset().y));
                        grid_h.set(f32::from(b.size.height));
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full(),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .flex()
                    .justify_center()
                    .pb(px(if lg { 88.0 } else { 96.0 }))
                    .child(sheet),
            );
        let aside_panel = open.or(self.doc_edit.aside_closing.filter(|x| panels.contains(x)));
        if let (Some(panel), true) = (aside_panel, wide) {
            grid = grid.child(self.render_aside(panel, open.is_some(), window, cx));
        }

        let mut col = div().relative().w_full().flex().flex_col().gap_token(Space::L).child(sky).child(div().h(px(bar_h)));
        if !lg {
            let controls = self.ed_meta_controls(false, window, cx);
            col = col.child(ScrollArea::horizontal_on_bg("ed-meta-strip", p).child(div().flex().items_center().gap(px(6.0)).py(px(2.0)).children(controls)));
        }
        col.child(grid).into_any_element()
    }

    /// Los paneles de este documento (`panels`).
    pub(crate) fn ed_panels(&self) -> Vec<EdPanel> {
        let kind = self.doc_edit.text("/type");
        let mut out = Vec::new();
        if kind != "receipt" {
            out.push(EdPanel::Templates);
            out.push(EdPanel::Blocks);
            out.push(EdPanel::Order);
            out.push(EdPanel::Style);
            out.push(EdPanel::Share);
        }
        if kind == "invoice" {
            out.push(EdPanel::Pay);
        }
        out
    }

    /// La etiqueta de un panel («Enlace» si ya hay uno).
    pub(crate) fn ed_panel_label(&self, panel: EdPanel) -> &'static str {
        match panel {
            EdPanel::Templates => match self.doc_edit.text("/type").as_str() {
                "quote" => "Plantillas de cotización",
                "invoice" => "Plantillas de factura",
                _ => "Plantillas",
            },
            EdPanel::Blocks => "Bloques",
            EdPanel::Order => "Orden de secciones",
            EdPanel::Style => "Personalizar",
            EdPanel::Share => {
                if self.doc_edit.doc.get("share").and_then(|s| s.get("token")).is_some_and(|t| !ed::text_of(Some(t)).is_empty()) {
                    "Enlace"
                } else {
                    "Compartir"
                }
            }
            EdPanel::Pay => "Pagos",
        }
    }

    /// `<aside className="sticky top-24 …">`: el panel a la derecha con animación fluida de ancho,
    /// opacidad y cruce al alternar entre paneles.
    fn render_aside(&mut self, panel: EdPanel, is_open: bool, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let p = self.theme.palette();
        let vh = f32::from(window.viewport_size().height);
        let offset_y = f32::from(self.main_scroll.offset().y);
        let col_top = self.doc_edit.grid_top.get() + offset_y;
        let col_h = self.doc_edit.grid_h.get();
        let aside_h = self.doc_edit.aside_h.get();
        let top = (96.0 - col_top).clamp(0.0, (col_h - aside_h).max(0.0));
        let swap_id = ElementId::Name(format!("ed-aside-body-{}", self.doc_edit.aside_swap_seq).into());
        let body = animate_panel_swap(swap_id, panel_stack(vec![self.render_panel_body(panel, window, cx)]));
        let aside_cell = self.doc_edit.aside_h.clone();
        let title = self.ed_panel_label(panel);
        let card = scroll_shadow(
            "ed-aside-ss",
            div()
                .id("ed-aside")
                .absolute()
                .top(px(top))
                .left_0()
                .w(px(380.0))
                .max_h(px((vh - 112.0).max(200.0)))
                .overflow_y_scroll()
                .rounded(px(28.0))
                .bg(p.surface)
                .border_1()
                .border_color(p.border)
                .shadow(p.surface_shadow())
                .p_token(Space::L)
                .flex()
                .flex_col()
                .gap_token(Space::L)
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(canvas(move |b, _w, _cx| aside_cell.set(f32::from(b.size.height)), |_, _, _, _| {}).absolute().size_full())
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_token(Space::S)
                        .child(
                            inline_row(
                                Space::S,
                                vec![
                                    icon(panel.icon(), 16.0, p.muted).into_any_element(),
                                    div().text_base().font_weight(FontWeight::SEMIBOLD).child(title).into_any_element(),
                                ],
                            ),
                        )
                        .child(
                            sm_btn("ed-aside-x", BtnVariant::Ghost, true, p)
                                .child(icon(IconName::Xmark, 16.0, btn_fg(BtnVariant::Ghost, p)))
                                .on_click(cx.listener(move |this, _ev, _w, cx| this.ed_set_panel(panel, cx))),
                        ),
                )
                .child(body),
            ScrollAxis::Vertical,
            p.surface,
        )
        .rounded(28.0);
        let rail = div().relative().flex_none().child(card);
        let anim_id = ElementId::Name(format!("ed-aside-w-{}", self.doc_edit.aside_anim_seq).into());
        if !is_open {
            animate_aside_width(anim_id, 380.0, 0.0, false, rail).into_any_element()
        } else if self.doc_edit.aside_opening {
            animate_aside_width(anim_id, 0.0, 380.0, true, rail).into_any_element()
        } else {
            rail.w(px(380.0)).into_any_element()
        }
    }

    /// `metaControls`: plantilla (propuestas), cliente, proyecto y moneda.
    fn ed_meta_controls(&mut self, in_bar: bool, _window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let p = self.theme.palette();
        let doc = &self.doc_edit.doc;
        let kind = ed::text_of(doc.get("type"));
        let receipt = kind == "receipt";
        let tag = if in_bar { "bar" } else { "strip" };
        let seq = self.doc_edit.menu_seq;
        let mut out: Vec<AnyElement> = Vec::new();
        let tertiary_fg = btn_fg(BtnVariant::Tertiary, p);

        // Plantilla (`templateControl`).
        if kind == "proposal" {
            let open = self.doc_edit.menu == Some(EdMenu::Template) && in_bar == (self.view_w >= LG);
            let mut wrap = div().relative().flex_none().child(
                sm_btn(ElementId::Name(format!("ed-tpl-{tag}").into()), BtnVariant::Tertiary, false, p)
                    .child(icon(IconName::FileText, 16.0, tertiary_fg))
                    .child("Plantilla")
                    .child(icon(IconName::ChevronDown, 14.0, tertiary_fg))
                    .on_click(cx.listener(|this, _ev, _w, cx| this.ed_toggle_menu(EdMenu::Template, cx))),
            );
            if open {
                let items: Vec<AnyElement> = ed::PROPOSAL_TEMPLATES
                    .iter()
                    .map(|(k, label, title, _)| {
                        let key: &'static str = k;
                        ed_item_rich(
                            ElementId::Name(format!("ed-tpl-{key}").into()),
                            None,
                            *label,
                            Some(if title.is_empty() { "Solo introducción y precio".into() } else { (*title).into() }),
                            None,
                            false,
                            false,
                            p,
                        )
                        .on_click(cx.listener(move |this, _ev, _w, cx| {
                            this.ed_close_menu(cx);
                            this.alert_seq += 1;
                            this.doc_edit.ask = Some(EdAsk::Template(key));
                        }))
                        .into_any_element()
                    })
                    .collect();
                wrap = wrap.child(ed_float("tpl", seq, 32.0, 6.0, false, ed_menu_panel(240.0, items, p)));
            }
            out.push(wrap.into_any_element());
        }

        if !receipt {
            // Cliente.
            let who = {
                let n = ed::text_of(doc.pointer("/customer/name"));
                if n.is_empty() { ed::text_of(doc.pointer("/customer/company")) } else { n }
            };
            let pick_here = in_bar == (self.view_w >= LG);
            let mut cust = sm_btn(ElementId::Name(format!("ed-cust-{tag}").into()), BtnVariant::Tertiary, false, p);
            cust = if who.is_empty() {
                cust.child(icon(IconName::Person, 16.0, tertiary_fg))
            } else {
                cust.child(person_avatar_sized(&who, 32.0, p).ml(px(-8.0)))
            };
            let cust = cust
                .child(div().max_w(px(160.0)).truncate().child(if who.is_empty() { "Elegir cliente".to_string() } else { who.clone() }))
                .child(div().flex_none().child(icon(IconName::ChevronDown, 14.0, tertiary_fg)))
                .on_click(cx.listener(|this, _ev, w, cx| this.ed_open_pick(EdPick::Customer, w, cx)));
            let mut wrap = div().relative().flex_none().child(cust);
            if pick_here && self.doc_edit.pick == Some(EdPick::Customer) {
                wrap = wrap.child(self.ed_picker(EdPick::Customer, 32.0, cx));
            }
            out.push(wrap.into_any_element());

            // Proyecto.
            let pid = ed::text_of(doc.get("projectId"));
            let project = self.snapshot.projects.iter().find(|x| !pid.is_empty() && x.id == pid);
            if !self.snapshot.projects.is_empty() || project.is_some() {
                let name = project.map(|x| x.name.clone()).filter(|n| !n.is_empty()).unwrap_or_else(|| "Sin proyecto".into());
                let btn = sm_btn(ElementId::Name(format!("ed-proj-{tag}").into()), BtnVariant::Tertiary, false, p)
                    .child(icon(IconName::Folder, 16.0, tertiary_fg))
                    .child(div().max_w(px(160.0)).truncate().child(name))
                    .child(div().flex_none().child(icon(IconName::ChevronDown, 14.0, tertiary_fg)))
                    .on_click(cx.listener(|this, _ev, w, cx| this.ed_open_pick(EdPick::Project, w, cx)));
                let mut wrap = div().relative().flex_none().child(btn);
                if pick_here && self.doc_edit.pick == Some(EdPick::Project) {
                    wrap = wrap.child(self.ed_picker(EdPick::Project, 32.0, cx));
                }
                out.push(wrap.into_any_element());
            }

            // `CurrencyMenu`.
            let doc = &self.doc_edit.doc;
            let cur = ed::text_of(doc.get("currency"));
            let paid = doc.get("payments").and_then(Value::as_array).is_some_and(|x| !x.is_empty());
            let btn = sm_btn(ElementId::Name(format!("ed-cur-{tag}").into()), BtnVariant::Tertiary, false, p)
                .child(currency_coin(&cur, 16.0))
                .child(div().font_weight(FontWeight::SEMIBOLD).child(cur.clone()))
                .child(icon(if paid { IconName::Lock } else { IconName::ChevronDown }, 14.0, tertiary_fg))
                .on_click(cx.listener(|this, _ev, _w, cx| this.ed_toggle_menu(EdMenu::Currency, cx)));
            let mut wrap = div().relative().flex_none().child(btn);
            if pick_here && self.doc_edit.menu == Some(EdMenu::Currency) {
                let items: Vec<AnyElement> = ed::CURRENCY_CODES
                    .iter()
                    .map(|code| {
                        let code: &'static str = code;
                        let (label, sign) = match code {
                            "USD" => ("Dólares", "$"),
                            "EUR" => ("Euros", "€"),
                            "USDT" => ("USDT", "USDT"),
                            _ => ("Bolívares", "Bs"),
                        };
                        let current = code == cur;
                        ed_item_rich(
                            ElementId::Name(format!("ed-cur-{code}").into()),
                            Some(currency_coin(code, 24.0).into_any_element()),
                            label,
                            Some(format!("{code} · {sign}").into()),
                            Some(current),
                            false,
                            paid && !current,
                            p,
                        )
                        .when(!paid || current, |row| {
                            row.on_click(cx.listener(move |this, _ev, _w, cx| {
                                this.ed_close_menu(cx);
                                if paid {
                                    this.push_toast("Esta factura ya tiene pagos en esta moneda. Para otra moneda, duplícala.", Tone::Warning, cx);
                                } else if !current {
                                    this.ed_change(cx, move |d, _| ed::change_currency(d, code));
                                }
                            }))
                        })
                        .into_any_element()
                    })
                    .collect();
                wrap = wrap.child(ed_float("cur", seq, 32.0, 6.0, false, ed_menu_panel(240.0, items, p)));
            }
            out.push(wrap.into_any_element());
        }
        out
    }

    /// `PointPicker` debajo de su botón (`w-[22rem] p-2 gap-1.5`, lista `max-h-72`).
    pub(crate) fn ed_picker(&self, kind: EdPick, trigger_h: f32, cx: &mut Context<Self>) -> Div {
        let p = self.theme.palette();
        let rows = self.ed_pick_rows(cx);
        let active = self.doc_edit.pick_active.min(rows.len().saturating_sub(1));
        let n = rows.len();
        let focused = self.focused_input == Some(self.doc_edit.pick_q.entity_id());
        let has_q = !self.doc_edit.pick_q.read(cx).value().is_empty();
        let clear = has_q.then(|| {
            search_clear_button("ed-pick-clear", p)
                .on_click(cx.listener(|this, _ev, w, cx| {
                    this.doc_edit.pick_q.update(cx, |s, cx| {
                        s.set_value("", w, cx);
                        s.focus(w, cx);
                    });
                    cx.notify();
                }))
                .into_any_element()
        });
        let input = Input::new(&self.doc_edit.pick_q).appearance(false).pl(px(8.0)).pr(px(8.0)).py_token(Space::S).size_full().into_any_element();
        let hover_row = p.surface_secondary;
        let list: Vec<AnyElement> = if rows.is_empty() {
            vec![div().px(px(10.0)).py_token(Space::L).text_center().text_sm().text_color(p.muted).child("Nada coincide.").into_any_element()]
        } else {
            rows.into_iter()
                .enumerate()
                .map(|(i, r)| {
                    let lead: Option<AnyElement> = match &r.lead {
                        PickLead::Person(name) => Some(person_avatar_sized(name, 32.0, p).into_any_element()),
                        PickLead::Briefcase => Some(icon(IconName::Briefcase, 16.0, p.muted).into_any_element()),
                        PickLead::Photo(uri) => Some(crate::shared::photo_tile(self, uri, 36.0, p).into_any_element()),
                        PickLead::None => None,
                    };
                    let id = r.id.clone();
                    let mut row = div()
                        .id(ElementId::Name(format!("ed-pick-{i}").into()))
                        .w_full()
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .rounded_token(Radius::Control)
                        .px(px(10.0))
                        .py_token(Space::S)
                        .text_sm()
                        .cursor_pointer()
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_hover(cx.listener(move |this, hovered: &bool, _w, cx| {
                            if *hovered && this.doc_edit.pick_active != i {
                                this.doc_edit.pick_active = i;
                                cx.notify();
                            }
                        }))
                        .on_click(cx.listener(move |this, _ev, w, cx| this.ed_pick_apply(&id, w, cx))).pressable(None, 12.0, p);
                    row = if i == active { row.bg(p.surface_tertiary) } else { row.hover(move |s| s.bg(hover_row)) };
                    if let Some(l) = lead {
                        row = row.child(div().size(px(24.0)).flex_none().flex().items_center().justify_center().child(l));
                    }
                    row.child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .flex()
                            .flex_col()
                            .child(div().truncate().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(r.label))
                            .when(!r.sub.is_empty(), |c| c.child(div().truncate().text_xs().text_color(p.muted).child(r.sub))),
                    )
                    .into_any_element()
                })
                .collect()
        };
        let extra: Option<(&'static str, IconName)> = match kind {
            EdPick::Customer => Some(("Nuevo cliente", IconName::Plus)),
            EdPick::Catalog => Some(("Nuevo servicio", IconName::Plus)),
            EdPick::Project if !self.doc_edit.text("/projectId").is_empty() => Some(("Sin proyecto", IconName::Xmark)),
            _ => None,
        };
        let hover_default = p.surface_tertiary;
        let panel = div()
            .w(px(352.0))
            .rounded_token(Radius::Panel)
            .bg(p.overlay)
            .shadow(p.overlay_shadow())
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .capture_key_down(cx.listener(move |this, ev: &KeyDownEvent, _w, cx| match ev.keystroke.key.as_str() {
                "down" => {
                    this.doc_edit.pick_active = (this.doc_edit.pick_active + 1).min(n.saturating_sub(1));
                    cx.stop_propagation();
                    cx.notify();
                }
                "up" => {
                    this.doc_edit.pick_active = this.doc_edit.pick_active.saturating_sub(1);
                    cx.stop_propagation();
                    cx.notify();
                }
                "escape" => {
                    this.ed_close_menu(cx);
                    cx.stop_propagation();
                }
                _ => {}
            }))
            .p_token(Space::S)
            .flex()
            .flex_col()
            .gap(px(6.0))
            .child(hero_search_field(input, clear, focused, p))
            .child(scroll_shadow("ed-pick-ss", div().id("ed-pick-list").max_h(px(288.0)).overflow_y_scroll().flex().flex_col().gap(px(2.0)).children(list), ScrollAxis::Vertical, p.overlay))
            .children(extra.map(|(label, ico)| {
                div()
                    .id("ed-pick-extra")
                    .flex()
                    .items_center()
                    .gap_token(Space::S)
                    .rounded_token(Radius::Control)
                    .px(px(10.0))
                    .py_token(Space::S)
                    .text_sm()
                    .text_color(p.fg)
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover_default))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(icon(ico, 16.0, p.fg))
                    .child(label)
                    .on_click(cx.listener(move |this, _ev, w, cx| {
                        this.doc_edit.pick = None;
                        match kind {
                            EdPick::Customer => this.ed_open_form(ModalKind::NewCustomer, AfterForm::Customer, None, w, cx),
                            EdPick::Catalog => this.ed_open_form(ModalKind::NewCatalogItem, AfterForm::CatalogAdd, None, w, cx),
                            _ => this.ed_change(cx, |d, _| d["projectId"] = json!("")),
                        }
                    }))
            }));
        ed_float("pick", self.doc_edit.menu_seq, trigger_h, 6.0, false, panel)
    }

    /// La barra de cristal fija de arriba (`sw-glass sw-sticky-top`), por encima del contenido.
    pub(crate) fn render_doc_editor_bar(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.doc_edit.doc.is_null() {
            return None;
        }
        let p = self.theme.palette();
        let lg = self.view_w >= LG;
        let xl = self.view_w >= WIDE;
        let rec = self.doc_edit.record();
        let status = rec.computed_status();
        let kind = rec.doc_type.clone();
        let paid = !rec.payments.is_empty();
        let seq = self.doc_edit.menu_seq;
        let ghost_fg = btn_fg(BtnVariant::Ghost, p);
        let tertiary_fg = btn_fg(BtnVariant::Tertiary, p);

        let mut left = div().flex().flex_1().min_w(px(0.0)).items_center().gap(px(6.0)).when(lg, |d| d.flex_wrap());
        let back_kind = kind.clone();
        left = left.child(
            sm_btn("ed-back", BtnVariant::Ghost, true, p)
                .child(icon(IconName::ArrowLeft, 16.0, ghost_fg))
                .on_click(cx.listener(move |this, _ev, _w, cx| {
                    if this.doc_edit.dirty {
                        this.ed_save_now(cx);
                    }
                    this.go_section(documents::list_section(&back_kind), cx);
                })),
        );

        // `typeControl`.
        if kind == "invoice" || kind == "quote" {
            let mut wrap = div().relative().flex_none().child(
                sm_btn("ed-type", BtnVariant::Tertiary, false, p)
                    .child(icon(IconName::FileText, 16.0, tertiary_fg))
                    .child(title_of(&kind))
                    .child(icon(IconName::ChevronDown, 14.0, tertiary_fg))
                    .on_click(cx.listener(|this, _ev, _w, cx| this.ed_toggle_menu(EdMenu::Type, cx))),
            );
            if self.doc_edit.menu == Some(EdMenu::Type) {
                let items: Vec<AnyElement> = [("invoice", "Factura".to_string()), ("quote", format!("Cotización{}", if paid { " (tiene pagos)" } else { "" }))]
                    .into_iter()
                    .map(|(k, label)| {
                        let disabled = k == "quote" && paid;
                        let current = k == kind;
                        ed_item_rich(ElementId::Name(format!("ed-type-{k}").into()), None, label, None, Some(current), false, disabled, p)
                            .when(!disabled, |row| {
                                row.on_click(cx.listener(move |this, _ev, _w, cx| {
                                    this.ed_close_menu(cx);
                                    if !current {
                                        this.ed_change(cx, move |d, s| ed::change_type(d, k, s));
                                    }
                                }))
                            })
                            .into_any_element()
                    })
                    .collect();
                wrap = wrap.child(ed_float("type", seq, 32.0, 6.0, false, ed_menu_panel(192.0, items, p)));
            }
            left = left.child(wrap);
        } else {
            left = left.child(div().flex_none().child(hero_chip_sized(title_of(&kind), Tone::Default, ChipVariant::Soft, ChipSize::Md, None, false, p)));
        }
        let (st_label, st_tone) = forms::doc_status(&status);
        left = left.child(div().flex_none().child(hero_chip_sized(st_label, st_tone, ChipVariant::Soft, ChipSize::Sm, None, false, p)));
        if lg {
            left = left.children(self.ed_meta_controls(true, window, cx));
        }

        // Derecha: paneles, imprimir y la acción principal.
        let mut right = div().flex().flex_none().items_center().gap_token(Space::Xs);
        let panels = self.ed_panels();
        let open = self.doc_edit.panel.filter(|x| panels.contains(x));
        if lg {
            for panel in panels.iter().copied() {
                let active = open == Some(panel);
                let label = self.ed_panel_label(panel);
                let with_label = panel == EdPanel::Share;
                let fg = if active { p.fg } else { ghost_fg };
                let id = ElementId::Name(format!("ed-panel-{}", panel.key()).into());
                // El abierto, con el tinte de acento (y su hover) desde el principio.
                let mut b = if active {
                    sm_btn_colors(id, (p.accent.opacity(0.15), p.accent.opacity(0.2), p.fg, None), !with_label, p)
                } else {
                    sm_btn(id, BtnVariant::Ghost, !with_label, p)
                };
                b = b.child(icon(panel.icon(), 16.0, fg));
                if with_label {
                    b = b.child(label);
                } else {
                    b = b.tip(label, p);
                }
                right = right.child(b.on_click(cx.listener(move |this, _ev, _w, cx| this.ed_set_panel(panel, cx))));
            }
            right = right.child(
                sm_btn("ed-print", BtnVariant::Ghost, !xl, p)
                    .child(icon(IconName::Printer, 16.0, ghost_fg))
                    .when(xl, |b| b.child("Imprimir o PDF"))
                    .on_click(cx.listener(|this, _ev, _w, cx| this.ed_print(cx))),
            );
        }

        let docs = &self.snapshot.docs;
        let (primary, more) = actions_of(&rec, &status, |id| docs.iter().any(|d| d.id == id));
        let nodes = menu_nodes(&more);
        if let Some(a) = primary {
            let (k, target) = (a.id, a.target.clone());
            let label = if self.view_w >= 640.0 { a.label.clone() } else { short_primary(&a) };
            // Cada fila del menú con su acción; los separadores pasan a la fila de debajo.
            let mut acts: Vec<(&'static str, Option<String>)> = Vec::new();
            let mut items: Vec<MenuItem> = Vec::new();
            let mut sep = false;
            for n in &nodes {
                match n {
                    MenuNode::Sep => sep = true,
                    MenuNode::Item(x) => {
                        items.push(MenuItem::new(acts.len().to_string(), x.label.clone()).icon(x.icon).danger(x.danger).disabled(x.disabled).divider_before(std::mem::take(&mut sep)));
                        acts.push((x.id, x.target.clone()));
                    }
                }
            }
            right = right.child(crate::shared::split_menu(
                self,
                "ed-do",
                a.icon,
                label,
                BtnVariant::Primary,
                ControlSize::Sm,
                items,
                240.0,
                move |this, w, cx| this.ed_run(k, target.clone(), w, cx),
                move |this, key, w, cx| {
                    if let Some((k, target)) = key.parse::<usize>().ok().and_then(|i| acts.get(i)).cloned() {
                        this.ed_run(k, target, w, cx);
                    }
                },
                p,
                cx,
            ));
        } else {
            let more_panel = (self.doc_edit.menu == Some(EdMenu::More)).then(|| {
                let items: Vec<AnyElement> = nodes
                    .iter()
                    .enumerate()
                    .map(|(i, n)| match n {
                        MenuNode::Sep => ed_sep(p),
                        MenuNode::Item(a) => {
                            let (k, target, disabled) = (a.id, a.target.clone(), a.disabled);
                            ed_item(ElementId::Name(format!("ed-more-{i}").into()), Some(a.icon), a.label.clone(), None, a.danger, a.disabled, p)
                                .when(!disabled, |row| row.on_click(cx.listener(move |this, _ev, w, cx| this.ed_run(k, target.clone(), w, cx))))
                                .into_any_element()
                        }
                    })
                    .collect();
                ed_float("more", seq, 32.0, 6.0, true, ed_menu_panel(224.0, items, p))
            });
            right = right.child(
                div()
                    .relative()
                    .flex_none()
                    .child(
                        sm_btn("ed-more", BtnVariant::Ghost, true, p)
                            .child(icon(IconName::EllipsisVertical, 16.0, ghost_fg))
                            .on_click(cx.listener(|this, _ev, _w, cx| this.ed_toggle_menu(EdMenu::More, cx))),
                    )
                    .children(more_panel),
            );
        }

        let bar_cell = self.doc_edit.bar_h.clone();
        let bar = div()
            .relative()
            .w_full()
            .bg(p.glass)
            .border_1()
            .border_color(p.border)
            .shadow(p.overlay_shadow())
            .block_mouse_except_scroll()
            .flex()
            .items_center()
            .map(|d| if lg { d.flex_wrap().gap_token(Space::S).rounded(px(28.0)).p_token(Space::S) } else { d.gap(px(6.0)).rounded_full().p(px(6.0)) })
            .child(canvas(move |b, _w, _cx| bar_cell.set(f32::from(b.size.height)), |_, _, _, _| {}).absolute().size_full())
            .child(left)
            .child(right);
        Some(
            div()
                .absolute()
                .top(px(80.0))
                .left_0()
                .right_0()
                .px(px(28.0))
                .flex()
                .justify_center()
                .child(div().w_full().max_w(px(1640.0)).child(bar))
                .into_any_element(),
        )
    }

    /// Lo que va por encima de todo: la barra flotante de abajo (ventanas estrechas), la hoja de los
    /// paneles desde abajo (sin espacio al lado) y los `ConfirmDialog`.
    pub(crate) fn render_doc_editor_overlays(&mut self, mut root: Div, window: &mut Window, cx: &mut Context<Self>) -> Div {
        if self.editing_doc_id.is_none() || self.doc_edit.doc.is_null() {
            return root;
        }
        let p = self.theme.palette();
        let lg = self.view_w >= LG;
        let wide = self.view_w >= WIDE;
        let vh = f32::from(window.viewport_size().height);
        let panels = self.ed_panels();
        let open = self.doc_edit.panel.filter(|x| panels.contains(x));
        let ghost_fg = btn_fg(BtnVariant::Ghost, p);

        if let Some(bar) = self.render_doc_editor_bar(window, cx) {
            root = root.child(bar);
        }

        // Barra flotante oscura de inserción rápida al pie del editor en escritorio ancho.
        let kind = self.doc_edit.text("/type");
        if lg && kind != "receipt" {
            let quick: [(&'static str, IconName, &'static str); 6] = [
                ("text", IconName::FileText, "Añadir contenido"),
                ("image", IconName::Picture, "Añadir imagen"),
                ("testimonials", IconName::QuoteOpen, "Añadir testimonios"),
                ("numbers", IconName::ChartColumn, "Añadir cifras clave"),
                ("gallery", IconName::LayoutCellsLarge, "Añadir galería"),
                ("timeline", IconName::Calendar, "Añadir calendario"),
            ];
            let mut dock_btns: Vec<AnyElement> = quick
                .into_iter()
                .map(|(bk, ico, tip)| {
                    dock_icon_btn(ElementId::Name(format!("ed-dock-{bk}").into()), ico, p)
                        .tip(tip, p)
                        .on_click(cx.listener(move |this, _ev, _w, cx| this.sh_push_block(ed::block(bk, json!({})), cx)))
                        .into_any_element()
                })
                .collect();
            dock_btns.push(
                dock_icon_btn("ed-dock-more", IconName::Ellipsis, p)
                    .tip("Abrir panel de bloques", p)
                    .on_click(cx.listener(|this, _ev, _w, cx| this.ed_set_panel(EdPanel::Blocks, cx)))
                    .into_any_element(),
            );
            let dock = floating_insert_dock("ed-quick-dock", dock_btns, p);
            root = root.child(
                deferred(
                    div()
                        .absolute()
                        .bottom(px(16.0))
                        .left_0()
                        .right_0()
                        .when(wide && open.is_some(), |d| d.pr(px(400.0)))
                        .flex()
                        .justify_center()
                        .child(dock),
                )
                .with_priority(22),
            );
        }

        // `<nav aria-label="Herramientas del documento">` (solo por debajo de `lg`).
        if !lg {
            let has_link = self.ed_panel_label(EdPanel::Share) == "Enlace";
            let mut pill = div()
                .bg(p.glass)
                .border_1()
                .border_color(p.border)
                .rounded_full()
                .p(px(6.0))
                .shadow(p.overlay_shadow())
                .block_mouse_except_scroll()
                .flex()
                .items_center()
                .gap_token(Space::Xs);
            for panel in panels.iter().copied() {
                let active = open == Some(panel);
                let variant = if active { BtnVariant::Primary } else { BtnVariant::Ghost };
                let fg = btn_fg(variant, p);
                pill = pill.child(
                    sm_btn(ElementId::Name(format!("ed-nav-{}", panel.key()).into()), variant, false, p)
                        .child(icon(panel.icon(), 16.0, fg))
                        .child(self.ed_panel_label(panel))
                        .when(panel == EdPanel::Share && has_link && !active, |b| b.child(div().size(px(6.0)).rounded_full().bg(p.success)))
                        .on_click(cx.listener(move |this, _ev, _w, cx| this.ed_set_panel(panel, cx))),
                );
            }
            pill = pill.child(
                sm_btn("ed-nav-pdf", BtnVariant::Ghost, false, p)
                    .child(icon(IconName::Printer, 16.0, ghost_fg))
                    .child("PDF")
                    .on_click(cx.listener(|this, _ev, _w, cx| this.ed_print(cx))),
            );
            root = root.child(div().absolute().bottom(px(10.0)).left_0().right_0().px_token(Space::M).flex().justify_center().child(pill));
        }

        // En ventanas sin sitio al lado, el panel sale como una hoja desde abajo (`Sheet`).
        if let (Some(panel), false) = (open, wide) {
            let body = self.render_panel_body(panel, window, cx);
            let title = self.ed_panel_label(panel);
            let sheet = div()
                .w_full()
                .max_w(px(540.0))
                .max_h(px(vh * 0.88))
                .rounded_t(px(28.0))
                .bg(p.overlay)
                .shadow(p.overlay_shadow())
                .occlude()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .px_token(Space::L)
                .pt_token(Space::S)
                .flex()
                .flex_col()
                .child(div().w_full().flex().justify_center().pb_token(Space::S).child(div().w(px(36.0)).h(px(4.0)).rounded_full().bg(p.muted.opacity(0.35))))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .pb_token(Space::M)
                        .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child(title))
                        .child(close_button("ed-sheet-x", p).on_click(cx.listener(move |this, _ev, _w, cx| this.ed_set_panel(panel, cx)))),
                )
                .child(scroll_shadow("ed-sheet-ss", div().id("ed-sheet-body").flex_1().min_h(px(0.0)).overflow_y_scroll().pb(px(20.0)).flex().flex_col().gap_token(Space::L).child(body), ScrollAxis::Vertical, p.overlay));
            root = root.child(
                deferred(
                    div()
                        .id("ed-sheet-backdrop")
                        .absolute()
                        .inset_0()
                        .bg(p.backdrop)
                        .flex()
                        .flex_col()
                        .justify_end()
                        .items_center()
                        .on_mouse_down(MouseButton::Left, cx.listener(move |this, _ev, _w, cx| this.ed_set_panel(panel, cx)))
                        .child(animate_modal_enter(ElementId::Name(format!("ed-sheet-{}", self.drawer_seq).into()), sheet)),
                )
                .with_priority(40),
            );
        }

        // `ConfirmDialog`s.
        if let Some(ask) = self.doc_edit.ask.clone() {
            let rec = self.doc_edit.record();
            let kind = rec.doc_type.clone();
            let (tone, heading, body, confirm): (Tone, String, String, &str) = match &ask {
                EdAsk::Delete => {
                    let receipts = if kind == "invoice" {
                        rec.payments
                            .iter()
                            .filter(|x| !x.receipt_id.is_empty() && self.snapshot.docs.iter().any(|d| d.id == x.receipt_id))
                            .count()
                    } else {
                        0
                    };
                    let what = format!("{} {}", title_of(&kind).to_lowercase(), rec.number).trim().to_string();
                    (
                        Tone::Danger,
                        format!("¿Eliminar {} {what}?", if kind == "receipt" { "el" } else { "la" }),
                        match receipts {
                            0 => "No se puede deshacer.".into(),
                            1 => "También se borra su recibo.".into(),
                            n => format!("También se borran sus {n} recibos."),
                        },
                        "Eliminar",
                    )
                }
                EdAsk::Template(key) => {
                    let lbl = ed::DOC_TEMPLATES
                        .iter()
                        .find(|t| t.key == *key)
                        .map(|t| t.label)
                        .unwrap_or_else(|| ed::proposal_template(key).1);
                    (
                        Tone::Accent,
                        format!("¿Empezar desde «{lbl}»?"),
                        "Se actualizan los bloques, notas y líneas de este documento.".into(),
                        "Usar plantilla",
                    )
                }
                EdAsk::UserTemplate(_, label) => (
                    Tone::Accent,
                    format!("¿Aplicar «{label}»?"),
                    "Se reemplazan las líneas, bloques y notas actuales por los de tu plantilla.".into(),
                    "Aplicar plantilla",
                ),
                EdAsk::Unshare => (Tone::Danger, "¿Desactivar el enlace?".into(), "Quien lo tenga ya no podrá abrirlo.".into(), "Desactivar"),
                EdAsk::DeletePayment(pid) => {
                    let pay = rec.payments.iter().find(|x| &x.id == pid);
                    let amount = pay.map(|x| x.amount).unwrap_or(0.0);
                    let has_receipt = pay.is_some_and(|x| !x.receipt_id.is_empty() && self.snapshot.docs.iter().any(|d| d.id == x.receipt_id));
                    (
                        Tone::Danger,
                        format!("¿Borrar el pago de {}?", money(amount, &rec.currency)),
                        if has_receipt { "Su recibo también se borra.".into() } else { String::new() },
                        "Borrar",
                    )
                }
            };
            root = root.child(
                deferred(alert_dialog_status(
                    self.alert_seq,
                    tone,
                    heading,
                    body,
                    hero_button_md("ed-ask-cancel", None, "Cancelar", BtnVariant::Tertiary, p)
                        .on_click(cx.listener(|this, _ev, _w, cx| {
                            this.doc_edit.ask = None;
                            cx.notify();
                        }))
                        .into_any_element(),
                    hero_button_md("ed-ask-ok", None, confirm, if tone == Tone::Danger { BtnVariant::Danger } else { BtnVariant::Primary }, p)
                        .on_click(cx.listener(|this, _ev, _w, cx| this.ed_confirm(cx)))
                        .into_any_element(),
                    p,
                ))
                .with_priority(50),
            );
        }
        root
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use schwarck_core::models::DocPaymentRecord;

    fn ids(nodes: &[MenuNode]) -> Vec<String> {
        menu_nodes(nodes)
            .iter()
            .map(|n| match n {
                MenuNode::Sep => "-".to_string(),
                MenuNode::Item(a) => a.id.to_string(),
            })
            .collect()
    }

    fn doc(kind: &str) -> DocRecord {
        DocRecord { doc_type: kind.into(), currency: "USD".into(), ..Default::default() }
    }

    #[test]
    fn drafts_send_first_and_invoices_collect() {
        let (p, more) = actions_of(&doc("invoice"), "draft", |_| false);
        assert_eq!(p.unwrap().id, "send");
        assert_eq!(ids(&more), ["dup", "-", "delete"]);

        let mut inv = doc("invoice");
        inv.items = vec![schwarck_core::models::DocLineItem { qty: 1.0, price: 100.0, ..Default::default() }];
        inv.payments = vec![DocPaymentRecord { amount: 40.0, ..Default::default() }];
        let (p, more) = actions_of(&inv, "partial", |_| false);
        let p = p.unwrap();
        assert_eq!((p.id, p.label.as_str()), ("pay", "Registrar pago"));
        let nodes = menu_nodes(&more);
        let MenuNode::Item(first) = &nodes[0] else { panic!("primero es una acción") };
        assert_eq!(first.label, "Volver a borrador (tiene pagos)");
        assert!(first.disabled);
        assert_eq!(ids(&more), ["draft", "void", "dup", "-", "delete"]);

        let (p, _) = actions_of(&doc("invoice"), "void", |_| false);
        assert_eq!(p.unwrap().label, "Reactivar");
    }

    #[test]
    fn quotes_convert_and_linked_ones_open_their_invoice() {
        let (p, more) = actions_of(&doc("quote"), "sent", |_| false);
        assert_eq!(p.unwrap().id, "convert");
        assert_eq!(ids(&more), ["convert-project", "accepted", "declined", "draft", "dup", "-", "delete"]);

        let mut q = doc("quote");
        q.invoice_id = "f1".into();
        let (p, more) = actions_of(&q, "accepted", |id| id == "f1");
        let p = p.unwrap();
        assert_eq!((p.id, p.target.as_deref()), ("goinvoice", Some("f1")));
        assert_eq!(ids(&more), ["reopen", "dup", "-", "delete"]);

        let (p, more) = actions_of(&doc("proposal"), "declined", |_| false);
        assert_eq!(p.unwrap().id, "reopen");
        assert_eq!(ids(&more), ["dup", "-", "delete"]);

        let (p, more) = actions_of(&doc("proposal"), "draft", |_| false);
        assert_eq!(p.unwrap().id, "send");
        assert_eq!(ids(&more), ["convert", "convert-project", "dup", "-", "delete"]);
    }

    #[test]
    fn receipts_only_open_an_existing_invoice() {
        let mut r = doc("receipt");
        r.invoice_id = "f9".into();
        let (p, more) = actions_of(&r, "issued", |_| false);
        assert!(p.is_none());
        assert_eq!(ids(&more), ["delete"]);
        let (p, _) = actions_of(&r, "issued", |id| id == "f9");
        assert_eq!(p.unwrap().id, "goinvoice");
    }

    #[test]
    fn menu_nodes_drop_stray_separators() {
        let a = |id: &'static str| MenuNode::Item(EdAction::new(id, id, IconName::Copy));
        let nodes = [MenuNode::Sep, a("x"), MenuNode::Sep, MenuNode::Sep, a("y"), MenuNode::Sep];
        assert_eq!(ids(&nodes), ["x", "-", "y"]);
    }

    #[test]
    fn set_path_writes_objects_and_arrays() {
        let mut d = json!({ "items": [{ "name": "" }], "from": {} });
        set_path(&mut d, "/items/0/name", json!("Logo"));
        set_path(&mut d, "/from/email", json!("a@b.c"));
        set_path(&mut d, "/items/3/name", json!("no"));
        assert_eq!(d["items"][0]["name"], "Logo");
        assert_eq!(d["from"]["email"], "a@b.c");
        assert_eq!(d["items"].as_array().unwrap().len(), 1);
        assert_eq!(num_value(2.0), json!(2));
        assert_eq!(num_value(2.5), json!(2.5));
    }
}
