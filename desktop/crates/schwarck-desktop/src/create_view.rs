//! «Crear»: el panel que abre la flecha del botón Crear de la isla.
//!
//! Arriba, el espacio que se está viendo (lo nuevo se guarda en él) y una o dos tarjetas grandes
//! con lo que toca crear aquí y lo que más se crea. Debajo, todo lo demás por zonas, en dos
//! columnas, cada cosa con su icono de color y una línea que dice para qué sirve. Lo que el
//! espacio no permite (facturar en GTC) se ve apagado con el motivo.

use crate::{CREATE_ACTIONS, IslandPopover, ModalKind, SchwarckApp};
use gpui::prelude::FluentBuilder;
use gpui::{AnyElement, Context, ElementId, FontWeight, Hsla, InteractiveElement, IntoElement, MouseButton, ParentElement, SharedString, StatefulInteractiveElement, Styled, div, px};
use schwarck_ui::*;

/// Ancho del panel.
pub const PANEL_W: f32 = 456.0;

/// Las zonas en el orden de la isla, con su tono.
const ZONES: [(&str, Tone); 4] = [("Ventas", Tone::Accent), ("Trabajo", Tone::Success), ("Dinero", Tone::Warning), ("Crecer", Tone::Purple)];

pub fn zone_tone(zone: &str) -> Tone {
    ZONES.iter().find(|(z, _)| *z == zone).map(|(_, t)| *t).unwrap_or(Tone::Default)
}

/// Para qué sirve cada cosa, en pocas palabras.
pub fn create_hint(key: &str) -> &'static str {
    match key {
        "invoice" => "Cobra un trabajo hecho",
        "quote" => "El precio antes de empezar",
        "proposal" => "Alcance, plan y precio",
        "lead" => "Alguien interesado",
        "customer" => "Ficha con sus datos",
        "catalog" => "Lo que vendes, con precio",
        "task" => "Algo por hacer",
        "project" => "Tareas, horas y cobros juntos",
        "hours" => "Tiempo trabajado",
        "page" => "Notas o un documento libre",
        "expense" => "Un pago o una compra",
        "post" => "Para redes o el blog",
        _ => "",
    }
}

/// Icono, tono y línea de ayuda de un formulario de creación, para su cabecera.
pub fn create_meta(kind: ModalKind) -> Option<(IconName, Tone, &'static str)> {
    if let Some(&(key, zone, _, ico, _)) = CREATE_ACTIONS.iter().find(|a| a.4 == kind) {
        return Some((ico, zone_tone(zone), create_hint(key)));
    }
    match kind {
        ModalKind::NewCampaign => Some((IconName::Megaphone, Tone::Purple, "Agrupa publicaciones con un objetivo")),
        ModalKind::NewAd => Some((IconName::Megaphone, Tone::Purple, "De pago: su red, su enlace, lo que cuesta y lo que trae")),
        ModalKind::NewApiKey => Some((IconName::Code, Tone::Accent, "Una por cada app: se revoca una sin tocar las demás")),
        ModalKind::NewSpace => Some((IconName::Folder, Tone::Default, "Un frente de trabajo: una empresa o un cliente")),
        _ => None,
    }
}

/// Las acciones que generan facturas, cotizaciones o propuestas.
fn bills(key: &str) -> bool {
    matches!(key, "invoice" | "quote" | "proposal")
}

impl SchwarckApp {
    /// La clave de `CREATE_ACTIONS` del botón principal (lo de la sección abierta).
    fn primary_create_key(&self) -> Option<&'static str> {
        let (_, kind) = self.resolve_primary_create();
        CREATE_ACTIONS.iter().find(|a| a.4 == kind).map(|a| a.0)
    }

    /// El espacio a la vista no factura desde la app.
    fn create_blocked(&self, key: &str) -> Option<String> {
        let sp = self.current_space()?;
        (bills(key) && !sp.invoicing).then(|| format!("{} no factura desde la app", if sp.key.is_empty() { &sp.name } else { &sp.key }))
    }

    pub(crate) fn render_create_panel(&self, anim_id: ElementId, p: Palette, cx: &mut Context<Self>) -> AnyElement {
        let primary = self.primary_create_key();
        let frequent = self.most_used_create_key().and_then(|k| CREATE_ACTIONS.iter().find(|a| a.0 == k).map(|a| a.0)).filter(|k| Some(*k) != primary);

        // Cabecera: «Crear» y el espacio a la vista (tocarlo abre el selector de espacios).
        let (dot, place): (Hsla, SharedString) = match self.current_space() {
            Some(sp) => (crate::marketing_view::hexc(schwarck_core::spaces::color_hex(&sp.color)), format!("En {}", sp.name).into()),
            None => (p.muted, "Todos los espacios".into()),
        };
        let space_chip = div()
            .id("cr-space")
            .relative()
            .overflow_hidden()
            .flex()
            .items_center()
            .gap(px(6.0))
            .max_w(px(220.0))
            .h(px(26.0))
            .px(px(10.0))
            .rounded_full()
            .bg(p.surface_secondary)
            .text_xs()
            .text_color(p.fg)
            .child(div().size(px(8.0)).flex_none().rounded_full().bg(dot))
            .child(div().min_w(px(0.0)).truncate().child(place))
            .child(icon(IconName::ChevronDown, 11.0, p.muted))
            .tip("Lo nuevo se guarda en el espacio que estás viendo", p)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(|this, _ev, _w, cx| this.toggle_popover(IslandPopover::Spaces, cx)))
            .pressable(Some(p.surface_tertiary), 999.0, p);
        let header = div()
            .flex()
            .items_center()
            .justify_between()
            .gap_token(Space::S)
            .px_token(Space::S)
            .pt(px(6.0))
            .pb_token(Space::Xs)
            .child(div().text_base().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child("Crear"))
            .child(space_chip);

        // Las tarjetas grandes: lo de esta pantalla y lo más creado.
        let mut featured: Vec<(&'static str, &'static str)> = Vec::new();
        if let Some(k) = primary {
            featured.push((k, "Para esta pantalla"));
        }
        if let Some(k) = frequent {
            featured.push((k, "Lo que más creas"));
        }
        let mut idx = 0usize;
        let mut hero_row = div().flex().gap_token(Space::S).px(px(2.0));
        for (key, caption) in &featured {
            hero_row = hero_row.child(self.create_hero_tile(key, caption, idx, featured.len() == 1, p, cx));
            idx += 1;
        }

        // Todo lo demás, por zonas.
        let mut zones = div().flex().flex_col().gap(px(10.0)).px(px(2.0));
        for (zone, tone) in ZONES {
            let items: Vec<AnyElement> = CREATE_ACTIONS
                .iter()
                .filter(|a| a.1 == zone)
                .map(|a| {
                    let el = self.create_tile(a.0, idx, p, cx);
                    idx += 1;
                    el
                })
                .collect();
            if items.is_empty() {
                continue;
            }
            zones = zones.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_token(Space::Xs)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .px(px(6.0))
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(p.muted)
                            .child(div().size(px(6.0)).rounded_full().bg(p.tone_solid(tone)))
                            .child(zone),
                    )
                    .child(div().grid().grid_cols(2).gap_token(Space::Xs).children(items)),
            );
        }

        let body = div()
            .w(px(PANEL_W - 12.0))
            .flex()
            .flex_col()
            .gap(px(10.0))
            .pb_token(Space::Xs)
            .child(header)
            .when(!featured.is_empty(), |d| d.child(hero_row))
            .child(separator_h(p))
            .child(zones);
        popover_surface(anim_id, PANEL_W, body.into_any_element(), p).into_any_element()
    }

    /// Tarjeta grande: el icono en un círculo de color, la etiqueta y para qué sirve.
    fn create_hero_tile(&self, key: &'static str, caption: &'static str, idx: usize, alone: bool, p: Palette, cx: &mut Context<Self>) -> AnyElement {
        let Some(&(_, zone, lbl, ico, kind)) = CREATE_ACTIONS.iter().find(|a| a.0 == key) else { return div().into_any_element() };
        let tone = zone_tone(zone);
        let blocked = self.create_blocked(key);
        let sub: SharedString = blocked.clone().unwrap_or_else(|| create_hint(key).to_string()).into();
        let tile = div()
            .id(ElementId::Name(format!("cr-hero-{key}").into()))
            .relative()
            .overflow_hidden()
            .flex_1()
            .min_w(px(0.0))
            .flex()
            .items_center()
            .gap_token(Space::M)
            .p_token(Space::M)
            .rounded_token(Radius::Card)
            .bg(p.tone_soft_bg(tone))
            .border_1()
            .border_color(p.tone_solid(tone).opacity(0.18))
            .child(
                div()
                    .size(px(38.0))
                    .flex_none()
                    .rounded_full()
                    .bg(p.tone_solid(tone))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icon(ico, 18.0, gpui::white())),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .flex()
                    .flex_col()
                    .gap(px(1.0))
                    .child(div().text_token(TextStyle::Micro).font_weight(FontWeight::MEDIUM).text_color(p.tone_fg(tone)).child(caption))
                    .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).truncate().child(lbl))
                    .child(div().text_xs().text_color(p.muted).truncate().child(sub)),
            )
            .when(alone, |d| d.child(icon(IconName::ArrowRight, 14.0, p.tone_fg(tone))));
        let tile = if blocked.is_some() {
            tile.opacity(0.5)
        } else {
            tile.hover(move |s| s.border_color(p.tone_solid(tone).opacity(0.45)))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(move |this, _ev, w, cx| this.trigger_create_action(key, kind, w, cx)))
                .pressable(None, 18.0, p)
        };
        animate_row_enter(ElementId::Name(format!("cr-hero-in-{key}").into()), idx, tile).into_any_element()
    }

    /// Una casilla de la rejilla: icono en un cuadrado de color suave, etiqueta y su ayuda.
    fn create_tile(&self, key: &'static str, idx: usize, p: Palette, cx: &mut Context<Self>) -> AnyElement {
        let Some(&(_, zone, lbl, ico, kind)) = CREATE_ACTIONS.iter().find(|a| a.0 == key) else { return div().into_any_element() };
        let tone = zone_tone(zone);
        let blocked = self.create_blocked(key);
        let sub: SharedString = blocked.clone().unwrap_or_else(|| create_hint(key).to_string()).into();
        let tile = div()
            .id(ElementId::Name(format!("cr-tile-{key}").into()))
            .relative()
            .overflow_hidden()
            .min_w(px(0.0))
            .flex()
            .items_center()
            .gap(px(10.0))
            .px_token(Space::S)
            .py(px(7.0))
            .rounded_token(Radius::Control)
            .child(
                div()
                    .size(px(32.0))
                    .flex_none()
                    .rounded_token(Radius::Sm)
                    .bg(p.tone_soft_bg(tone))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icon(ico, 15.0, p.tone_fg(tone))),
            )
            .child(
                row_text(lbl, sub, p),
            );
        let tile = if blocked.is_some() {
            tile.opacity(0.45)
        } else {
            tile.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(move |this, _ev, w, cx| this.trigger_create_action(key, kind, w, cx)))
                .pressable(Some(p.surface_secondary), 14.0, p)
        };
        animate_row_enter(ElementId::Name(format!("cr-tile-in-{key}").into()), idx, tile).into_any_element()
    }
}

impl SchwarckApp {
    /// Lo nuevo creado con un espacio a la vista se queda en ese espacio (si no tiene otro por su
    /// proyecto o su marca), para que no desaparezca de la vista al guardarse.
    pub(crate) fn stamp_space<T: schwarck_core::spaces::Spaced>(&self, item: &mut T) {
        let sid = self.space_filter.new_space();
        if !sid.is_empty() && item.space_id().is_empty() {
            item.set_space_id(&sid);
        }
    }

    /// Lo mismo para un documento nuevo, que aún es JSON.
    pub(crate) fn stamp_space_json(&self, doc: &mut serde_json::Value) {
        let sid = self.space_filter.new_space();
        if sid.is_empty() {
            return;
        }
        if let Some(obj) = doc.as_object_mut() {
            let has = obj.get(schwarck_core::spaces::SPACE_FIELD).and_then(|v| v.as_str()).is_some_and(|s| !s.is_empty());
            if !has {
                obj.insert(schwarck_core::spaces::SPACE_FIELD.into(), serde_json::Value::String(sid));
            }
        }
    }

    /// El espacio que ya trae una marca (una publicación o un lead de esa marca va con ella).
    pub(crate) fn brand_has_space(&self, brand_id: &str) -> bool {
        use schwarck_core::spaces::Spaced;
        !brand_id.is_empty() && self.snapshot_all.brands.iter().any(|b| b.id == brand_id && !b.space_id().is_empty())
    }
}
