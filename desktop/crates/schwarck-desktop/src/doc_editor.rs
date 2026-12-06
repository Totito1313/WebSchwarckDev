//! Editor visual tipo hoja (`DocEditor`) transcrito de `src/ui/negocio/editor/{Editor,Hoja,Paneles}.jsx`.
//! - Barra superior flotante con estado, selector de moneda (`USD`/`VES`), acción contextual principal,
//!   `SplitButton` «Más acciones» (`Duplicar`, `Convertir a factura`, `Anular`, `Eliminar` con `AlertDialog`)
//!   y botón directo «Imprimir / PDF vectorial».
//! - Hoja central con cabecera Schwarck, datos de cliente, tabla interactiva de líneas y totales USD/VES.
//! - Inspector lateral derecho con pestañas deslizantes (`Catálogo | Pagos | Compartir`).

use crate::{ConfirmDelete, ModalKind, SchwarckApp};
use gpui::{
    Context, ElementId, FontWeight, InteractiveElement, IntoElement, MouseButton, ParentElement,
    StatefulInteractiveElement, Styled, div, px, rgb,
};
use schwarck_core::models::DocRecord;
use schwarck_ui::{
    BtnSize, BtnVariant, IconName, Palette, TabsVariant, Tone, button, close_button,
    dropdown_item, group_segment_left, group_segment_right, hero_button, hero_button_icon, icon,
    icon_button, popover_surface, separator_h, sliding_tabs, soft_chip, split_button_shell,
    tab_item, widget,
};

pub fn render_doc_editor(
    app: &SchwarckApp,
    doc: &DocRecord,
    p: Palette,
    cx: &mut Context<SchwarckApp>,
) -> impl IntoElement {
    let totals = doc.totals();
    let computed_status = doc.computed_status();
    let doc_id = doc.id.clone();
    let doc_num_label = if doc.number.is_empty() {
        format!("{} (borrador)", doc.type_label())
    } else {
        format!("{} {}", doc.type_label(), doc.number)
    };
    let customer = app
        .snapshot
        .customers
        .iter()
        .find(|c| c.id == doc.customer_id);
    let is_signable = matches!(doc.doc_type.as_str(), "quote" | "proposal");

    // Acción principal contextual según tipo y estado (Editor.jsx:143)
    let primary_btn = if computed_status == "draft" {
        let did = doc_id.clone();
        hero_button_icon("ed-act-send", IconName::PaperPlane, "Marcar enviada", BtnVariant::Primary, p)
            .on_click(cx.listener(move |this, _ev, _w, cx| this.set_doc_status(&did, "sent", cx)))
    } else if is_signable {
        let did = doc_id.clone();
        hero_button_icon("ed-act-conv", IconName::Receipt, "Convertir en factura", BtnVariant::Primary, p)
            .on_click(cx.listener(move |this, _ev, _w, cx| this.convert_doc_to_invoice(&did, cx)))
    } else if totals.due > 0.01 {
        let did = doc_id.clone();
        let due = totals.due;
        hero_button_icon("ed-act-pay", IconName::CircleDollar, format!("Cobrar ${due:.2}"), BtnVariant::Primary, p)
            .on_click(cx.listener(move |this, _ev, _w, cx| this.record_payment(&did, due, cx)))
    } else {
        let did = doc_id.clone();
        hero_button_icon("ed-act-pdf", IconName::Printer, "Abrir PDF", BtnVariant::Primary, p)
            .on_click(cx.listener(move |this, _ev, _w, cx| this.export_and_open_pdf(&did, cx)))
    };

    // SplitButton «Más acciones» (Duplicar, Convertir, Volver a borrador, Anular, Eliminar)
    let did_dup = doc_id.clone();
    let did_conv = doc_id.clone();
    let did_draft = doc_id.clone();
    let did_void = doc_id.clone();
    let did_del = doc_id.clone();
    let del_title = doc_num_label.clone();

    let more_split = div()
        .relative()
        .flex()
        .flex_col()
        .items_end()
        .child(split_button_shell(
            group_segment_left(
                "ed-more-pdf",
                Some(IconName::Printer),
                Some("PDF".into()),
                BtnVariant::Secondary,
                BtnSize::Sm,
                p,
            )
            .on_click(cx.listener({
                let did = doc_id.clone();
                move |this, _ev, _w, cx| this.export_and_open_pdf(&did, cx)
            }))
            .into_any_element(),
            group_segment_right(
                "ed-more-chev",
                Some(IconName::ChevronDown),
                None,
                BtnVariant::Secondary,
                BtnSize::Sm,
                p,
            )
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(|this, _ev, _w, cx| {
                this.doc_editor_menu_open = !this.doc_editor_menu_open;
                cx.notify();
            }))
            .into_any_element(),
            false,
            BtnVariant::Secondary,
            p,
        ))
        .children(app.doc_editor_menu_open.then(|| {
            div()
                .absolute()
                .top(px(38.0))
                .right(px(0.0))
                .child(popover_surface(
                    "ed-more-pop",
                    220.0,
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            dropdown_item("edm-dup", Some(IconName::Copy), "Duplicar como borrador", None, None, false, p)
                                .on_click(cx.listener(move |this, _ev, _w, cx| {
                                    this.doc_editor_menu_open = false;
                                    this.duplicate_doc(&did_dup, cx);
                                })),
                        )
                        .children(is_signable.then(|| {
                            dropdown_item("edm-conv", Some(IconName::Receipt), "Convertir a factura", None, None, false, p)
                                .on_click(cx.listener(move |this, _ev, _w, cx| {
                                    this.doc_editor_menu_open = false;
                                    this.convert_doc_to_invoice(&did_conv, cx);
                                }))
                        }))
                        .child(
                            dropdown_item("edm-draft", Some(IconName::ArrowRotateLeft), "Volver a borrador", None, None, false, p)
                                .on_click(cx.listener(move |this, _ev, _w, cx| {
                                    this.doc_editor_menu_open = false;
                                    this.set_doc_status(&did_draft, "draft", cx);
                                })),
                        )
                        .child(
                            dropdown_item("edm-void", Some(IconName::Ban), "Anular documento", None, None, false, p)
                                .on_click(cx.listener(move |this, _ev, _w, cx| {
                                    this.doc_editor_menu_open = false;
                                    this.set_doc_status(&did_void, "void", cx);
                                })),
                        )
                        .child(div().my(px(4.0)).child(separator_h(p)))
                        .child(
                            dropdown_item("edm-del", Some(IconName::TrashBin), "Eliminar", None, None, true, p)
                                .on_click(cx.listener(move |this, _ev, _w, cx| {
                                    this.doc_editor_menu_open = false;
                                    this.request_delete(
                                        ConfirmDelete {
                                            table: "crm_docs",
                                            ids: vec![did_del.clone()],
                                            heading: format!("¿Eliminar {del_title}?"),
                                            message: "Se eliminará de SQLite local y se propagará la baja a Supabase al sincronizar.".into(),
                                            close_editor: true,
                                        },
                                        cx,
                                    );
                                })),
                        )
                        .into_any_element(),
                    p,
                ))
        }));

    // Barra superior estilo `sw-glass` del editor (`Editor.jsx`)
    let top_bar = div()
        .w_full()
        .rounded_full()
        .bg(p.glass)
        .border_1()
        .border_color(p.border)
        .shadow(p.surface_shadow())
        .px(px(10.0))
        .py(px(6.0))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(10.0))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(
                    hero_button_icon("ed-back", IconName::ArrowLeft, "Volver", BtnVariant::Ghost, p)
                        .on_click(cx.listener(|this, _ev, _w, cx| {
                            this.editing_doc_id = None;
                            this.doc_editor_menu_open = false;
                            cx.notify();
                        })),
                )
                .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(doc_num_label.clone()))
                .child(crate::views::tag_chip(crate::forms::doc_status(&computed_status), p)),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(
                    hero_button(
                        "ed-iva-toggle",
                        if doc.tax.as_ref().is_some_and(|t| t.rate > 0.0) { "IVA 16%" } else { "Exento" },
                        BtnVariant::Tertiary,
                        p,
                    )
                    .on_click(cx.listener({
                        let did = doc_id.clone();
                        let next_rate = if doc.tax.as_ref().is_some_and(|t| t.rate > 0.0) { 0.0 } else { 16.0 };
                        move |this, _ev, _w, cx| this.set_doc_tax_rate(&did, next_rate, cx)
                    })),
                )
                .child(
                    hero_button(
                        "ed-cur-toggle",
                        if doc.currency == "VES" { "Moneda: VES" } else { "Moneda: USD" },
                        BtnVariant::Tertiary,
                        p,
                    )
                    .on_click(cx.listener({
                        let did = doc_id.clone();
                        let next_cur = if doc.currency == "VES" { "USD" } else { "VES" };
                        move |this, _ev, _w, cx| this.set_doc_currency(&did, next_cur, cx)
                    })),
                )
                .child(primary_btn)
                .child(more_split),
        );

    // ── Hoja visual central (`Hoja.jsx`) ─────────────────────────────────────
    let sheet = div()
        .flex_1()
        .min_w(px(0.0))
        .rounded(px(26.0))
        .bg(p.surface)
        .border_1()
        .border_color(p.border)
        .shadow(p.overlay_shadow())
        .p(px(28.0))
        .flex()
        .flex_col()
        .gap(px(20.0))
        // Membrete Schwarck + Datos del documento
        .child(
            div()
                .flex()
                .items_start()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(12.0))
                        .child(
                            div()
                                .w(px(40.0))
                                .h(px(40.0))
                                .rounded(px(14.0))
                                .bg(p.brand_gradient())
                                .text_color(rgb(0xffffff))
                                .text_base()
                                .font_weight(FontWeight::EXTRA_BOLD)
                                .flex()
                                .items_center()
                                .justify_center()
                                .child("S"),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .child(div().text_sm().font_weight(FontWeight::BOLD).child("SCHWARCK DEVELOPER"))
                                .child(div().text_xs().text_color(p.muted).child("Estudio Digital · Ingeniería & Diseño")),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .items_end()
                        .gap(px(2.0))
                        .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(p.accent_soft_fg).child(doc.type_label().to_uppercase()))
                        .child(div().text_xl().font_weight(FontWeight::EXTRA_BOLD).child(if doc.number.is_empty() { "BORRADOR".into() } else { doc.number.clone() }))
                        .child(div().text_xs().text_color(p.muted).child(format!("Emisión: {}", doc.issue_date))),
                ),
        )
        .child(separator_h(p))
        // Bloque cliente + selector rápido de cliente
        .child(
            div()
                .rounded(px(18.0))
                .bg(p.surface_secondary)
                .p(px(14.0))
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(2.0))
                                .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(p.muted).child("PARA EL CLIENTE"))
                                .child(div().text_sm().font_weight(FontWeight::BOLD).child(
                                    customer.map(|c| c.name.clone()).unwrap_or_else(|| "Sin cliente asignado".into()),
                                ))
                                .children(customer.map(|c| {
                                    div().text_xs().text_color(p.muted).child(format!("{} · {} · {}", c.company, c.email, c.phone))
                                })),
                        )
                        .child(soft_chip(doc.currency.clone(), Tone::Accent, p)),
                )
                .children((!app.snapshot.customers.is_empty()).then(|| {
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(6.0))
                        .child(div().text_xs().text_color(p.muted).child("Cambiar cliente:"))
                        .children(app.snapshot.customers.iter().take(5).map(|c| {
                            let did = doc_id.clone();
                            let cid = c.id.clone();
                            let active = doc.customer_id == c.id;
                            hero_button(
                                ElementId::Name(format!("ed-cu-{}", c.id).into()),
                                c.name.clone(),
                                if active { BtnVariant::Primary } else { BtnVariant::Tertiary },
                                p,
                            )
                            .on_click(cx.listener(move |this, _ev, _w, cx| {
                                this.set_doc_customer(&did, &cid, cx);
                            }))
                        }))
                })),
        )
        // Tabla de líneas del documento
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(
                    div()
                        .px(px(10.0))
                        .py(px(6.0))
                        .rounded(px(10.0))
                        .bg(p.surface_secondary)
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(div().flex_1().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(p.muted).child("Concepto"))
                        .child(div().w(px(56.0)).text_right().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(p.muted).child("Cant."))
                        .child(div().w(px(84.0)).text_right().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(p.muted).child("Precio"))
                        .child(div().w(px(88.0)).text_right().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(p.muted).child("Importe"))
                        .child(div().w(px(30.0))),
                )
                .children(doc.items.iter().enumerate().map(|(idx, ln)| {
                    let did_dec = doc_id.clone();
                    let did_inc = doc_id.clone();
                    let did_rm = doc_id.clone();
                    div()
                        .px(px(10.0))
                        .py(px(8.0))
                        .rounded(px(12.0))
                        .border_b_1()
                        .border_color(p.separator)
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(div().flex_1().text_xs().font_weight(FontWeight::MEDIUM).child(ln.description.clone()))
                        .child(
                            div()
                                .w(px(82.0))
                                .flex()
                                .items_center()
                                .justify_end()
                                .gap(px(3.0))
                                .child(
                                    icon_button(ElementId::Name(format!("ed-qdec-{idx}").into()), IconName::Minus, BtnVariant::Ghost, BtnSize::Xs, p)
                                        .on_click(cx.listener(move |this, _ev, _w, cx| this.bump_doc_line_qty(&did_dec, idx, -1.0, cx))),
                                )
                                .child(div().w(px(26.0)).text_center().text_xs().font_weight(FontWeight::SEMIBOLD).child(format!("{:.0}", ln.qty)))
                                .child(
                                    icon_button(ElementId::Name(format!("ed-qinc-{idx}").into()), IconName::Plus, BtnVariant::Ghost, BtnSize::Xs, p)
                                        .on_click(cx.listener(move |this, _ev, _w, cx| this.bump_doc_line_qty(&did_inc, idx, 1.0, cx))),
                                ),
                        )
                        .child(div().w(px(84.0)).text_right().text_xs().text_color(p.muted).child(format!("${:.2}", ln.price)))
                        .child(div().w(px(88.0)).text_right().text_xs().font_weight(FontWeight::SEMIBOLD).child(format!("${:.2}", ln.qty * ln.price)))
                        .child(
                            close_button(ElementId::Name(format!("ed-rm-ln-{idx}").into()), p)
                                .on_click(cx.listener(move |this, _ev, _w, cx| {
                                    this.remove_doc_line(&did_rm, idx, cx);
                                })),
                        )
                }))
                .child(
                    div().pt(px(4.0)).child(
                        hero_button_icon("ed-add-ln-sheet", IconName::Plus, "Añadir línea de concepto", BtnVariant::Secondary, p)
                            .on_click(cx.listener(|this, _ev, w, cx| this.open_modal(ModalKind::AddDocLine, w, cx))),
                    ),
                ),
        )
        .child(separator_h(p))
        // Bloque de totales USD / VES
        .child(
            div()
                .flex()
                .justify_end()
                .child(
                    div()
                        .w(px(300.0))
                        .rounded(px(18.0))
                        .bg(p.surface_secondary)
                        .p(px(14.0))
                        .flex()
                        .flex_col()
                        .gap(px(6.0))
                        .child(
                            div()
                                .flex()
                                .justify_between()
                                .text_xs()
                                .text_color(p.muted)
                                .child("Subtotal")
                                .child(format!("${:.2}", totals.subtotal)),
                        )
                        .child(
                            div()
                                .flex()
                                .justify_between()
                                .text_xs()
                                .text_color(p.muted)
                                .child("IVA / Impuestos")
                                .child(format!("${:.2}", totals.tax)),
                        )
                        .child(separator_h(p))
                        .child(
                            div()
                                .flex()
                                .justify_between()
                                .text_base()
                                .font_weight(FontWeight::EXTRA_BOLD)
                                .child("Total USD")
                                .child(format!("${:.2}", totals.total)),
                        )
                        .child(
                            div()
                                .flex()
                                .justify_between()
                                .text_xs()
                                .text_color(p.muted)
                                .child(format!("Equivalente BCV ({:.2})", app.bcv_rate))
                                .child(format!("Bs. {:.2}", totals.total * app.bcv_rate)),
                        )
                        .child(
                            div()
                                .flex()
                                .justify_between()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(if totals.due > 0.01 { p.accent_soft_fg } else { p.success_soft_fg })
                                .child("Saldo pendiente")
                                .child(format!("${:.2}", totals.due)),
                        ),
                ),
        )
        .children((!doc.notes.is_empty()).then(|| {
            div()
                .rounded(px(14.0))
                .bg(p.surface_secondary)
                .p(px(12.0))
                .text_xs()
                .text_color(p.muted)
                .child(format!("Notas: {}", doc.notes))
        }));

    // ── Inspector lateral derecho (`Paneles.jsx`: Catálogo | Pagos | Compartir) ──
    let tab_idx = app.doc_editor_panel_tab.min(2);
    let panel_tabs = sliding_tabs(
        &app.tabs_reg,
        "doc-editor-panel-tabs",
        tab_idx,
        TabsVariant::Track,
        vec![
            tab_item("ep-cat", Some(IconName::Box), "Catálogo", tab_idx == 0, TabsVariant::Track, p)
                .on_click(cx.listener(|this, _ev, _w, cx| {
                    this.doc_editor_panel_tab = 0;
                    cx.notify();
                }))
                .into_any_element(),
            tab_item("ep-pay", Some(IconName::CircleDollar), "Pagos", tab_idx == 1, TabsVariant::Track, p)
                .on_click(cx.listener(|this, _ev, _w, cx| {
                    this.doc_editor_panel_tab = 1;
                    cx.notify();
                }))
                .into_any_element(),
            tab_item("ep-shr", Some(IconName::Link), "Compartir", tab_idx == 2, TabsVariant::Track, p)
                .on_click(cx.listener(|this, _ev, _w, cx| {
                    this.doc_editor_panel_tab = 2;
                    cx.notify();
                }))
                .into_any_element(),
        ],
        p,
    );

    let panel_body = match tab_idx {
        0 => {
            if app.snapshot.catalog.is_empty() {
                div()
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .child(div().text_xs().text_color(p.muted).child("Sin servicios guardados en Catálogo todavía."))
                    .child(
                        hero_button_icon("ep-new-cat", IconName::Plus, "Crear servicio", BtnVariant::Secondary, p)
                            .on_click(cx.listener(|this, _ev, w, cx| this.open_modal(ModalKind::NewCatalogItem, w, cx))),
                    )
                    .into_any_element()
            } else {
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .child(div().text_xs().text_color(p.muted).child("Toca un servicio para inyectarlo en la hoja:"))
                    .children(app.snapshot.catalog.iter().map(|cat| {
                        let d_id = doc_id.clone();
                        let nm = cat.name.clone();
                        let pr = cat.price;
                        div()
                            .id(ElementId::Name(format!("ep-inj-{}", cat.id).into()))
                            .px(px(12.0))
                            .py(px(9.0))
                            .rounded(px(14.0))
                            .bg(p.surface_secondary)
                            .cursor_pointer()
                            .hover(move |s| s.bg(p.surface_tertiary))
                            .on_click(cx.listener(move |this, _ev, _w, cx| {
                                this.inject_catalog_line(&d_id, &nm, pr, cx);
                            }))
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).child(cat.name.clone()))
                                    .child(div().text_xs().text_color(p.muted).child(cat.description.clone())),
                            )
                            .child(soft_chip(format!("+${:.0}", cat.price), Tone::Accent, p))
                    }))
                    .into_any_element()
            }
        }
        1 => {
            let did_full = doc_id.clone();
            let did_half = doc_id.clone();
            let due = totals.due;
            div()
                .flex()
                .flex_col()
                .gap(px(10.0))
                .child(
                    div()
                        .rounded(px(14.0))
                        .bg(p.surface_secondary)
                        .p(px(12.0))
                        .flex()
                        .justify_between()
                        .child(div().text_xs().text_color(p.muted).child("Cobrado / Total"))
                        .child(div().text_xs().font_weight(FontWeight::BOLD).child(format!("${:.2} / ${:.2}", totals.paid, totals.total))),
                )
                .children((due > 0.01).then(|| {
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(6.0))
                        .child(
                            button(
                                "ep-pay-full",
                                format!("Registrar cobro completo (${due:.2})"),
                                BtnVariant::Primary,
                                BtnSize::Sm,
                                Some(IconName::CircleCheck),
                                None,
                                false,
                                false,
                                p,
                            )
                            .on_click(cx.listener(move |this, _ev, _w, cx| this.record_payment(&did_full, due, cx))),
                        )
                        .child(
                            hero_button_icon("ep-pay-half", IconName::CircleDollar, format!("Registrar abono 50 % (${:.2})", due * 0.5), BtnVariant::Secondary, p)
                                .on_click(cx.listener(move |this, _ev, _w, cx| this.record_payment(&did_half, (due * 0.5 * 100.0).round() / 100.0, cx))),
                        )
                }))
                .children(doc.payments.iter().enumerate().map(|(i, pay)| {
                    div()
                        .px(px(10.0))
                        .py(px(7.0))
                        .rounded(px(12.0))
                        .bg(p.surface_secondary)
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(div().text_xs().child(format!("Pago #{} · {}", i + 1, pay.method)))
                        .child(div().text_xs().font_weight(FontWeight::BOLD).text_color(p.success_soft_fg).child(format!("+${:.2}", pay.amount)))
                }))
                .into_any_element()
        }
        _ => {
            let did_lnk = doc_id.clone();
            let did_pdf = doc_id.clone();
            div()
                .flex()
                .flex_col()
                .gap(px(10.0))
                .child(div().text_xs().text_color(p.muted).child("Enlace público /documento/#token (Edge Function activa en Supabase):"))
                .child(
                    div()
                        .rounded(px(14.0))
                        .bg(p.surface_secondary)
                        .p(px(10.0))
                        .text_xs()
                        .text_color(p.fg)
                        .child(
                            doc.share_token
                                .as_ref()
                                .map(|t| format!("https://schwarckdev.com/documento/#{t}"))
                                .unwrap_or_else(|| "Aún sin enlace generado".into()),
                        ),
                )
                .child(
                    hero_button_icon("ep-copy-link", IconName::Copy, "Generar y copiar enlace", BtnVariant::Primary, p)
                        .on_click(cx.listener(move |this, _ev, _w, cx| this.share_doc_link(&did_lnk, cx))),
                )
                .child(
                    hero_button_icon("ep-open-pdf", IconName::FileText, "Exportar y abrir PDF vectorial", BtnVariant::Secondary, p)
                        .on_click(cx.listener(move |this, _ev, _w, cx| this.export_and_open_pdf(&did_pdf, cx))),
                )
                .into_any_element()
        }
    };

    let side_panel = div().w(px(330.0)).flex_none().child(widget(
        "Panel del documento",
        Some("Catálogo, cobros append-only y envío".into()),
        None,
        div()
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(panel_tabs)
            .child(panel_body),
        p,
    ));

    let _ = icon;
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(18.0))
        .child(top_bar)
        .child(div().w_full().flex().items_start().gap(px(18.0)).child(sheet).child(side_panel))
}
