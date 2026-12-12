//! `WidgetFrame` cerrado (`#[derive(IntoElement)]` + `RenderOnce`) de `schwarck-ui`.
//! Regla 3 y punto #24 de `PLAN_UX_COMPONENTES.md`: el marco y su cuerpo llenan siempre el alto
//! disponible (`h_full().flex_1()`) para igualar al vecino más alto de la fila sin huecos negros.

use crate::icons::{IconName, icon};
use crate::tokens::{Palette, Space, TextStyle, UiTokenExt};
use crate::widgets::{Density, WidgetSize};
use gpui::{
    AnyElement, App, InteractiveElement, IntoElement, ParentElement, RenderOnce, SharedString,
    Styled, Window, div, px,
};

#[derive(IntoElement)]
pub struct WidgetFrame {
    title: SharedString,
    description: Option<SharedString>,
    icon: Option<IconName>,
    size: WidgetSize,
    flush: bool,
    action: Option<AnyElement>,
    body: AnyElement,
    footer: Option<AnyElement>,
    selector: Option<SharedString>,
    p: Palette,
}

impl WidgetFrame {
    pub fn new(
        title: impl Into<SharedString>,
        size: WidgetSize,
        body: impl IntoElement,
        p: Palette,
    ) -> Self {
        Self {
            title: title.into(),
            description: None,
            icon: None,
            size,
            flush: false,
            action: None,
            body: body.into_any_element(),
            footer: None,
            selector: None,
            p,
        }
    }

    pub fn description(mut self, text: impl Into<SharedString>) -> Self {
        let s: SharedString = text.into();
        if !s.is_empty() {
            self.description = Some(s);
        }
        self
    }

    pub fn icon(mut self, ico: IconName) -> Self {
        self.icon = Some(ico);
        self
    }

    pub fn flush(mut self, yes: bool) -> Self {
        self.flush = yes;
        self
    }

    pub fn action(mut self, el: Option<AnyElement>) -> Self {
        self.action = el;
        self
    }

    pub fn footer(mut self, el: impl IntoElement) -> Self {
        self.footer = Some(el.into_any_element());
        self
    }

    pub fn selector(mut self, sel: impl Into<SharedString>) -> Self {
        self.selector = Some(sel.into());
        self
    }

    pub fn density(&self) -> Density {
        self.size.density()
    }
}

impl RenderOnce for WidgetFrame {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let p = self.p;
        let hover_border = p.fg.opacity(if p.dark { 0.16 } else { 0.12 });
        let compact = self.size == WidgetSize::Xs;

        let mut title_row = div().flex().items_center().gap_token(Space::S).min_w(px(0.0));
        if let Some(ico) = self.icon {
            title_row = title_row.child(div().flex_none().child(icon(ico, 14.0, p.muted)));
        }
        title_row = title_row.child(
            div()
                .min_w(px(0.0))
                .truncate()
                .text_token(TextStyle::BodyStrong)
                .text_color(p.fg)
                .child(self.title),
        );

        let mut title_col = div()
            .flex_1()
            .min_w(px(0.0))
            .overflow_hidden()
            .flex()
            .flex_col()
            .gap(px(1.0))
            .child(title_row);
        if !compact
            && let Some(desc) = self.description
        {
            title_col = title_col.child(div().truncate().text_token(TextStyle::Caption).text_color(p.muted).child(desc));
        }

        let mut header = div()
            .min_h(px(36.0))
            .px_token(Space::M)
            .pt(px(5.0))
            .pb(px(7.0))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(10.0))
            .child(title_col);
        if let Some(act) = self.action {
            header = header.child(div().flex_none().child(act));
        }

        let mut inner = div()
            .w_full()
            .flex_1()
            .min_h(px(0.0))
            .rounded(px(22.0))
            .bg(p.surface)
            .shadow(p.surface_shadow())
            .flex()
            .flex_col();
        inner = if self.flush {
            inner.overflow_hidden()
        } else {
            inner.p_token(if compact { Space::M } else { Space::L })
        };
        inner = inner.child(div().w_full().flex_1().min_h(px(0.0)).flex().flex_col().child(self.body));
        if let Some(ft) = self.footer {
            inner = inner.child(
                div()
                    .w_full()
                    .flex_none()
                    .pt_token(Space::S)
                    .mt_auto()
                    .border_t_1()
                    .border_color(p.separator.opacity(0.6))
                    .child(ft),
            );
        }

        let mut frame = div()
            .w_full()
            .h_full()
            .flex_1()
            .min_w(px(0.0))
            .rounded(px(28.0))
            .bg(p.surface_secondary)
            .border_1()
            .border_color(p.border)
            .hover(move |s| s.border_color(hover_border))
            .p(px(6.0))
            .flex()
            .flex_col()
            .child(header)
            .child(inner);
        if let Some(sel) = self.selector {
            frame = frame.debug_selector(move || sel.to_string());
        }
        frame
    }
}
