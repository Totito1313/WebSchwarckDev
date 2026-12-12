//! `SegmentBar`: barra repartida en tramos de color (etapas de un mes, tipos de archivo…).
//!
//! GPUI no recorta a los hijos con las esquinas del padre: un tramo cuadrado dentro de un riel
//! redondeado asoma por las puntas. Aquí cada tramo es su propia píldora, con 2 px entre uno y otro.

use gpui::{App, Hsla, IntoElement, ParentElement, RenderOnce, Styled, Window, div, px};

#[derive(IntoElement)]
pub struct SegmentBar {
    parts: Vec<(f32, Hsla)>,
    total: f32,
    height: f32,
    track: Hsla,
}

impl SegmentBar {
    /// `total` es lo que mide la barra entera; si los tramos suman más, manda la suma.
    pub fn new(total: f32, track: Hsla) -> Self {
        Self { parts: Vec::new(), total, height: 8.0, track }
    }

    pub fn height(mut self, px_h: f32) -> Self {
        self.height = px_h.max(2.0);
        self
    }

    pub fn part(mut self, value: f32, color: Hsla) -> Self {
        self.parts.push((value, color));
        self
    }
}

/// Cuánto crece cada tramo (en %) y lo que queda vacío al final. Los tramos sin nada no ocupan.
pub fn segment_shares(values: &[f32], total: f32) -> (Vec<Option<f32>>, f32) {
    let clean = |v: f32| if v.is_finite() && v > 0.0 { v } else { 0.0 };
    let sum: f32 = values.iter().map(|v| clean(*v)).sum();
    let whole = clean(total).max(sum);
    if whole <= 0.0 {
        return (values.iter().map(|_| None).collect(), 100.0);
    }
    let shares = values.iter().map(|v| (clean(*v) > 0.0).then(|| clean(*v) / whole * 100.0)).collect();
    (shares, (whole - sum) / whole * 100.0)
}

impl RenderOnce for SegmentBar {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let (h, r) = (px(self.height), px(self.height / 2.0));
        let (shares, rest) = segment_shares(&self.parts.iter().map(|(v, _)| *v).collect::<Vec<_>>(), self.total);
        let mut bar = div().w_full().h(h).flex_none().flex().gap(px(2.0)).rounded(r).bg(self.track);
        for ((_, color), share) in self.parts.into_iter().zip(shares) {
            if let Some(share) = share {
                bar = bar.child(div().h_full().min_w(h).rounded(r).bg(color).flex_basis(px(0.0)).flex_grow(share));
            }
        }
        if rest > 0.05 {
            bar = bar.child(div().h_full().flex_basis(px(0.0)).flex_grow(rest));
        }
        bar
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shares_fill_the_bar_without_overflowing() {
        // 5 de 3: la barra se llena justo, no se pasa.
        assert_eq!(segment_shares(&[0.0, 0.0, 5.0], 3.0), (vec![None, None, Some(100.0)], 0.0));
        assert_eq!(segment_shares(&[1.0, 1.0], 4.0), (vec![Some(25.0), Some(25.0)], 50.0));
        assert_eq!(segment_shares(&[0.0], 0.0), (vec![None], 100.0));
        assert_eq!(segment_shares(&[f32::NAN, -2.0], 2.0), (vec![None, None], 100.0));
    }
}
