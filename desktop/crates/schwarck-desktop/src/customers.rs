//! Clientes (`src/ui/negocio/screens/Clientes.jsx`): la lista `DataGrid` con lo facturado y lo que falta
//! por cobrar de cada uno, y su ficha a página completa (`Cliente`, la ruta `#/clientes/:id`).
//! Editar un cliente no cambia lo ya emitido: cada documento guarda su propia copia de sus datos.

use crate::{ConfirmDelete, ModalKind, SchwarckApp, Section, forms};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, ClipboardItem, Context, Div, ElementId, FontWeight, InteractiveElement, IntoElement, MouseButton, ParentElement,
    StatefulInteractiveElement, Styled, UnderlineStyle, Window, div, hsla, px,
};
use schwarck_core::models::{
    BASE_CURRENCY, Customer, CustomerStats, DocRecord, csv_text, customer_stats, js_number, money, short_date_es,
};
use schwarck_ui::*;

/// Una fila del `DataGrid`: el cliente y sus cuentas (`{ id, c, s }` de `Clientes.jsx:123`).
pub struct CustomerRow {
    pub c: Customer,
    pub s: CustomerStats,
}

/// `fmt` de `domain.js:31`: el importe en la moneda principal.
fn fmt(v: f64) -> String {
    money(v, BASE_CURRENCY)
}

/// Opciones del filtro «Situación» (`Clientes.jsx:146-151`).
const SITUATION: [(&str, &str); 4] = [
    ("due", "Con saldo por cobrar"),
    ("overdue", "Con facturas vencidas"),
    ("projects", "Con proyectos"),
    ("none", "Sin facturas"),
];

/// Columnas con `sortValue`, en el orden del menú «Orden» (también «Correo», aunque esté oculta).
const SORTABLE: [(&str, &str); 5] = [("name", "Cliente"), ("email", "Correo"), ("billed", "Facturado"), ("due", "Por cobrar"), ("projects", "Proyectos")];

/// Orden de partida del `DataGrid` (`defaultSort={{ column: 'name', direction: 'ascending' }}`).
pub const DEFAULT_SORT: (&str, SortDir) = ("name", SortDir::Asc);

fn situation_match(r: &CustomerRow, key: &str) -> bool {
    match key {
        "due" => r.s.due > 0.0,
        "overdue" => r.s.overdue > 0,
        "projects" => r.s.projects > 0,
        _ => r.s.billed == 0.0,
    }
}

/// Monedas de los clientes en el orden en que aparecen (`new Set(customers.map((c) => c.currency))`).
pub fn customer_currencies(customers: &[Customer]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for c in customers {
        if !c.currency.is_empty() && !out.contains(&c.currency) {
            out.push(c.currency.clone());
        }
    }
    out
}

/// `shown` del `DataGrid`: la búsqueda, los filtros y el orden, como en `DataGrid.jsx:70-90`.
pub fn customer_rows(app: &SchwarckApp, q: &str) -> Vec<CustomerRow> {
    let today = forms::local_today();
    let needle = forms::plain(q.trim());
    // El filtro «Moneda» solo existe con más de una moneda.
    let by_currency = customer_currencies(&app.snapshot.customers).len() > 1 && !app.customers_currency_picked.is_empty();
    let mut rows: Vec<CustomerRow> = app
        .snapshot
        .customers
        .iter()
        .filter(|c| needle.is_empty() || forms::plain(&format!("{} {} {} {}", c.name, c.company, c.email, c.phone)).contains(&needle))
        .map(|c| CustomerRow { s: customer_stats(&c.id, &app.snapshot.docs, &app.snapshot.projects, &today), c: c.clone() })
        .filter(|r| app.customers_filters_picked.is_empty() || app.customers_filters_picked.iter().any(|k| situation_match(r, k)))
        .filter(|r| !by_currency || app.customers_currency_picked.contains(&r.c.currency))
        .collect();
    let (col, dir) = app.customers_sort;
    rows.sort_by(|a, b| {
        let ord = match col {
            "email" => forms::plain(&a.c.email).cmp(&forms::plain(&b.c.email)),
            "billed" => a.s.billed.total_cmp(&b.s.billed),
            "due" => a.s.due.total_cmp(&b.s.due),
            "projects" => a.s.projects.cmp(&b.s.projects),
            _ => forms::plain(&a.c.name).cmp(&forms::plain(&b.c.name)),
        };
        if dir == SortDir::Desc { ord.reverse() } else { ord }
    });
    rows
}

/// La web abre `https://…` aunque se escribiera sin protocolo (`safeWeb` de `Clientes.jsx:236`).
pub fn safe_web(raw: &str) -> Option<String> {
    let raw = raw.trim();
    if raw.is_empty() {
        return None;
    }
    let lower = raw.to_ascii_lowercase();
    let url = if lower.starts_with("http://") || lower.starts_with("https://") {
        raw.to_string()
    } else {
        format!("https://{}", raw.trim_start_matches(|ch: char| !ch.is_ascii_alphanumeric()))
    };
    let host = url.split_once("://")?.1.split(['/', '?', '#']).next()?;
    (!host.is_empty() && !host.contains(char::is_whitespace)).then_some(url)
}

/// `mailto:` sin saltos, espacios, `?` ni `&` (`cleanEmail`).
pub fn mail_href(email: &str) -> Option<String> {
    let clean: String = email.chars().filter(|ch| !ch.is_whitespace() && *ch != '?' && *ch != '&').collect();
    (!clean.is_empty()).then(|| format!("mailto:{clean}"))
}

/// `tel:` con solo los dígitos y el `+`.
pub fn tel_href(phone: &str) -> String {
    format!("tel:{}", phone.chars().filter(|ch| ch.is_ascii_digit() || *ch == '+').collect::<String>())
}

/// `sw-eyebrow`: 11 px, seminegrita, en mayúsculas y apagada.
pub(crate) fn eyebrow(text: &str, p: Palette) -> Div {
    div().text_size(px(11.0)).font_weight(FontWeight::SEMIBOLD).text_color(p.muted).child(text.to_uppercase())
}

/// `Link` de HeroUI (`link.css`): `font-medium` y subrayado `decoration-muted/50` de 1,5 px al pasar.
pub(crate) fn hover_underline(p: Palette) -> impl Fn(gpui::StyleRefinement) -> gpui::StyleRefinement {
    move |mut s| {
        s.text_style().underline = Some(UnderlineStyle { thickness: px(1.5), color: Some(p.muted.opacity(0.5)), wavy: false });
        s
    }
}

/// `Panel` de `parts.jsx:57`: `Card` con `Card.Header` (título y descripción a la izquierda, acción a la
/// derecha) y `Card.Content` (`flex-col gap-1`).
pub(crate) fn panel(title: &str, description: Option<String>, action: Option<AnyElement>, content: impl IntoElement, p: Palette) -> Div {
    let mut text = div()
        .flex()
        .min_w(px(0.0))
        .flex_col()
        .gap(px(2.0))
        .child(div().text_sm().line_height(px(24.0)).font_weight(FontWeight::MEDIUM).text_color(p.fg).child(title.to_string()));
    if let Some(d) = description {
        text = text.child(div().text_sm().line_height(px(20.0)).text_color(p.muted).child(d));
    }
    hero_card(CardVariant::Default, p)
        .min_w(px(0.0))
        .child(div().flex().items_start().justify_between().gap(px(12.0)).child(text).children(action))
        .child(div().flex().flex_1().flex_col().gap(px(4.0)).min_w(px(0.0)).child(content))
}

/// `Stat` de `parts.jsx:34`: etiqueta `sw-eyebrow`, la cifra en `sw-figure text-4xl` y la línea de contexto.
pub(crate) fn stat(label: &str, value: String, sub: String, tone: Option<gpui::Hsla>, p: Palette) -> Div {
    hero_card(CardVariant::Default, p)
        .h_full()
        .min_w(px(0.0))
        .child(div().flex().items_start().justify_between().gap(px(8.0)).child(eyebrow(label, p)))
        .child(sw_figure(value, 36.0, tone.unwrap_or(p.fg)).truncate())
        .child(div().truncate().text_xs().text_color(p.muted).child(sub))
}

/* ── La lista (`Clientes`) ─────────────────────────────────────────────── */

pub fn render_customers(app: &SchwarckApp, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    if let Some(id) = app.customer_page.clone() {
        return render_customer_page(app, &id, p, cx);
    }
    let page = div().w_full().flex().flex_col().gap(px(24.0)).child(page_header(
        "VENTAS",
        "Clientes",
        "Sus datos se copian en cada documento nuevo.",
        Some(
            hero_button_md("cu-new", Some(IconName::PersonPlus), "Nuevo cliente", BtnVariant::Primary, p)
                .on_click(cx.listener(|this, _ev, w, cx| this.open_modal(ModalKind::NewCustomer, w, cx)))
                .into_any_element(),
        ),
        p,
    ));

    if app.snapshot.customers.is_empty() {
        return page
            .child(empty_state(
                IconName::Persons,
                "Todavía no hay clientes",
                "Guarda el primero y sus datos se rellenarán solos en cada factura.",
                Some(
                    hero_button_md("cu-emp", None, "Nuevo cliente", BtnVariant::Primary, p)
                        .on_click(cx.listener(|this, _ev, w, cx| this.open_modal(ModalKind::NewCustomer, w, cx)))
                        .into_any_element(),
                ),
                p,
            ))
            .into_any_element();
    }

    let q = app.in_ventas_search.read(cx).value().to_string();
    let rows = customer_rows(app, &q);
    let currencies = customer_currencies(&app.snapshot.customers);
    let sit_n = app.customers_filters_picked.len();
    let cur_n = if currencies.len() > 1 { app.customers_currency_picked.len() } else { 0 };

    /* Barra del `DataGrid` (`DataGrid.jsx:124-246`): buscador `sm:w-64`, un `Dropdown` por filtro, «Orden»,
     * «Columnas» y «Quitar filtros». Los de selección múltiple se quedan abiertos al marcar. */
    let dropdown = |key: &'static str, btn: gpui::Stateful<Div>, menu: Option<AnyElement>, cx: &mut Context<SchwarckApp>| -> Div {
        let mut wrap = div().relative().child(
            btn.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(move |this, _ev, _w, cx| this.toggle_combobox(key, cx))),
        );
        if let Some(m) = menu {
            wrap = wrap.child(div().absolute().top(px(38.0)).left(px(0.0)).child(m));
        }
        wrap
    };

    let sit_menu = (app.active_combobox == Some("cust-situacion")).then(|| {
        let items: Vec<AnyElement> = SITUATION
            .into_iter()
            .map(|(k, label)| {
                dropdown_check_item(ElementId::Name(format!("cu-sit-{k}").into()), label, None, app.customers_filters_picked.contains(k), p)
                    .on_click(cx.listener(move |this, _ev, _w, cx| this.toggle_customer_filter_opt(k, cx)))
                    .into_any_element()
            })
            .collect();
        context_menu_popover(app.combobox_seq, None, items, 208.0, p).into_any_element()
    });
    let mut toolbar = div()
        .w_full()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(8.0))
        .child(crate::views::ventas_search_field(app, "cu-q-clr", 256.0, p, cx))
        .child(dropdown(
            "cust-situacion",
            data_grid_filter_button("cu-btn-sit", IconName::Funnel, "Situación", sit_n > 0, sit_n, p),
            sit_menu,
            cx,
        ));

    if currencies.len() > 1 {
        let cur_menu = (app.active_combobox == Some("cust-moneda")).then(|| {
            let items: Vec<AnyElement> = currencies
                .iter()
                .map(|code| {
                    let code_c = code.clone();
                    dropdown_check_item(ElementId::Name(format!("cu-cur-{code}").into()), code.clone(), None, app.customers_currency_picked.contains(code), p)
                        .on_click(cx.listener(move |this, _ev, _w, cx| this.toggle_customer_currency(&code_c, cx)))
                        .into_any_element()
                })
                .collect();
            context_menu_popover(app.combobox_seq, None, items, 208.0, p).into_any_element()
        });
        toolbar = toolbar.child(dropdown(
            "cust-moneda",
            data_grid_filter_button("cu-btn-cur", IconName::Funnel, "Moneda", cur_n > 0, cur_n, p),
            cur_menu,
            cx,
        ));
    }

    let ord_menu = (app.active_combobox == Some("cust-orden")).then(|| {
        let mut items: Vec<AnyElement> = Vec::new();
        for (col, label) in SORTABLE {
            for (dir, arrow) in [(SortDir::Asc, "↑"), (SortDir::Desc, "↓")] {
                items.push(
                    dropdown_check_item(
                        ElementId::Name(format!("cu-ord-{col}-{arrow}").into()),
                        label,
                        Some(arrow.into()),
                        app.customers_sort == (col, dir),
                        p,
                    )
                    .on_click(cx.listener(move |this, _ev, _w, cx| {
                        this.customers_sort = (col, dir);
                        this.active_combobox = None;
                        cx.notify();
                    }))
                    .into_any_element(),
                );
            }
        }
        context_menu_popover(app.combobox_seq, None, items, 224.0, p).into_any_element()
    });
    toolbar = toolbar.child(dropdown(
        "cust-orden",
        data_grid_filter_button("cu-btn-ord", IconName::ArrowUpArrowDown, "Orden", true, 0, p),
        ord_menu,
        cx,
    ));

    let col_menu = (app.active_combobox == Some("cust-columnas")).then(|| {
        let items: Vec<AnyElement> = vec![
            dropdown_check_item("cu-col-em", "Correo", None, app.customers_show_email, p)
                .on_click(cx.listener(|this, _ev, _w, cx| {
                    this.customers_show_email = !this.customers_show_email;
                    cx.notify();
                }))
                .into_any_element(),
            dropdown_check_item("cu-col-ph", "Teléfono", None, app.customers_show_phone, p)
                .on_click(cx.listener(|this, _ev, _w, cx| {
                    this.customers_show_phone = !this.customers_show_phone;
                    cx.notify();
                }))
                .into_any_element(),
            dropdown_check_item("cu-col-pr", "Proyectos", None, app.customers_show_projects, p)
                .on_click(cx.listener(|this, _ev, _w, cx| {
                    this.customers_show_projects = !this.customers_show_projects;
                    cx.notify();
                }))
                .into_any_element(),
        ];
        context_menu_popover(app.combobox_seq, Some("Mostrar".into()), items, 208.0, p).into_any_element()
    });
    toolbar = toolbar.child(dropdown(
        "cust-columnas",
        data_grid_filter_button("cu-btn-col", IconName::LayoutColumns, "Columnas", false, 0, p),
        col_menu,
        cx,
    ));
    if sit_n + cur_n > 0 || !q.is_empty() {
        toolbar = toolbar.child(hero_button("cu-clr-all", "Quitar filtros", BtnVariant::Ghost, p).on_click(cx.listener(|this, _ev, w, cx| {
            this.customers_filters_picked.clear();
            this.customers_currency_picked.clear();
            this.in_ventas_search.update(cx, |s, cx| s.set_value("", w, cx));
            cx.notify();
        })));
    }

    // Sin filas: el aviso ocupa el sitio de la tabla (`DataGrid.jsx:248-249`).
    let table = if rows.is_empty() {
        div()
            .w_full()
            .rounded(px(24.0))
            .border_1()
            .border_dashed()
            .border_color(p.border)
            .px(px(24.0))
            .py(px(40.0))
            .text_center()
            .text_sm()
            .text_color(p.muted)
            .child("No hay nada con esos filtros.")
            .into_any_element()
    } else {
        render_grid(app, rows, p, cx)
    };

    page.child(div().w_full().flex().flex_col().gap(px(12.0)).child(toolbar).child(table)).into_any_element()
}

fn render_grid(app: &SchwarckApp, rows: Vec<CustomerRow>, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let all_ids: Vec<String> = rows.iter().map(|r| r.c.id.clone()).collect();
    let sel_n = all_ids.iter().filter(|id| app.selected_ids.contains(*id)).count();
    let (sort_col, sort_dir) = app.customers_sort;
    let sorted_by = |col: &str| (sort_col == col).then_some(sort_dir);
    let plain_header = |label: &'static str, w: f32| {
        div().w(px(w)).flex_none().h(px(36.0)).px(px(14.0)).flex().items_center().text_xs().font_weight(FontWeight::MEDIUM).text_color(p.muted).child(label)
    };

    let mut headers: Vec<AnyElement> = vec![
        div()
            .w(px(40.0))
            .flex()
            .justify_center()
            .child(
                hero_checkbox(
                    "cu-sel-all",
                    "",
                    None,
                    if sel_n > 0 && sel_n == all_ids.len() {
                        CheckState::Checked
                    } else if sel_n > 0 {
                        CheckState::Indeterminate
                    } else {
                        CheckState::Unchecked
                    },
                    false,
                    false,
                    p,
                )
                .on_click(cx.listener(move |this, _ev, _w, cx| this.toggle_select_all(&all_ids, cx))),
            )
            .into_any_element(),
        grid_col_header("cu-s-name", "Cliente", None, false, sorted_by("name"), p)
            .on_click(cx.listener(|this, _ev, _w, cx| this.toggle_customers_sort("name", cx)))
            .into_any_element(),
    ];
    if app.customers_show_email {
        headers.push(
            grid_col_header("cu-s-em", "Correo", Some(190.0), false, sorted_by("email"), p)
                .on_click(cx.listener(|this, _ev, _w, cx| this.toggle_customers_sort("email", cx)))
                .into_any_element(),
        );
    }
    if app.customers_show_phone {
        headers.push(plain_header("Teléfono", 130.0).into_any_element());
    }
    headers.push(
        grid_col_header("cu-s-bil", "Facturado", Some(124.0), true, sorted_by("billed"), p)
            .on_click(cx.listener(|this, _ev, _w, cx| this.toggle_customers_sort("billed", cx)))
            .into_any_element(),
    );
    headers.push(
        grid_col_header("cu-s-due", "Por cobrar", Some(124.0), true, sorted_by("due"), p)
            .on_click(cx.listener(|this, _ev, _w, cx| this.toggle_customers_sort("due", cx)))
            .into_any_element(),
    );
    if app.customers_show_projects {
        headers.push(
            grid_col_header("cu-s-prj", "Proyectos", Some(104.0), true, sorted_by("projects"), p)
                .on_click(cx.listener(|this, _ev, _w, cx| this.toggle_customers_sort("projects", cx)))
                .into_any_element(),
        );
    }
    headers.push(div().w(px(48.0)).flex_none().into_any_element());

    let n_rows = rows.len();
    let row_els: Vec<AnyElement> = rows
        .into_iter()
        .enumerate()
        .map(|(ri, CustomerRow { c, s })| {
            let is_sel = app.selected_ids.contains(&c.id);
            let menu_open = app.customer_row_menu.as_deref() == Some(c.id.as_str());
            let sub = [&c.company, &c.email, &c.phone].into_iter().find(|x| !x.is_empty()).cloned().unwrap_or_else(|| "—".into());
            let muted_or = |v: &str| if v.is_empty() { "—".to_string() } else { v.to_string() };

            let cid_sel = c.id.clone();
            let mut cells: Vec<AnyElement> = vec![
                div()
                    .w(px(40.0))
                    .flex()
                    .justify_center()
                    .child(
                        hero_checkbox(
                            ElementId::Name(format!("cu-chk-{}", c.id).into()),
                            "",
                            None,
                            if is_sel { CheckState::Checked } else { CheckState::Unchecked },
                            false,
                            false,
                            p,
                        )
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(cx.listener(move |this, _ev, _w, cx| this.toggle_select_id(&cid_sel, cx))),
                    )
                    .into_any_element(),
                // `Person` + nombre `font-medium` y, debajo, la empresa, el correo o el teléfono.
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .px(px(14.0))
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .child(person_avatar(&c.name, p))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .flex()
                            .flex_col()
                            .child(div().truncate().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(c.name.clone()))
                            .child(div().truncate().text_xs().text_color(p.muted).child(sub)),
                    )
                    .into_any_element(),
            ];
            if app.customers_show_email {
                cells.push(div().w(px(190.0)).flex_none().px(px(14.0)).truncate().text_color(p.muted).child(muted_or(&c.email)).into_any_element());
            }
            if app.customers_show_phone {
                cells.push(div().w(px(130.0)).flex_none().px(px(14.0)).truncate().text_color(p.muted).child(muted_or(&c.phone)).into_any_element());
            }
            cells.push(div().w(px(124.0)).flex_none().px(px(14.0)).flex().justify_end().text_color(p.fg).child(fmt(s.billed)).into_any_element());
            cells.push(
                div()
                    .w(px(124.0))
                    .flex_none()
                    .px(px(14.0))
                    .flex()
                    .justify_end()
                    .text_color(if s.due > 0.0 && s.overdue > 0 {
                        p.danger
                    } else if s.due > 0.0 {
                        p.fg
                    } else {
                        p.muted
                    })
                    .child(if s.due > 0.0 { fmt(s.due) } else { "—".into() })
                    .into_any_element(),
            );
            if app.customers_show_projects {
                cells.push(
                    div()
                        .w(px(104.0))
                        .flex_none()
                        .px(px(14.0))
                        .flex()
                        .justify_end()
                        .text_color(if s.projects > 0 { p.fg } else { p.muted })
                        .child(if s.projects > 0 { s.projects.to_string() } else { "—".into() })
                        .into_any_element(),
                );
            }

            let cid_menu = c.id.clone();
            let mut menu_cell = div().relative().w(px(48.0)).flex_none().flex().justify_end().child(
                icon_button(ElementId::Name(format!("cu-m-{}", c.id).into()), IconName::EllipsisVertical, BtnVariant::Ghost, BtnSize::Sm, p).tip("Más acciones", p)
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(move |this, _ev, _w, cx| {
                        this.active_combobox = None;
                        this.customer_row_menu = if this.customer_row_menu.as_deref() == Some(cid_menu.as_str()) {
                            None
                        } else {
                            this.context_menu_seq = this.context_menu_seq.wrapping_add(1);
                            Some(cid_menu.clone())
                        };
                        cx.notify();
                    })),
            );
            if menu_open {
                menu_cell = menu_cell.child(
                    div()
                        .absolute()
                        .top(px(34.0))
                        .right(px(0.0))
                        .child(context_menu_popover_flip(app.context_menu_seq, None, row_menu_items(&c, p, cx), 208.0, 36.0, p)),
                );
            }
            cells.push(menu_cell.into_any_element());

            let cid_open = c.id.clone();
            let cid_rclick = c.id.clone();
            data_grid_row_at(ri, n_rows, ElementId::Name(format!("cu-row-{}", c.id).into()), is_sel, cells, p)
                .cursor_pointer()
                .on_click(cx.listener(move |this, _ev, _w, cx| this.open_customer(&cid_open, cx)))
                .on_mouse_down(MouseButton::Right, cx.listener(move |this, _ev, _w, cx| {
                    cx.stop_propagation();
                    this.context_menu_seq = this.context_menu_seq.wrapping_add(1);
                    this.customer_row_menu = Some(cid_rclick.clone());
                    cx.notify();
                }))
                .into_any_element()
        })
        .collect();

    // `minWidth={640}`: por debajo, la tabla se desliza de lado.
    scroll_shadow("cu-list-ss", div()
        .id("cu-list-x")
        .w_full()
        .overflow_x_scroll()
        .child(div().min_w(px(640.0)).child(data_grid_shell(None, headers, row_els, p))), ScrollAxis::Horizontal, p.surface).rounded(16.0)
        .into_any_element()
}

/// `rowMenu` de `Clientes.jsx:184-188`: abrir la ficha, editar y copiar el correo (apagado si no tiene).
fn row_menu_items(c: &Customer, p: Palette, cx: &mut Context<SchwarckApp>) -> Vec<AnyElement> {
    let cid_open = c.id.clone();
    let cid_edit = c.id.clone();
    let mut items: Vec<AnyElement> = vec![
        dropdown_item(ElementId::Name(format!("cum-op-{}", c.id).into()), Some(IconName::Persons), "Abrir la ficha", None, None, false, p)
            .on_click(cx.listener(move |this, _ev, _w, cx| {
                this.customer_row_menu = None;
                this.open_customer(&cid_open, cx);
            }))
            .into_any_element(),
        dropdown_item(ElementId::Name(format!("cum-ed-{}", c.id).into()), Some(IconName::Pencil), "Editar", None, None, false, p)
            .on_click(cx.listener(move |this, _ev, w, cx| {
                this.customer_row_menu = None;
                this.open_edit_customer(&cid_edit, w, cx);
            }))
            .into_any_element(),
    ];
    let mail = dropdown_item(ElementId::Name(format!("cum-em-{}", c.id).into()), Some(IconName::Envelope), "Copiar el correo", None, None, false, p);
    items.push(if c.email.is_empty() {
        // `isDisabled`: `status-disabled` (opacidad 50 %, sin respuesta al pasar ni al pulsar).
        mail.opacity(0.5).cursor_default().hover(|s| s.bg(hsla(0.0, 0.0, 0.0, 0.0))).into_any_element()
    } else {
        let email = c.email.clone();
        mail.on_click(cx.listener(move |this, _ev, _w, cx| {
            this.customer_row_menu = None;
            this.copy_with_toast(email.clone(), "Correo copiado".into(), cx);
        }))
        .into_any_element()
    });
    // Atajos del escritorio: escribirle por WhatsApp y hacerle una factura sin abrir la ficha.
    let digits: String = c.phone.chars().filter(|ch| ch.is_ascii_digit()).collect();
    if !digits.is_empty() {
        let url = format!("https://wa.me/{digits}");
        items.push(
            dropdown_item(ElementId::Name(format!("cum-wa-{}", c.id).into()), Some(IconName::Comment), "Escribir por WhatsApp", None, None, false, p)
                .on_click(cx.listener(move |this, _ev, _w, cx| {
                    this.customer_row_menu = None;
                    cx.open_url(&url);
                    cx.notify();
                }))
                .into_any_element(),
        );
    }
    let cid_inv = c.id.clone();
    items.push(
        dropdown_item(ElementId::Name(format!("cum-inv-{}", c.id).into()), Some(IconName::FileText), "Nueva factura", None, None, false, p)
            .on_click(cx.listener(move |this, _ev, _w, cx| {
                this.customer_row_menu = None;
                this.create_doc_for_customer("invoice", &cid_inv, cx);
            }))
            .into_any_element(),
    );
    items
}

/* ── La ficha (`Cliente`, `Clientes.jsx:220-374`) ──────────────────────── */

pub fn render_customer_page(app: &SchwarckApp, id: &str, p: Palette, cx: &mut Context<SchwarckApp>) -> AnyElement {
    let Some(c) = app.snapshot.customers.iter().find(|x| x.id == id).cloned() else {
        return div()
            .w_full()
            .child(empty_state(
                IconName::Persons,
                "Ese cliente ya no existe",
                "",
                Some(
                    hero_button_md("cu-gone", None, "Ver clientes", BtnVariant::Primary, p)
                        .on_click(cx.listener(|this, _ev, w, cx| this.close_customer_page(w, cx)))
                        .into_any_element(),
                ),
                p,
            ))
            .into_any_element();
    };
    let today = forms::local_today();
    let s = customer_stats(&c.id, &app.snapshot.docs, &app.snapshot.projects, &today);
    let mut docs: Vec<&DocRecord> = app.snapshot.docs.iter().filter(|d| d.customer_id == c.id).collect();
    docs.sort_by(|a, b| b.issue_date.cmp(&a.issue_date));
    // `lg:` de Tailwind: 1024 px de ventana.
    let wide = app.view_w >= 1024.0;

    // `Link href="#/clientes" className="w-fit text-sm text-muted"` con `ArrowLeft size-4`.
    let back = div()
        .id("cu-back")
        .self_start()
        .flex()
        .items_center()
        .rounded(px(12.0))
        .text_sm()
        .font_weight(FontWeight::MEDIUM)
        .text_color(p.muted)
        .cursor_pointer()
        .hover(hover_underline(p))
        .child(icon(IconName::ArrowLeft, 16.0, p.muted))
        .child("Clientes")
        .on_click(cx.listener(|this, _ev, w, cx| this.close_customer_page(w, cx)));

    // `PageHeader` con el `Person size="lg"` en el título, empresa · identificación y las dos acciones.
    let mut head = div().flex().min_w(px(0.0)).flex_col().gap(px(4.0)).child(
        div()
            .flex()
            .items_center()
            .gap(px(12.0))
            .text_size(px(30.0))
            .line_height(px(36.0))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(p.fg)
            .child(person_avatar_sized(&c.name, 48.0, p))
            .child(div().min_w(px(0.0)).child(c.name.clone())),
    );
    let desc: Vec<&str> = [c.company.as_str(), c.tax_id.as_str()].into_iter().filter(|x| !x.is_empty()).collect();
    if !desc.is_empty() {
        head = head.child(div().max_w(px(672.0)).text_sm().text_color(p.muted).child(desc.join(" · ")));
    }
    let cid_edit = c.id.clone();
    let cid_del = c.id.clone();
    let cname = c.name.clone();
    let header = div()
        .w_full()
        .flex()
        .flex_wrap()
        .items_end()
        .justify_between()
        .gap(px(16.0))
        .child(head)
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(8.0))
                .when(s.due > 0.005, |d| {
                    let cid_wa = c.id.clone();
                    d.child(
                        hero_button_md("cu-pg-wa", Some(IconName::Comment), "Recordar el pago", BtnVariant::Secondary, p)
                            .on_click(cx.listener(move |this, _ev, _w, cx| this.send_whatsapp_reminder(&cid_wa, cx))),
                    )
                })
                .when(s.invoices > 0, |d| {
                    let cid_st = c.id.clone();
                    d.child(
                        hero_button_md("cu-pg-st", Some(IconName::FileText), "Estado de cuenta", BtnVariant::Secondary, p)
                            .on_click(cx.listener(move |this, _ev, _w, cx| this.export_customer_statement_pdf(&cid_st, cx))),
                    )
                })
                .child(
                    hero_button_md("cu-pg-edit", Some(IconName::Pencil), "Editar", BtnVariant::Secondary, p)
                        .on_click(cx.listener(move |this, _ev, w, cx| this.open_edit_customer(&cid_edit, w, cx))),
                )
                .child(icon_button("cu-pg-del", IconName::TrashBin, BtnVariant::DangerSoft, BtnSize::Md, p).tip("Eliminar cliente", p).on_click(cx.listener(
                    move |this, _ev, _w, cx| {
                        this.request_delete(
                            ConfirmDelete {
                                table: "crm_customers",
                                ids: vec![cid_del.clone()],
                                heading: format!("¿Eliminar a {cname}?"),
                                message: "Sus documentos se quedan como están: cada uno guarda su copia de sus datos.".into(),
                                close_editor: false,
                            },
                            cx,
                        );
                    },
                ))),
        );

    let stats = div()
        .w_full()
        .grid()
        .grid_cols(if wide { 4 } else { 2 })
        .gap(px(12.0))
        .child(stat("Facturado", fmt(s.billed), format!("{} facturas", s.invoices), None, p))
        .child(stat("Cobrado", fmt(s.collected), "Cada pago a su tasa del día".into(), None, p))
        .child(stat(
            "Por cobrar",
            fmt(s.due),
            if s.overdue > 0 { format!("{} vencidas", s.overdue) } else { "Al día".into() },
            (s.overdue > 0).then_some(p.danger),
            p,
        ))
        .child(stat(
            "Proyectos",
            s.projects.to_string(),
            if s.active_projects > 0 { "Con alguno activo".into() } else { "Ninguno activo".into() },
            None,
            p,
        ));

    let contact = contact_panel(&c, p, cx);
    let docs_panel = docs_panel(&c.id, &docs, p, cx);
    let pages_panel = crate::pages_view::pages_panel(app, &c.id, "", p, cx);
    let files_panel = crate::archivos_view::owner_files_panel(app, "crm_customers", &c.id, p, cx);
    let unbilled_panel = unbilled_panel(app, &c.id, p, cx);
    let grid = if wide {
        div()
            .w_full()
            .grid()
            .grid_cols(3)
            .gap(px(16.0))
            .child(contact)
            .child(docs_panel.col_span(2))
            .when_some(unbilled_panel, |d, f| d.child(f.col_span(3)))
            .child(pages_panel.col_span(3))
            .when_some(files_panel, |d, f| d.child(f.col_span(3)))
    } else {
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(16.0))
            .child(contact)
            .child(docs_panel)
            .when_some(unbilled_panel, |d, f| d.child(f))
            .child(pages_panel)
            .when_some(files_panel, |d, f| d.child(f))
    };

    div().w_full().flex().flex_col().gap(px(24.0)).child(back).child(header).child(stats).child(grid).into_any_element()
}

/// Panel «Contacto»: correo, teléfono, web y dirección (los tres primeros abren su enlace) y las notas.
fn contact_panel(c: &Customer, p: Palette, cx: &mut Context<SchwarckApp>) -> Div {
    let mut entries: Vec<(IconName, String, Option<String>)> = Vec::new();
    if !c.email.is_empty() {
        entries.push((IconName::Envelope, c.email.clone(), mail_href(&c.email)));
    }
    if !c.phone.is_empty() {
        entries.push((IconName::Handset, c.phone.clone(), Some(tel_href(&c.phone))));
    }
    if !c.website.is_empty() {
        entries.push((IconName::Globe, c.website.clone(), safe_web(&c.website)));
    }
    if !c.address.is_empty() {
        entries.push((IconName::MapPin, c.address.clone(), None));
    }

    let mut body = div().flex().flex_col().gap(px(4.0));
    body = if entries.is_empty() {
        body.child(div().text_sm().text_color(p.muted).child("Sin datos de contacto."))
    } else {
        body.child(div().flex().flex_col().gap(px(8.0)).text_sm().children(entries.into_iter().enumerate().map(|(i, (ico, text, href))| {
            let line = div().flex().items_start().gap(px(8.0)).child(div().mt(px(2.0)).flex_none().child(icon(ico, 16.0, p.muted)));
            match href {
                Some(url) => line.child(
                    div()
                        .id(ElementId::Name(format!("cu-ct-{i}").into()))
                        .min_w(px(0.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(p.fg)
                        .cursor_pointer()
                        .hover(hover_underline(p))
                        .on_click(cx.listener(move |_this, _ev, _w, cx| cx.open_url(&url)))
                        .child(text),
                ),
                None => line.child(div().min_w(px(0.0)).text_color(p.fg).child(text)),
            }
        })))
    };
    if !c.notes.is_empty() {
        body = body.child(div().mt(px(16.0)).rounded(px(16.0)).bg(p.surface_secondary).p(px(12.0)).text_sm().text_color(p.fg).child(c.notes.clone()));
    }
    panel("Contacto", None, None, body, p)
}

/// Panel «Sin facturar»: los proyectos del cliente con horas o tareas de precio fijo terminadas que
/// aún no están en ninguna factura, con su importe y «Facturar» (salvo en un espacio sin facturación).
fn unbilled_panel(app: &SchwarckApp, customer_id: &str, p: Palette, cx: &mut Context<SchwarckApp>) -> Option<Div> {
    let w = app.work();
    let rows: Vec<(String, String, f64, f64, usize, String, bool)> = app
        .snapshot
        .projects
        .iter()
        .filter(|pr| pr.customer_id == customer_id)
        .filter_map(|pr| {
            let st = w.project_stats(pr);
            if st.unbilled_minutes <= 0.0 && st.unbilled_tasks.is_empty() {
                return None;
            }
            let invoicing = schwarck_core::spaces::invoicing_allowed(&app.spaces, &schwarck_core::spaces::Spaced::space_id(pr));
            let name = if pr.name.is_empty() { "Sin nombre".to_string() } else { pr.name.clone() };
            Some((pr.id.clone(), name, st.unbilled_minutes, st.unbilled_value, st.unbilled_tasks.len(), st.cur.clone(), invoicing))
        })
        .collect();
    if rows.is_empty() {
        return None;
    }
    let total_min: f64 = rows.iter().map(|r| r.2).sum();
    let body = div().flex().flex_col().children(rows.into_iter().map(|(pid, name, minutes, value, fixed, cur, invoicing)| {
        let (pid_open, pid_bill) = (pid.clone(), pid.clone());
        let mut detail = Vec::new();
        if minutes > 0.0 {
            detail.push(schwarck_core::work::duration_text(minutes));
        }
        match fixed {
            0 => {}
            1 => detail.push("1 tarea de precio fijo".into()),
            n => detail.push(format!("{n} tareas de precio fijo")),
        }
        if !invoicing {
            detail.push("este espacio no factura".into());
        }
        div()
            .id(ElementId::Name(format!("cu-ub-{pid}").into()))
            .flex()
            .items_center()
            .gap(px(12.0))
            .rounded(px(16.0))
            .px(px(8.0))
            .py(px(8.0))
            .cursor_pointer()
            .hover(move |s| s.bg(p.surface_secondary))
            .on_click(cx.listener(move |this, _ev, _w, cx| this.open_project(&pid_open, cx)))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w(px(0.0))
                    .flex_col()
                    .child(div().truncate().text_sm().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(name))
                    .child(div().text_xs().text_color(p.muted).child(detail.join(" · "))),
            )
            .child(div().w(px(112.0)).flex_none().flex().justify_end().text_sm().text_color(p.fg).child(money(value, &cur)))
            .when(invoicing, |row| {
                row.child(
                    hero_button(ElementId::Name(format!("cu-ub-bill-{pid}").into()), "Facturar", BtnVariant::Secondary, p)
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(cx.listener(move |this, _ev, w, cx| this.open_bill_hours(&pid_bill, w, cx))),
                )
            })
    }));
    Some(panel(
        "Sin facturar",
        Some(if total_min > 0.0 {
            format!("{} de trabajo todavía fuera de una factura", schwarck_core::work::duration_text(total_min))
        } else {
            "Tareas de precio fijo terminadas que aún no están en una factura".into()
        }),
        None,
        body,
        p,
    ))
}

/// Panel «Documentos»: del más reciente al más antiguo, cada uno abre el editor.
fn docs_panel(customer_id: &str, docs: &[&DocRecord], p: Palette, cx: &mut Context<SchwarckApp>) -> Div {
    let body: AnyElement = if docs.is_empty() {
        div().text_sm().text_color(p.muted).child("Todavía no tiene documentos.").into_any_element()
    } else {
        div()
            .flex()
            .flex_col()
            .children(docs.iter().map(|d| {
                let did = d.id.clone();
                let (label, tone) = forms::doc_status(&d.computed_status());
                let number = if d.number.is_empty() { "(borrador)" } else { d.number.as_str() };
                div()
                    .id(ElementId::Name(format!("cu-doc-{}", d.id).into()))
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .rounded(px(16.0))
                    .px(px(8.0))
                    .py(px(8.0))
                    .cursor_pointer()
                    .hover(move |s| s.bg(p.surface_secondary))
                    .on_click(cx.listener(move |this, _ev, _w, cx| this.open_doc(&did, cx)))
                    .child(
                        div()
                            .flex()
                            .flex_1()
                            .min_w(px(0.0))
                            .flex_col()
                            .child(div().truncate().text_sm().font_weight(FontWeight::MEDIUM).text_color(p.fg).child(format!("{} {number}", d.type_label())))
                            .child(div().text_xs().text_color(p.muted).child(short_date_es(&d.issue_date))),
                    )
                    .child(soft_chip(label, tone, p).flex_none())
                    .child(div().w(px(112.0)).flex_none().flex().justify_end().text_sm().text_color(p.fg).child(money(d.totals().total, &d.currency)))
            }))
            .into_any_element()
    };
    let (cq, ci) = (customer_id.to_string(), customer_id.to_string());
    let actions = div()
        .flex()
        .flex_none()
        .gap(px(6.0))
        .child(
            hero_button_icon("cu-new-quote", IconName::Plus, "Cotización", BtnVariant::Ghost, p)
                .on_click(cx.listener(move |this, _ev, _w, cx| this.create_doc_for_customer("quote", &cq, cx))),
        )
        .child(
            hero_button_icon("cu-new-inv", IconName::Plus, "Factura", BtnVariant::Secondary, p)
                .on_click(cx.listener(move |this, _ev, _w, cx| this.create_doc_for_customer("invoice", &ci, cx))),
        )
        .into_any_element();
    panel("Documentos", Some(format!("{} en total", docs.len())), Some(actions), body, p)
}

/* ── Acciones ──────────────────────────────────────────────────────────── */

impl SchwarckApp {
    /// `go('#/clientes/<id>')`: la ficha ocupa la sección Clientes.
    pub fn open_customer(&mut self, id: &str, cx: &mut Context<Self>) {
        self.go_section(Section::Clientes, cx);
        self.customer_page = Some(id.to_string());
        cx.notify();
    }

    /// `go('#/clientes')`: vuelve a la lista recién montada (sin búsqueda ni filtros).
    pub fn close_customer_page(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.go_section(Section::Clientes, cx);
        self.in_ventas_search.update(cx, |s, cx| s.set_value("", window, cx));
        cx.notify();
    }

    /// Cabecera ordenable: otra columna empieza ascendente; la misma se invierte.
    pub fn toggle_customers_sort(&mut self, col: &'static str, cx: &mut Context<Self>) {
        self.customers_sort = if self.customers_sort.0 == col { (col, self.customers_sort.1.flip()) } else { (col, SortDir::Asc) };
        cx.notify();
    }

    pub fn toggle_customer_currency(&mut self, code: &str, cx: &mut Context<Self>) {
        if !self.customers_currency_picked.remove(code) {
            self.customers_currency_picked.insert(code.to_string());
        }
        cx.notify();
    }

    /// Copia al portapapeles con un `toast()` neutro.
    pub fn copy_with_toast(&mut self, text: String, msg: String, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        self.push_toast(msg, Tone::Default, cx);
    }

    /// Las filas seleccionadas que se ven, en el orden de la tabla (`selectedRows`).
    fn selected_customer_rows(&self, cx: &Context<Self>) -> Vec<CustomerRow> {
        let q = self.in_ventas_search.read(cx).value().to_string();
        customer_rows(self, &q).into_iter().filter(|r| self.selected_ids.contains(&r.c.id)).collect()
    }

    /// Acción en bloque «Exportar CSV» (`exportCsv` de `Clientes.jsx:126`): `clientes-AAAA-MM-DD.csv` en Descargas.
    pub fn export_customers_csv(&mut self, cx: &mut Context<Self>) {
        let list = self.selected_customer_rows(cx);
        let mut rows: Vec<Vec<String>> = vec![
            ["Nombre", "Empresa", "Correo", "Teléfono", "Identificación fiscal", "Moneda", "Facturado", "Por cobrar", "Proyectos"]
                .into_iter()
                .map(String::from)
                .collect(),
        ];
        for CustomerRow { c, s } in &list {
            rows.push(vec![
                c.name.clone(),
                c.company.clone(),
                c.email.clone(),
                c.phone.clone(),
                c.tax_id.clone(),
                c.currency.clone(),
                js_number(s.billed),
                js_number(s.due),
                s.projects.to_string(),
            ]);
        }
        let dir = schwarck_core::downloads_dir();
        let stem = format!("clientes-{}", forms::local_today());
        // Como el navegador: si ya existe, «clientes-… (1).csv».
        let mut path = dir.join(format!("{stem}.csv"));
        let mut n = 1;
        while path.exists() {
            path = dir.join(format!("{stem} ({n}).csv"));
            n += 1;
        }
        match std::fs::write(&path, csv_text(&rows)) {
            Ok(()) => {
                self.keep_export("export", &path, None, cx);
                self.push_toast(format!("{} en el archivo", list.len()), Tone::Default, cx);
            }
            Err(e) => self.push_toast(format!("No se pudo guardar el archivo: {e}"), Tone::Danger, cx),
        }
    }

    /// Acción en bloque «Copiar correos».
    pub fn copy_customer_mails(&mut self, cx: &mut Context<Self>) {
        let mails: Vec<String> = self.selected_customer_rows(cx).into_iter().map(|r| r.c.email).filter(|m| !m.is_empty()).collect();
        if mails.is_empty() {
            self.push_toast("Ninguno tiene correo", Tone::Default, cx);
        } else {
            let n = mails.len();
            self.copy_with_toast(mails.join(", "), format!("{n} correos copiados"), cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn safe_web_matches_cliente_jsx() {
        assert_eq!(safe_web("empresa.com").as_deref(), Some("https://empresa.com"));
        assert_eq!(safe_web("  //www.empresa.com/x ").as_deref(), Some("https://www.empresa.com/x"));
        assert_eq!(safe_web("HTTP://Empresa.com").as_deref(), Some("HTTP://Empresa.com"));
        assert_eq!(safe_web("mi empresa"), None);
        assert_eq!(safe_web("   "), None);
    }

    #[test]
    fn contact_links_are_cleaned() {
        assert_eq!(mail_href(" ana@x.com?bcc=y&z ").as_deref(), Some("mailto:ana@x.combcc=yz"));
        assert_eq!(mail_href(" \n"), None);
        assert_eq!(tel_href("+58 (412) 000-0001"), "tel:+584120000001");
    }

    #[test]
    fn currencies_keep_first_appearance_order() {
        let c = |cur: &str| Customer { currency: cur.into(), ..Default::default() };
        assert_eq!(customer_currencies(&[c("VES"), c("USD"), c(""), c("VES"), c("EUR")]), vec!["VES", "USD", "EUR"]);
    }
}
