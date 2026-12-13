//! `Toolbar` compartido (`#[derive(IntoElement)]` + `RenderOnce`) de `schwarck-ui`.
//! Barra única para pestañas + filtros + buscador (`SearchField`) + acciones en una fila a lo
//! ancho (`1280 px`) que baja limpiamente a dos filas en ventanas estrechas.

use crate::inputs::SearchField;
use crate::tokens::{Space, UiTokenExt};
use gpui::prelude::FluentBuilder;
use gpui::{AnyElement, App, InteractiveElement, IntoElement, ParentElement, RenderOnce, SharedString, Styled, Window, div, px};

#[derive(IntoElement)]
pub struct Toolbar {
    id: SharedString,
    left: Option<AnyElement>,
    filters: Vec<AnyElement>,
    search: Option<AnyElement>,
    actions: Vec<AnyElement>,
    fill_left: bool,
}

impl Toolbar {
    pub fn new(id: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            left: None,
            filters: Vec::new(),
            search: None,
            actions: Vec::new(),
            fill_left: false,
        }
    }

    /// Bloque izquierdo: normalmente [`crate::inputs::Tabs`] o [`crate::inputs::Segmented`].
    pub fn left(mut self, el: impl IntoElement) -> Self {
        self.left = Some(el.into_any_element());
        self
    }

    pub fn filter(mut self, el: impl IntoElement) -> Self {
        self.filters.push(el.into_any_element());
        self
    }

    pub fn filters(mut self, items: impl IntoIterator<Item = impl IntoElement>) -> Self {
        self.filters.extend(items.into_iter().map(IntoElement::into_any_element));
        self
    }

    /// Campo de búsqueda estándar [`SearchField`].
    pub fn search(mut self, field: SearchField) -> Self {
        self.search = Some(field.into_any_element());
        self
    }

    /// Versión opcional cuando una vista (p. ej. Leads › Análisis) oculta el buscador.
    pub fn search_opt(mut self, field: Option<SearchField>) -> Self {
        self.search = field.map(IntoElement::into_any_element);
        self
    }

    /// Las pestañas ocupan lo que dejan los mandos y se deslizan (con su sombra) si no caben, en vez
    /// de mandar los mandos a otra fila. Solo baja a dos filas si no quedan ni 320 px para ellas.
    /// Para barras con muchas pestañas (`Tabs::scrollable`).
    pub fn fill_left(mut self) -> Self {
        self.fill_left = true;
        self
    }

    pub fn action(mut self, el: impl IntoElement) -> Self {
        self.actions.push(el.into_any_element());
        self
    }

    pub fn actions(mut self, items: impl IntoIterator<Item = impl IntoElement>) -> Self {
        self.actions.extend(items.into_iter().map(IntoElement::into_any_element));
        self
    }
}

impl RenderOnce for Toolbar {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let id = self.id;
        let row = div()
            .debug_selector(move || id.to_string())
            .w_full()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_token(Space::M);

        if let Some(left) = self.left {
            let mut right_items: Vec<AnyElement> = Vec::with_capacity(self.filters.len() + self.actions.len() + 1);
            right_items.extend(self.filters);
            if let Some(s) = self.search {
                right_items.push(s);
            }
            right_items.extend(self.actions);

            let left_box = if self.fill_left {
                div().flex_1().flex_basis(px(0.0)).min_w(px(320.0)).max_w_full().child(left)
            } else {
                div().min_w(px(0.0)).max_w_full().child(left)
            };
            let mut out = row.child(left_box);
            if !right_items.is_empty() {
                let fill = self.fill_left;
                out = out.child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .justify_end()
                        .gap_token(Space::S)
                        // Con las pestañas llenando el resto, los mandos guardan su ancho.
                        .when(fill, |d| d.flex_none())
                        .children(right_items),
                );
            }
            out
        } else {
            // Sin pestañas a la izquierda (p. ej. Clientes, Tareas): buscador + filtros a la
            // izquierda y acciones a la derecha.
            let mut start_items: Vec<AnyElement> = Vec::with_capacity(self.filters.len() + 1);
            if let Some(s) = self.search {
                start_items.push(s);
            }
            start_items.extend(self.filters);

            let mut out = row.child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_token(Space::S)
                    .children(start_items),
            );
            if !self.actions.is_empty() {
                out = out.child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .justify_end()
                        .gap_token(Space::S)
                        .children(self.actions),
                );
            }
            out
        }
    }
}
