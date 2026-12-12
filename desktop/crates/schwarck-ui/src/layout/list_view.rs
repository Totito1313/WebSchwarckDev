//! `ListView` cerrado (`#[derive(IntoElement)]` + `RenderOnce`) de `schwarck-ui`.
//! Unifica las tablas de Ventas, Dinero y Trabajo (Leads, Propuestas, Cotizaciones, Facturas,
//! Clientes, Gastos, Cobros y Tareas) con `Toolbar` opcional arriba, `data_grid_shell`, grupos
//! opcionales, estado vacío estándar y [`ScrollArea::horizontal`] con sombra lateral siempre.

use crate::controls::{CheckState, hero_checkbox};
use crate::datagrid::data_grid_shell;
use crate::layout::ScrollArea;
use crate::tokens::{ControlSize, Palette, Radius, Space, TextStyle, UiTokenExt};
use gpui::{
    AnyElement, App, Div, ElementId, FontWeight, InteractiveElement, IntoElement, MouseButton,
    ParentElement, RenderOnce, SharedString, StatefulInteractiveElement, Styled, Window, div, px,
};

/// Cabecera de columna no ordenable con las mismas medidas y tipografía que `grid_col_header`.
pub fn list_plain_header(
    label: impl Into<SharedString>,
    width_px: Option<f32>,
    align_right: bool,
    p: Palette,
) -> AnyElement {
    let mut cell = div()
        .h_control(ControlSize::Md)
        .px(px(14.0))
        .flex()
        .items_center()
        .text_token(TextStyle::Caption)
        .font_weight(FontWeight::MEDIUM)
        .text_color(p.muted)
        .child(label.into());
    cell = match width_px {
        Some(w) => cell.w(px(w)).flex_none(),
        None => cell.flex_1().min_w(px(0.0)),
    };
    if align_right {
        cell = cell.justify_end();
    }
    cell.into_any_element()
}

/// Celda de una fila con las mismas medidas que su cabecera ([`list_plain_header`]).
pub fn list_cell(width_px: Option<f32>, align_right: bool) -> Div {
    let cell = div().px(px(14.0)).flex().items_center().min_w(px(0.0));
    let cell = match width_px {
        Some(w) => cell.w(px(w)).flex_none(),
        None => cell.flex_1(),
    };
    if align_right { cell.justify_end() } else { cell }
}

/// Hueco estándar de 48 px en la cabecera para la columna de menú de acciones por fila.
pub fn list_actions_header() -> AnyElement {
    div().w(px(48.0)).flex_none().into_any_element()
}

/// Celda de cabecera con casilla «marcar todos» (`40 px`).
pub fn list_select_header(
    id: impl Into<ElementId>,
    state: CheckState,
    on_toggle: impl Fn(&mut Window, &mut App) + 'static,
    p: Palette,
) -> AnyElement {
    div()
        .w(px(40.0))
        .flex_none()
        .flex()
        .justify_center()
        .child(
            hero_checkbox(id, "", None, state, false, false, p)
                .on_click(move |_ev, window, cx| on_toggle(window, cx)),
        )
        .into_any_element()
}

/// Celda de fila con casilla de selección (`40 px`) que no propaga el clic hacia la fila.
pub fn list_select_cell(
    id: impl Into<ElementId>,
    selected: bool,
    on_toggle: impl Fn(&mut Window, &mut App) + 'static,
    p: Palette,
) -> AnyElement {
    let state = if selected { CheckState::Checked } else { CheckState::Unchecked };
    div()
        .w(px(40.0))
        .flex_none()
        .flex()
        .justify_center()
        .child(
            hero_checkbox(id, "", None, state, false, false, p)
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_ev, window, cx| on_toggle(window, cx)),
        )
        .into_any_element()
}

/// Fila de cabecera de grupo dentro de un [`ListView`] (p. ej. meses en Gastos).
pub fn list_group_row(
    is_first: bool,
    title: impl Into<SharedString>,
    meta: Option<SharedString>,
    trailing: Option<SharedString>,
    trailing_pad_right: f32,
    p: Palette,
) -> AnyElement {
    let mut left = div()
        .flex()
        .items_center()
        .gap_token(Space::S)
        .text_token(TextStyle::Caption)
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(p.fg)
        .child(title.into());
    if let Some(m) = meta {
        left = left.child(div().font_weight(FontWeight::NORMAL).text_color(p.muted).child(m));
    }

    let mut row = div()
        .w_full()
        .flex()
        .items_center()
        .justify_between()
        .gap_token(Space::M)
        .px(px(18.0))
        .py_token(Space::S)
        .bg(p.surface_secondary.opacity(0.6))
        .child(left);
    if is_first {
        row = row.rounded_tl(px(15.0)).rounded_tr(px(15.0));
    }
    if let Some(tr) = trailing {
        row = row.child(
            div()
                .pr(px(trailing_pad_right.max(0.0)))
                .text_token(TextStyle::Caption)
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(p.fg)
                .child(tr),
        );
    }
    row.into_any_element()
}

/// Tabla cerrada con `Toolbar` opcional arriba, scroll horizontal con sombra lateral, grupos y pie.
#[derive(IntoElement)]
pub struct ListView {
    id: ElementId,
    toolbar: Option<AnyElement>,
    min_width: f32,
    headers: Vec<AnyElement>,
    rows: Vec<AnyElement>,
    empty_message: Option<SharedString>,
    empty_element: Option<AnyElement>,
    keep_headers_on_empty: bool,
    footer: Option<AnyElement>,
    p: Palette,
}

impl ListView {
    pub fn new(id: impl Into<ElementId>, p: Palette) -> Self {
        Self {
            id: id.into(),
            toolbar: None,
            min_width: 680.0,
            headers: Vec::new(),
            rows: Vec::new(),
            empty_message: None,
            empty_element: None,
            keep_headers_on_empty: false,
            footer: None,
            p,
        }
    }

    /// Barra de herramientas encima de la tabla (habitualmente [`crate::layout::Toolbar`]).
    pub fn toolbar(mut self, el: impl IntoElement) -> Self {
        self.toolbar = Some(el.into_any_element());
        self
    }

    /// Ancho mínimo de la tabla antes de activar el deslizamiento horizontal con sombra.
    pub fn min_width(mut self, width_px: f32) -> Self {
        self.min_width = width_px.max(320.0);
        self
    }

    pub fn headers(mut self, headers: Vec<AnyElement>) -> Self {
        self.headers = headers;
        self
    }

    pub fn rows(mut self, rows: Vec<AnyElement>) -> Self {
        self.rows = rows;
        self
    }

    /// Añade un bloque agrupado con fila de cabecera (p. ej. mes) seguido de sus filas.
    pub fn group(
        mut self,
        title: impl Into<SharedString>,
        meta: Option<SharedString>,
        trailing: Option<SharedString>,
        trailing_pad_right: f32,
        rows: Vec<AnyElement>,
    ) -> Self {
        let is_first = self.rows.is_empty();
        self.rows.push(list_group_row(is_first, title, meta, trailing, trailing_pad_right, self.p));
        self.rows.extend(rows);
        self
    }

    /// Mensaje de estado vacío (caja punteada `Radius::Panel`, o fila interior si `keep_headers_on_empty`).
    pub fn empty_message(mut self, text: impl Into<SharedString>) -> Self {
        self.empty_message = Some(text.into());
        self
    }

    /// Estado vacío personalizado (p. ej. `empty_state`).
    pub fn empty_element(mut self, el: impl IntoElement) -> Self {
        self.empty_element = Some(el.into_any_element());
        self
    }

    /// Mantiene visibles las cabeceras de la tabla cuando no hay filas y muestra el aviso dentro.
    pub fn keep_headers_on_empty(mut self, yes: bool) -> Self {
        self.keep_headers_on_empty = yes;
        self
    }

    /// Pie debajo de la tabla (p. ej. paginación «Mostrar más»).
    pub fn footer(mut self, el: impl IntoElement) -> Self {
        self.footer = Some(el.into_any_element());
        self
    }
}

impl RenderOnce for ListView {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let p = self.p;
        let is_empty = self.rows.is_empty();

        let body: AnyElement = if is_empty && !self.keep_headers_on_empty {
            if let Some(custom) = self.empty_element {
                custom
            } else {
                let msg = self.empty_message.unwrap_or_else(|| "No hay nada con esos filtros.".into());
                div()
                    .w_full()
                    .rounded_token(Radius::Panel)
                    .border_1()
                    .border_dashed()
                    .border_color(p.border)
                    .px_token(Space::Xl)
                    .py(px(40.0))
                    .text_center()
                    .text_token(TextStyle::Body)
                    .text_color(p.muted)
                    .child(msg)
                    .into_any_element()
            }
        } else {
            let table_rows = if is_empty {
                let msg = self.empty_message.unwrap_or_else(|| "No hay resultados.".into());
                vec![
                    div()
                        .w_full()
                        .p_token(Space::Xl)
                        .text_center()
                        .text_token(TextStyle::Body)
                        .text_color(p.muted)
                        .child(msg)
                        .into_any_element(),
                ]
            } else {
                self.rows
            };

            let table = data_grid_shell(None, self.headers, table_rows, p);
            ScrollArea::horizontal(self.id, p.surface)
                .radius(Radius::Card)
                .child(div().flex_1().min_w(px(self.min_width)).child(table))
                .into_any_element()
        };

        let mut wrap = div().w_full().flex().flex_col().gap_token(Space::M);
        if let Some(tb) = self.toolbar {
            wrap = wrap.child(tb);
        }
        wrap = wrap.child(body);
        if let Some(ft) = self.footer {
            wrap = wrap.child(ft);
        }
        wrap
    }
}
