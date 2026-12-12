//! Los paneles del editor (`src/ui/negocio/editor/Paneles.jsx`): Personalizar (`Diseno`),
//! Compartir (`Compartir`, con `PortalPublish`) y Pagos (`Pagos`).

use crate::doc_editor::{EdAsk, EdPanel, EdPortal, btn_fg, set_path, sm_btn, title_of};
use crate::doc_sheet::stamp_text;
use crate::{SchwarckApp, Section};
use crate::customers::{eyebrow, hover_underline};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, BoxShadow, ClipboardItem, Context, Div, ElementId, FontWeight, HighlightStyle, InteractiveElement, InteractiveText, IntoElement,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement, StatefulInteractiveElement, StyledText, Styled, UnderlineStyle, Window,
    canvas, div, point, px,
};
use gpui_component::input::Input;
use schwarck_core::editor as ed;
use schwarck_core::models::{date_text_es, money};
use schwarck_core::share::{SHARE_DAYS, share_panel_url, share_url};
use schwarck_ui::*;
use serde_json::{Value, json};

/// `FONTS` y las opciones de `Diseno`.
const LAYOUTS: &[(&str, &str)] = &[("bold", "Titular grande"), ("classic", "Clásico")];
const FONTS: &[(&str, &str)] = &[("inter", "Inter"), ("dm", "DM Sans"), ("mono", "Mono")];
const COVERS: &[(&str, &str)] = &[("none", "Sin portada"), ("sky", "Cielo"), ("deep", "Oscura")];
/// `SHARE_DAYS` con sus nombres.
const DAYS: &[(&str, &str)] = &[("0", "No caduca"), ("7", "7 días"), ("30", "30 días"), ("90", "90 días")];

/// La fecha local (`AAAA-MM-DD`) de un instante en milisegundos.
fn local_day_of_ms(ms: i64) -> Option<String> {
    let dt = chrono::DateTime::from_timestamp_millis(ms)?;
    Some(dt.with_timezone(&chrono::Local).format("%Y-%m-%d").to_string())
}

/// `stampText(new Date(x).toISOString())` de un instante guardado como texto ISO o en milisegundos.
fn stamp_of(v: Option<&Value>) -> String {
    match v {
        Some(Value::Number(n)) => n
            .as_i64()
            .or_else(|| n.as_f64().map(|f| f as i64))
            .and_then(chrono::DateTime::from_timestamp_millis)
            .map(|d| stamp_text(&d.to_rfc3339()))
            .unwrap_or_default(),
        Some(v) => stamp_text(&ed::text_of(Some(v))),
        None => String::new(),
    }
}

impl SchwarckApp {
    /// El cuerpo del panel abierto (al lado de la hoja o en la hoja desde abajo).
    pub(crate) fn render_panel_body(&mut self, panel: EdPanel, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        match panel {
            EdPanel::Style => self.panel_style(cx),
            EdPanel::Share => self.panel_share(window, cx),
            EdPanel::Pay => self.panel_pay(window, cx),
        }
    }

    /// Un párrafo con un `Link` de HeroUI dentro (`link.css`: `font-medium text-link`, que es el
    /// color del texto, y al pasar `underline decoration-muted/50` de 1,5 px). Lleva a `target`.
    fn ed_inline_link(&self, id: &'static str, before: &str, link: &str, after: &str, target: Section, cx: &mut Context<Self>) -> InteractiveText {
        let p = self.theme.palette();
        let range = before.len()..before.len() + link.len();
        let hovered = self.doc_edit.link_hover == Some(id);
        let style = HighlightStyle {
            color: Some(p.fg),
            font_weight: Some(FontWeight::MEDIUM),
            underline: hovered.then_some(UnderlineStyle { thickness: px(1.5), color: Some(p.muted.opacity(0.5)), wavy: false }),
            ..Default::default()
        };
        let text = StyledText::new(format!("{before}{link}{after}")).with_highlights([(range.clone(), style)]);
        let view = cx.entity().downgrade();
        let hover_view = view.clone();
        let hover_range = range.clone();
        InteractiveText::new(id, text)
            .on_click(vec![range], move |_, _w, cx| {
                let _ = view.update(cx, |this, cx| {
                    this.doc_edit.link_hover = None;
                    this.go_section(target, cx);
                });
            })
            .on_hover(move |at, _ev, _w, cx| {
                let inside = at.is_some_and(|i| hover_range.contains(&i));
                let _ = hover_view.update(cx, |this, cx| {
                    let next = inside.then_some(id);
                    if this.doc_edit.link_hover != next {
                        this.doc_edit.link_hover = next;
                        cx.notify();
                    }
                });
            })
    }

    /// `Choice`: la etiqueta y unas `Tabs` con las opciones.
    fn ed_choice(
        &self,
        key: &'static str,
        label: &str,
        value: &str,
        options: &'static [(&'static str, &'static str)],
        on: fn(&mut SchwarckApp, &'static str, &mut Context<SchwarckApp>),
        cx: &mut Context<Self>,
    ) -> Div {
        let p = self.theme.palette();
        let idx = options.iter().position(|o| o.0 == value).unwrap_or(0);
        let items: Vec<AnyElement> = options
            .iter()
            .enumerate()
            .map(|(i, (k, t))| {
                let k: &'static str = k;
                tab_item(ElementId::Name(format!("{key}-{k}").into()), None, *t, i == idx, TabsVariant::Track, p)
                    .on_click(cx.listener(move |this, _ev, _w, cx| on(this, k, cx)))
                    .into_any_element()
            })
            .collect();
        div()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .child(div().text_sm().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(label.to_string()))
            .child(sliding_tabs(&self.tabs_reg, key, idx, TabsVariant::Track, items, p))
    }

    /// `restyle(key)(v)`: cambia el estilo de esta hoja.
    fn ed_restyle(&mut self, key: &'static str, v: Value, cx: &mut Context<Self>) {
        self.ed_change(cx, move |d, _| {
            if !d.get("style").is_some_and(Value::is_object) {
                d["style"] = Value::Object(ed::default_style());
            }
            set_path(d, &format!("/style/{key}"), v);
        });
    }

    /* ── Diseño ── */

    fn panel_style(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let p = self.theme.palette();
        let st = self.doc_edit.doc.get("style").cloned().unwrap_or(Value::Null);
        let layout = ed::text_of(st.get("layout"));
        let font = ed::text_of(st.get("font"));
        let cover = ed::text_of(st.get("cover"));
        let accent = ed::text_of(st.get("accent"));
        let mut col = div().flex().flex_col().gap(px(24.0));
        col = col.child(self.ed_choice("ed-st-layout", "Diseño", &layout, LAYOUTS, |this, k, cx| this.ed_restyle("layout", json!(k), cx), cx));
        col = col.child(self.ed_choice("ed-st-font", "Letra", &font, FONTS, |this, k, cx| this.ed_restyle("font", json!(k), cx), cx));

        // Color: los de siempre y los de la marca (Mi negocio › Identidad de marca).
        let mut swatches: Vec<(String, u32, bool)> = ed::ACCENTS.iter().map(|(k, _, c)| (k.to_string(), *c, false)).collect();
        for c in self.doc_edit.settings.get("brand").and_then(|b| b.get("colors")).and_then(Value::as_array).into_iter().flatten() {
            let hex = ed::text_of(c.get("hex"));
            if let Some(v) = ed::parse_hex(&hex) {
                swatches.push((hex, v, true));
            }
        }
        let ring = vec![
            BoxShadow { color: p.fg, offset: point(px(0.0), px(0.0)), blur_radius: px(0.0), spread_radius: px(4.0), inset: false },
            BoxShadow { color: p.surface, offset: point(px(0.0), px(0.0)), blur_radius: px(0.0), spread_radius: px(2.0), inset: false },
        ];
        let dots: Vec<AnyElement> = swatches
            .into_iter()
            .enumerate()
            .map(|(i, (key, color, brand))| {
                let on = accent == key;
                div()
                    .id(ElementId::Name(format!("ed-accent-{i}").into()))
                    .size(px(36.0))
                    .flex_none()
                    .map(|d| if brand { d.rounded(px(12.0)) } else { d.rounded_full() })
                    .border_1()
                    .border_color(p.border)
                    .bg(color_from_hex(color))
                    .cursor_pointer()
                    .when(on, |d| d.shadow(ring.clone()))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(move |this, _ev, _w, cx| this.ed_restyle("accent", json!(key.clone()), cx))).pressable(None, 12.0, p)
                    .into_any_element()
            })
            .collect();
        col = col.child(
            div()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(div().text_sm().font_weight(FontWeight::MEDIUM).text_color(p.fg).child("Color"))
                .child(div().flex().flex_wrap().gap(px(8.0)).children(dots)),
        );
        col = col.child(self.ed_choice("ed-st-cover", "Portada", if cover.is_empty() { "none" } else { &cover }, COVERS, |this, k, cx| this.ed_restyle("cover", json!(k), cx), cx));

        // `Slider` del logo (24–96 px, de 2 en 2): riel `h-5` con bordes de 12 px y perilla 28×20.
        let v = ed::number_of(st.get("logoSize")).filter(|v| *v > 0.0).unwrap_or(44.0).clamp(24.0, 96.0) as f32;
        let ratio = (v - 24.0) / 72.0;
        let lb = self.doc_edit.logo_bounds.clone();
        let track_w = lb.get().map(|b| f32::from(b.size.width)).unwrap_or(348.0);
        let at = 12.0 + ratio * (track_w - 24.0).max(0.0);
        let slider = div()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(p.fg)
                    .child("Tamaño del logo")
                    .child(format!("{} px", v.round() as i64)),
            )
            .child(
                div()
                    .id("ed-logo-track")
                    .relative()
                    .w_full()
                    .h(px(20.0))
                    .rounded(px(12.0))
                    .bg(p.default_soft)
                    .cursor_pointer()
                    .child(canvas(move |b, _w, _cx| lb.set(Some(b)), |_, _, _, _| {}).absolute().size_full())
                    .child(div().absolute().left_0().top_0().h_full().w(px(at)).rounded_l(px(12.0)).bg(p.accent))
                    .child(
                        div()
                            .absolute()
                            .top_0()
                            .left(px(at - 14.0))
                            .w(px(28.0))
                            .h_full()
                            .rounded(px(12.0))
                            .bg(p.accent)
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(div().w(px(24.0)).h(px(16.0)).rounded(px(8.0)).bg(p.accent_fg).shadow(p.switch_thumb_shadow())),
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, ev: &MouseDownEvent, _w, cx| {
                            cx.stop_propagation();
                            this.doc_edit.logo_drag = true;
                            this.ed_logo_at(f32::from(ev.position.x), cx);
                        }),
                    )
                    .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, _w, cx| {
                        if this.doc_edit.logo_drag && ev.pressed_button == Some(MouseButton::Left) {
                            this.ed_logo_at(f32::from(ev.position.x), cx);
                        }
                    }))
                    .on_mouse_up(MouseButton::Left, cx.listener(|this, _ev: &MouseUpEvent, _w, _cx| this.doc_edit.logo_drag = false))
                    .on_mouse_up_out(MouseButton::Left, cx.listener(|this, _ev: &MouseUpEvent, _w, _cx| this.doc_edit.logo_drag = false)),
            );
        col = col.child(slider);
        if ed::text_of(self.doc_edit.settings.get("logo")).is_empty() {
            col = col.child(div().mt(px(-12.0)).text_xs().text_color(p.muted).child(self.ed_inline_link(
                "ed-link-business",
                "Todavía no tienes logo: súbelo en ",
                "Mi negocio",
                ".",
                Section::MiNegocio,
                cx,
            )));
        }

        let signature_on = self.doc_edit.doc.get("signature") != Some(&Value::Bool(false));
        col = col.child(
            switch_field(
                "ed-signature",
                "Firma al pie",
                None,
                signature_on,
                SwitchSize::Md,
                SwitchIcons::default(),
                if self.last_toggled_switch == Some("ed-signature") { self.switch_seq } else { 0 },
                p,
            )
            .on_click(cx.listener(move |this, _ev, _w, cx| {
                this.last_toggled_switch = Some("ed-signature");
                this.switch_seq += 1;
                this.ed_change(cx, move |d, _| d["signature"] = json!(!signature_on));
            })),
        );
        col = col.child(
            div().flex().child(
                hero_button_md("ed-style-default", Some(IconName::CircleCheck), "Usar en los documentos nuevos", BtnVariant::Secondary, p).on_click(cx.listener(
                    |this, _ev, _w, cx| {
                        let style = this.doc_edit.doc.get("style").cloned().unwrap_or_else(|| Value::Object(ed::default_style()));
                        let mut next = this.doc_edit.settings.clone();
                        next.insert("style".into(), style);
                        if this.ed_save_settings(next, cx) {
                            this.push_toast("Los documentos nuevos saldrán con este estilo", Tone::Success, cx);
                        }
                    },
                )),
            ),
        );
        col.into_any_element()
    }

    /// Mueve el control del logo a la posición `x` (de 2 en 2 px, entre 24 y 96).
    fn ed_logo_at(&mut self, x: f32, cx: &mut Context<Self>) {
        let Some(b) = self.doc_edit.logo_bounds.get() else { return };
        let usable = (f32::from(b.size.width) - 24.0).max(1.0);
        let ratio = f64::from(((x - f32::from(b.origin.x) - 12.0) / usable).clamp(0.0, 1.0));
        let v = (24.0 + (ratio * 72.0 / 2.0).round() * 2.0).clamp(24.0, 96.0);
        let now = ed::number_of(self.doc_edit.doc.pointer("/style/logoSize")).unwrap_or(44.0);
        if (now - v).abs() < 0.5 {
            return;
        }
        if !self.doc_edit.doc.get("style").is_some_and(Value::is_object) {
            self.doc_edit.doc["style"] = Value::Object(ed::default_style());
        }
        set_path(&mut self.doc_edit.doc, "/style/logoSize", json!(v as i64));
        self.ed_touch(cx);
    }

    /* ── Compartir ── */

    fn panel_share(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let p = self.theme.palette();
        let doc = self.doc_edit.doc.clone();
        let kind = ed::text_of(doc.get("type"));
        let word = title_of(&kind).to_lowercase();
        let signable = ed::is_signable(&doc);
        let muted = |t: String| div().text_sm().text_color(p.muted).child(t);
        if ed::text_of(doc.get("number")).is_empty() {
            return muted("Se puede compartir en cuanto se guarde y tenga número (en unos segundos).".into()).into_any_element();
        }
        let share = doc.get("share").filter(|s| s.is_object()).cloned();
        let token = share.as_ref().map(|s| ed::text_of(s.get("token"))).unwrap_or_default();
        let publ = doc.get("pub").cloned().unwrap_or(Value::Null);

        if !token.is_empty() {
            let s = share.unwrap_or(Value::Null);
            let url = share_url(&token);
            let mut col = div().flex().flex_col().gap(px(16.0));
            col = col.child(muted(format!("Quien tenga este enlace puede ver la {word}{}. No ve nada más de tu panel.", if signable { ", aceptarla y firmarla" } else { "" })));
            col = col.child(hero_field_group(div().px(px(12.0)).w_full().truncate().child(url.clone()).into_any_element(), false, false, p));
            let copy_url = url.clone();
            let panel_url = share_panel_url(&token);
            col = col.child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(8.0))
                    .child(hero_button_md("ed-share-copy", Some(IconName::Copy), "Copiar enlace", BtnVariant::Primary, p).on_click(cx.listener(move |this, _ev, _w, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(copy_url.clone()));
                        this.push_toast("Enlace copiado", Tone::Success, cx);
                    })))
                    .child(
                        hero_button_md("ed-share-open", Some(IconName::ArrowUpRightFromSquare), "Abrir", BtnVariant::Secondary, p)
                            .on_click(cx.listener(move |_this, _ev, _w, cx| cx.open_url(&panel_url))),
                    ),
            );
            let line = |ico: IconName, text: String| div().flex().items_center().gap(px(8.0)).child(icon(ico, 16.0, p.muted)).child(text);
            let has_password = s.get("hasPassword").and_then(Value::as_bool).unwrap_or(false);
            let expires = match s.get("expiresAt") {
                Some(Value::Number(n)) if n.as_f64().unwrap_or(0.0) > 0.0 => local_day_of_ms(n.as_f64().unwrap_or(0.0) as i64).map(|d| format!("Caduca el {}", date_text_es(&d))),
                Some(Value::String(x)) if !x.is_empty() => Some(format!("Caduca el {}", date_text_es(x))),
                _ => None,
            }
            .unwrap_or_else(|| "No caduca".into());
            let views = ed::number_of(publ.get("views")).unwrap_or(0.0) as i64;
            let seen = if views > 0 {
                let last = publ.get("lastViewAt").filter(|v| !v.is_null() && !ed::text_of(Some(v)).is_empty()).or_else(|| publ.get("viewedAt"));
                format!("Abierto {views} {}; la última, el {}", if views == 1 { "vez" } else { "veces" }, stamp_of(last))
            } else {
                "Todavía no lo ha abierto nadie".into()
            };
            col = col.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .text_sm()
                    .text_color(p.fg)
                    .child(line(IconName::Lock, if has_password { "Con contraseña".into() } else { "Sin contraseña".into() }))
                    .child(line(IconName::Clock, expires))
                    .child(line(IconName::Eye, seen)),
            );
            if signable {
                let name = ed::text_of(publ.get("name"));
                let accepted = ed::text_of(publ.get("acceptedAt"));
                let declined = ed::text_of(publ.get("declinedAt"));
                if !accepted.is_empty() {
                    col = col.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(8.0))
                            .rounded(px(16.0))
                            .bg(p.success.opacity(0.1))
                            .p(px(12.0))
                            .child(div().flex().child(hero_chip_sized("Aceptada y firmada", Tone::Success, ChipVariant::Soft, ChipSize::Sm, Some(IconName::CircleCheck), false, p)))
                            .child(div().font_family("Segoe Script").text_size(px(30.0)).text_color(p.fg).child(name.clone()))
                            .child(div().text_xs().text_color(p.muted).child(format!("{name} · {}", stamp_text(&accepted)))),
                    );
                } else if !declined.is_empty() {
                    let reason = ed::text_of(publ.get("reason"));
                    col = col.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.0))
                            .rounded(px(16.0))
                            .bg(p.danger.opacity(0.1))
                            .p(px(12.0))
                            .text_sm()
                            .text_color(p.fg)
                            .child(div().font_weight(FontWeight::BOLD).child("Rechazada"))
                            .child(div().text_xs().text_color(p.muted).child(format!("El {}", stamp_text(&declined))))
                            .when(!reason.is_empty(), |d| d.child(format!("Motivo: {reason}"))),
                    );
                } else {
                    col = col.child(muted("Esperando respuesta del cliente.".into()));
                }
            }
            col = col.child(self.ed_portal_block(signable, true, cx));
            col = col.child(
                div().flex().child(hero_button_md("ed-unshare", Some(IconName::Ban), "Desactivar enlace", BtnVariant::DangerSoft, p).on_click(cx.listener(|this, _ev, _w, cx| {
                    this.alert_seq += 1;
                    this.doc_edit.ask = Some(EdAsk::Unshare);
                    cx.notify();
                }))),
            );
            return col.into_any_element();
        }

        // El formulario para crear el enlace.
        let focused = self.focused_input == Some(self.doc_edit.share_pass.entity_id());
        let control = hero_field_group(Input::new(&self.doc_edit.share_pass).appearance(false).px(px(12.0)).py(px(8.0)).size_full().into_any_element(), focused, false, p);
        let days = self.doc_edit.share_days.to_string();
        let _ = window;
        let portal = self.ed_portal_block(signable, false, cx);
        div()
            .flex()
            .flex_col()
            .gap(px(16.0))
            .child(muted(format!(
                "Crea un enlace para que el cliente vea la {word}{} desde su teléfono. Sabrás cuándo la abre.",
                if signable { ", la acepte y la firme" } else { " y la pague" }
            )))
            .child(hero_text_field(Some("Contraseña".into()), false, Some("Si la pones, envíala aparte. Mínimo 4 caracteres.".into()), None, control, p))
            .child(self.ed_choice(
                "ed-share-days",
                "Caducidad",
                &days,
                DAYS,
                |this, k, cx| {
                    this.doc_edit.share_days = k.parse().unwrap_or(0);
                    cx.notify();
                },
                cx,
            ))
            .child(div().flex().child(hero_button_md("ed-share-create", Some(IconName::Link), "Crear enlace", BtnVariant::Primary, p).on_click(cx.listener(|this, _ev, _w, cx| this.ed_create_share(cx)))))
            .child(portal)
            .into_any_element()
    }

    /// `PortalPublish`: la hoja en la app de su cliente. Se mira al abrir Compartir (con la cuenta
    /// del estudio y Supabase, sin la web); se publica con aviso o se quita. `linked`: si la hoja ya
    /// tiene enlace público (si no, publicarla lo crea).
    fn ed_portal_block(&mut self, signable: bool, linked: bool, cx: &mut Context<Self>) -> Div {
        let p = self.theme.palette();
        let doc_id = self.doc_edit.id.clone().unwrap_or_default();
        let customer = ed::text_of(self.doc_edit.doc.get("customerId"));
        let key = format!("{doc_id}|{customer}");
        if !doc_id.is_empty() && self.doc_edit.portal.as_ref().map(|(k, _)| k.as_str()) != Some(key.as_str()) {
            self.ed_portal_load(key, customer.clone(), doc_id, cx);
        }
        let state = self.doc_edit.portal.as_ref().map_or(EdPortal::Loading, |(_, s)| s.clone());
        let busy = self.doc_edit.portal_busy;
        let word = if signable { "firma" } else { "paga" };
        let note = |t: String| div().text_xs().text_color(p.muted).child(t);
        let again = |cx: &mut Context<Self>| {
            hero_button("ed-portal-again", "Volver a mirar", BtnVariant::Tertiary, p).on_click(cx.listener(|this, _ev, _w, cx| {
                this.doc_edit.portal = None;
                cx.notify();
            }))
        };
        let mut body = div().flex().flex_col().gap(px(8.0));
        body = match state {
            EdPortal::Loading => body.child(note("Mirando su portal…".into())),
            EdPortal::Error(e) => body.child(div().text_xs().text_color(p.danger).child(e)).child(div().flex().child(again(cx))),
            EdPortal::Ready(schwarck_core::portal_io::DocPortal::NoStudio) => body
                .child(div().text_xs().text_color(p.muted).child(self.ed_inline_link(
                    "ed-link-portal",
                    "Para publicarla en la app del cliente, entra con la cuenta del estudio en ",
                    "Portal de clientes",
                    ".",
                    Section::Portal,
                    cx,
                )))
                .child(div().flex().child(again(cx))),
            EdPortal::Ready(schwarck_core::portal_io::DocPortal::NoPortal) if customer.is_empty() => body.child(note("Elige su cliente en la hoja para poder publicarla en su app.".into())),
            EdPortal::Ready(schwarck_core::portal_io::DocPortal::NoPortal) => body
                .child(div().text_xs().text_color(p.muted).child(self.ed_inline_link(
                    "ed-link-portal-new",
                    "Este cliente no tiene portal. Créalo en ",
                    "Portal de clientes",
                    " y podrás publicarla en su app.",
                    Section::Portal,
                    cx,
                )))
                .child(div().flex().child(again(cx))),
            EdPortal::Ready(schwarck_core::portal_io::DocPortal::Ready { portal_name, published: true, .. }) => body
                .child(note(format!("En el portal de {portal_name}: la ve en su app, con su estado al día (pagos, aperturas y firmas).")))
                .child(
                    div().flex().child(
                        hero_button_icon("ed-portal-off", IconName::Ban, if busy { "Quitando…" } else { "Quitar de su portal" }, BtnVariant::Tertiary, p)
                            .when(!busy, |b| b.on_click(cx.listener(|this, _ev, _w, cx| this.ed_portal_unpublish(cx))))
                            .when(busy, |b| b.opacity(0.6)),
                    ),
                ),
            EdPortal::Ready(schwarck_core::portal_io::DocPortal::Ready { portal_name, published: false, .. }) => body
                .child(note(if linked {
                    format!("Publícala en la app de {portal_name}: le llega el aviso y la {word} desde ahí.")
                } else {
                    format!("Publícala en la app de {portal_name}: se crea su enlace, le llega el aviso y la {word} desde ahí.")
                }))
                .child(
                    div().flex().child(
                        hero_button_icon("ed-portal-on", IconName::Smartphone, if busy { "Publicando…" } else { "Publicar en su portal" }, BtnVariant::Primary, p)
                            .when(!busy, |b| b.on_click(cx.listener(|this, _ev, _w, cx| this.ed_portal_publish(cx))))
                            .when(busy, |b| b.opacity(0.6)),
                    ),
                ),
        };
        div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .rounded(px(16.0))
            .bg(p.surface_secondary)
            .p(px(12.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(p.fg)
                    .child(icon(IconName::Smartphone, 16.0, p.fg))
                    .child("App del cliente"),
            )
            .child(body)
    }

    /// `onSubmit` de Compartir: crea el enlace, deja la hoja «Enviada» y lo copia.
    fn ed_create_share(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.doc_edit.id.clone() else { return };
        let pass = self.doc_edit.share_pass.read(cx).value().trim().to_string();
        if !pass.is_empty() && pass.chars().count() < 4 {
            self.push_toast("La contraseña necesita al menos 4 caracteres.", Tone::Danger, cx);
            return;
        }
        let days = if SHARE_DAYS.contains(&self.doc_edit.share_days) { self.doc_edit.share_days } else { 0 };
        if self.doc_edit.dirty {
            self.ed_save_now(cx);
        }
        match self.db.create_doc_share(&id, &pass, days) {
            Ok(Ok(share)) => {
                let token = ed::text_of(share.get("token"));
                self.ed_change(cx, move |d, _| {
                    d["share"] = share;
                    if ed::text_of(d.get("status")) == "draft" {
                        d["status"] = json!("sent");
                    }
                });
                cx.write_to_clipboard(ClipboardItem::new_string(share_url(&token)));
                self.push_toast("Enlace creado y copiado", Tone::Success, cx);
            }
            Ok(Err(msg)) => self.push_toast(msg, Tone::Danger, cx),
            Err(e) => self.push_toast(format!("No se pudo crear el enlace: {e}"), Tone::Danger, cx),
        }
    }

    /// «Desactivar enlace» confirmado.
    pub(crate) fn ed_unshare(&mut self, cx: &mut Context<Self>) {
        let token = self.doc_edit.text("/share/token");
        if token.is_empty() {
            return;
        }
        match self.db.revoke_doc_share(&token) {
            Ok(()) => {
                self.ed_change(cx, |d, _| d["share"] = Value::Null);
                self.push_toast("Enlace desactivado", Tone::Default, cx);
            }
            Err(e) => self.push_toast(format!("No se pudo desactivar: {e}"), Tone::Danger, cx),
        }
    }

    /* ── Pagos ── */

    fn panel_pay(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let p = self.theme.palette();
        let rec = self.doc_edit.record();
        let t = rec.totals();
        let cur = rec.currency.clone();
        let paid_all = t.due <= 0.004;
        let ratio = if t.total > 0.0 { (t.paid / t.total).clamp(0.0, 1.0) } else { 0.0 };

        let summary = div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(
                div()
                    .flex()
                    .gap(px(12.0))
                    .child(div().flex_1().flex().flex_col().child(div().text_xs().text_color(p.muted).child("Total")).child(sw_figure(money(t.total, &cur), 24.0, p.fg)))
                    .child(
                        div()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .items_end()
                            .child(div().text_xs().text_color(p.muted).child("Cobrado"))
                            .child(sw_figure(money(t.paid, &cur), 24.0, p.fg)),
                    ),
            )
            .child(
                // `ProgressBar size="sm"`: riel `h-1` de `bg-default`, relleno del acento (o verde si está pagada).
                div()
                    .relative()
                    .w_full()
                    .h(px(4.0))
                    .rounded(px(2.0))
                    .overflow_hidden()
                    .bg(p.surface_tertiary)
                    .child(schwarck_ui::animate_fill("doc-paid-bar", ratio as f32, div().absolute().left_0().top_0().h_full().rounded(px(2.0)).bg(if paid_all { p.success } else { p.accent }))),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .text_sm()
                    .child(div().text_color(p.muted).child("Pendiente"))
                    .child(div().font_weight(FontWeight::BOLD).text_color(if paid_all { p.success } else { p.fg }).child(money(t.due, &cur))),
            );

        let mut col = div().flex().flex_col().gap(px(20.0)).child(summary);
        if !paid_all {
            col = col.child(div().flex().child(hero_button_md("ed-pay-record", Some(IconName::CircleDollar), "Registrar pago", BtnVariant::Primary, p).on_click(cx.listener(
                |this, _ev, w, cx| {
                    if this.doc_edit.dirty {
                        this.ed_save_now(cx);
                    }
                    if let Some(id) = this.doc_edit.id.clone() {
                        this.open_payment(&id, w, cx);
                    }
                },
            ))));
        } else if t.total > 0.0 {
            col = col.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .text_sm()
                    .text_color(p.success)
                    .child(icon(IconName::CircleCheck, 16.0, p.success))
                    .child("Esta factura está pagada."),
            );
        }

        // `Block title="Historial"`.
        let mut history = rec.payments.clone();
        history.sort_by(|a, b| b.date.cmp(&a.date));
        let mut block = div().flex().flex_col().gap(px(12.0)).min_w(px(0.0)).child(eyebrow("Historial", p));
        if history.is_empty() {
            block = block.child(div().text_sm().text_color(p.muted).child("Todavía no hay pagos."));
        } else {
            let hover = p.surface_secondary;
            let ghost_fg = btn_fg(BtnVariant::Ghost, p);
            let mut list = div().flex().flex_col();
            for (i, x) in history.into_iter().enumerate() {
                let rate = if x.rate > 0.0 && !x.rate_base.is_empty() {
                    let strong = ed::strongest(&cur, &x.rate_base).to_string();
                    let other = if strong == cur { x.rate_base.clone() } else { cur.clone() };
                    format!("1 {} = {} {}", ed::unit_name(&strong), ed::num_text(x.rate), ed::unit_name(&other))
                } else {
                    String::new()
                };
                let meta = [date_text_es(&x.date), x.method.clone(), rate, x.note.clone()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
                let receipt = (!x.receipt_id.is_empty()).then(|| self.snapshot.docs.iter().find(|d| d.id == x.receipt_id).cloned()).flatten();
                let pid = x.id.clone();
                let mut row = div()
                    .id(ElementId::Name(format!("ed-pay-row-{i}").into()))
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .rounded(px(12.0))
                    .px(px(8.0))
                    .py(px(8.0))
                    .hover(move |s| s.bg(hover))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .flex()
                            .flex_col()
                            .child(div().text_sm().font_weight(FontWeight::BOLD).text_color(p.fg).child(money(x.amount, &cur)))
                            .child(div().truncate().text_xs().text_color(p.muted).child(meta)),
                    );
                if let Some(r) = receipt {
                    let rid = r.id.clone();
                    row = row.child(
                        div()
                            .id(ElementId::Name(format!("ed-pay-receipt-{i}").into()))
                            .flex_none()
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(p.fg)
                            .cursor_pointer()
                            .hover(hover_underline(p))
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .child(if r.number.is_empty() { "Recibo".to_string() } else { r.number.clone() })
                            .on_click(cx.listener(move |this, _ev, _w, cx| this.open_doc_editor(&rid, cx))),
                    );
                }
                row = row.child(
                    sm_btn(ElementId::Name(format!("ed-pay-del-{i}").into()), BtnVariant::Ghost, true, p)
                        .child(icon(IconName::TrashBin, 16.0, ghost_fg))
                        .on_click(cx.listener(move |this, _ev, _w, cx| {
                            this.alert_seq += 1;
                            this.doc_edit.ask = Some(EdAsk::DeletePayment(pid.clone()));
                            cx.notify();
                        })),
                );
                list = list.child(row);
            }
            block = block.child(list);
        }
        col.child(block).into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn share_stamps_accept_iso_and_millis() {
        assert_eq!(stamp_of(None), "");
        assert!(stamp_of(Some(&json!(1_765_000_000_000_i64))).contains(" de "));
        assert!(stamp_of(Some(&json!("2026-12-07T10:00:00Z"))).contains("diciembre"));
        assert!(local_day_of_ms(0).is_some());
    }
}
