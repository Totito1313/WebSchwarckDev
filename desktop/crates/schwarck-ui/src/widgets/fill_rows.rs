//! [`FillRows`]: una lista que enseña tantas filas como quepan en el alto que le toca.
//!
//! En un tablero, el alto de un widget lo pone el más alto de su fila: una lista con un número fijo
//! de filas deja un hueco debajo junto a un vecino grande. Esta coloca sus `min` primeras filas (que
//! son las que dan su alto propio), mide lo que sobra y añade las que entran. Lo que no cabe no se
//! dibuja: no hay filas cortadas ni una barra que se quede con la rueda de la página.

use crate::tokens::{Space, UiTokenExt};
use crate::widgets::widget_columns;
use gpui::{AnyElement, App, ElementId, IntoElement, ParentElement, RenderOnce, Styled, Window, canvas, div, px};
use std::cell::Cell;
use std::rc::Rc;

/// Más filas no caben ni en el widget más alto.
pub const FILL_MAX: usize = 48;

#[derive(IntoElement)]
pub struct FillRows {
    id: ElementId,
    cols: u16,
    min: usize,
    gap: Space,
    rows: Vec<AnyElement>,
}

impl FillRows {
    /// `min` son las líneas que se ven siempre (cada una con `cols` filas en ancho).
    pub fn new(id: impl Into<ElementId>, min: usize) -> Self {
        Self { id: id.into(), cols: 1, min: min.max(1), gap: Space::Xs, rows: Vec::new() }
    }

    pub fn child(mut self, row: impl IntoElement) -> Self {
        self.rows.push(row.into_any_element());
        self
    }

    /// Las filas, de la primera a la última. Con unas decenas sobra: solo se pintan las que caben.
    pub fn children(mut self, rows: impl IntoIterator<Item = impl IntoElement>) -> Self {
        self.rows.extend(rows.into_iter().take(FILL_MAX).map(IntoElement::into_any_element));
        self
    }

    pub fn columns(mut self, cols: u16) -> Self {
        self.cols = cols.max(1);
        self
    }

    pub fn gap(mut self, gap: Space) -> Self {
        self.gap = gap;
        self
    }
}

/// Las líneas que caben de más: con `own` de alto para `min` líneas y `avail` en total.
pub fn extra_lines(avail: f32, own: f32, min: usize, gap: f32) -> usize {
    if own <= 1.0 || avail <= own {
        return 0;
    }
    let pitch = (own + gap) / min.max(1) as f32;
    ((avail - own + 0.5) / pitch).floor().max(0.0) as usize
}

impl RenderOnce for FillRows {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        // (alto disponible, alto de las primeras) del dibujo anterior.
        let size = window.use_keyed_state(self.id, cx, |_, _| (0.0f32, 0.0f32));
        let (avail, own) = *size.read(cx);
        let (cols, gap) = (self.cols, self.gap);
        let lines = self.rows.len().div_ceil(cols as usize);
        let min = self.min.min(lines).max(1);
        let extra = extra_lines(avail, own, min, gap.f32()).min(lines - min.min(lines));

        let mut rows = self.rows;
        rows.truncate((min + extra) * cols as usize);
        let rest = rows.split_off((min * cols as usize).min(rows.len()));
        let measured = Rc::new(Cell::new(0.0f32));
        let seen = measured.clone();
        div()
            .relative()
            .w_full()
            .flex_1()
            .child(div().relative().child(widget_columns(cols, gap).children(rows)).child(canvas(move |b, _, _| measured.set(b.size.height.into()), |_, _, _, _| {}).absolute().size_full()))
            .children((!rest.is_empty()).then(|| div().absolute().left_0().right_0().top(px(own + gap.f32())).child(widget_columns(cols, gap).children(rest))))
            .child(
                canvas(
                    move |b, window, cx| {
                        let now = (f32::from(b.size.height), seen.get());
                        let old = *size.read(cx);
                        if (now.0 - old.0).abs() > 0.5 || (now.1 - old.1).abs() > 0.5 {
                            size.update(cx, |s, _| *s = now);
                            window.request_animation_frame();
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full(),
            )
            .gap_token(gap)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_whole_rows_are_added() {
        // Cuatro filas de 50 con 4 de separación miden 212; cada una más pide 54.
        assert_eq!([0.0, 212.0, 260.0, 266.0, 330.0, 900.0].map(|h| extra_lines(h, 212.0, 4, 4.0)), [0, 0, 0, 1, 2, 12]);
        assert_eq!(extra_lines(500.0, 0.0, 4, 4.0), 0);
    }
}
