//! `SearchField` cerrado (`#[derive(IntoElement)]` + `RenderOnce`) de `schwarck-ui`.
//! Cierra el punto #52 de `PLAN_UX_COMPONENTES.md`: un solo sistema de anchos (`Sm` 240 px,
//! `Md` 320 px, o `Full` para popovers/paneles), en vez de 240/256/288/384 px a mano.

use crate::fields::{hero_search_field, search_clear_button};
use crate::tokens::Palette;
use gpui::{
    AnyElement, App, ElementId, IntoElement, ParentElement, RenderOnce,
    StatefulInteractiveElement, Styled, Window, div, px,
};
use std::rc::Rc;

/// Anchos oficiales de [`SearchField`] (`PLAN_UX_COMPONENTES.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SearchWidth {
    /// 240 px — estándar en barras de herramientas con pestañas y filtros (`Toolbar`).
    #[default]
    Sm,
    /// 320 px — estándar cuando la barra tiene pocos filtros o búsqueda protagonista.
    Md,
    /// 100 % del contenedor padre (p. ej. popovers, diálogos o pantallas estrechas).
    Full,
}

impl SearchWidth {
    pub const fn px_f32(self) -> Option<f32> {
        match self {
            SearchWidth::Sm => Some(240.0),
            SearchWidth::Md => Some(320.0),
            SearchWidth::Full => None,
        }
    }
}

type ClearFn = Rc<dyn Fn(&mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct SearchField {
    input: AnyElement,
    width: SearchWidth,
    focused: bool,
    clear_btn: Option<AnyElement>,
    clear_spec: Option<(ElementId, ClearFn)>,
    p: Palette,
}

impl SearchField {
    pub fn new(input: impl IntoElement, p: Palette) -> Self {
        Self {
            input: input.into_any_element(),
            width: SearchWidth::Sm,
            focused: false,
            clear_btn: None,
            clear_spec: None,
            p,
        }
    }

    pub fn width(mut self, width: SearchWidth) -> Self {
        self.width = width;
        self
    }

    pub fn focused(mut self, focused: bool) -> Self {
        self.focused = focused;
        self
    }

    /// Muestra el botón `×` de limpiar cuando `visible` es `true` y ejecuta `on_clear` al pulsar.
    pub fn clear_action(
        mut self,
        id: impl Into<ElementId>,
        visible: bool,
        on_clear: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        if visible {
            self.clear_spec = Some((id.into(), Rc::new(on_clear)));
        }
        self
    }

    /// Alternativa cuando el llamador ya construyó el botón de limpiar.
    pub fn clear_button(mut self, btn: Option<AnyElement>) -> Self {
        self.clear_btn = btn;
        self
    }
}

impl RenderOnce for SearchField {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let p = self.p;
        let clear = self.clear_btn.or_else(|| {
            self.clear_spec.map(|(id, cb)| {
                search_clear_button(id, p)
                    .on_click(move |_ev, window, cx| {
                        cx.stop_propagation();
                        cb(window, cx);
                    })
                    .into_any_element()
            })
        });

        let field = hero_search_field(self.input, clear, self.focused, p);
        match self.width.px_f32() {
            Some(w) => div().w(px(w)).max_w_full().flex_none().child(field),
            None => div().w_full().min_w(px(0.0)).child(field),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_widths_match_plan_spec() {
        assert_eq!(SearchWidth::Sm.px_f32(), Some(240.0));
        assert_eq!(SearchWidth::Md.px_f32(), Some(320.0));
        assert_eq!(SearchWidth::Full.px_f32(), None);
    }
}
