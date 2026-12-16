//! Respuesta visual compartida de la interfaz:
//!
//! - [`ripple`] / [`Pressable`]: onda que nace donde se pulsa (Material/HeroUI `ripple`) y se
//!   desvanece. Se añade como último hijo de cualquier `Stateful<Div>` clicable; no ocupa sitio,
//!   no tapa el ratón ni el cursor, y respeta el radio del botón.
//! - [`scroll_shadow`]: `ScrollShadow` de HeroUI. Envuelve un contenedor con scroll y pinta un
//!   degradado del color de fondo en el borde por donde queda contenido oculto. Su intensidad
//!   crece con lo que se ha desplazado, así que no aparece si no hay nada debajo.
//! - [`keep_in_window`]: mueve un popover/menú lo justo para que no se corte en el borde de la
//!   ventana (como `shouldFlip` + `containerPadding` de React Aria), sin cambiar su maqueta.
//!
//! Los tres son elementos GPUI propios: no cambian la maqueta de lo que envuelven (usan el mismo
//! `LayoutId`) y todo lo extra se pinta en `paint`.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{
    AnyElement, App, Bounds, Corners, Div, DispatchPhase, Element, ElementId, GlobalElementId, Hitbox,
    HitboxBehavior, Hsla, InspectorElementId, InteractiveElement, IntoElement, LayoutId, MouseButton,
    MouseDownEvent, ParentElement, Pixels, Point, ScrollEvent, ScrollHandle, Stateful, StatefulInteractiveElement,
    Style, Styled, Window, fill, linear_color_stop, linear_gradient, point, px, size,
};

use crate::motion::ease_out_fluid;
use crate::tokens::Palette;

/* ── Ripple ───────────────────────────────────────────────────────────────── */

/// Duración total de la onda (expansión + desvanecido).
const RIPPLE_MS: u64 = 560;

#[derive(Default)]
struct RippleInner {
    /// Momento y punto (relativo al botón) de la última pulsación.
    press: Option<(Instant, Point<Pixels>)>,
}

#[derive(Clone, Default)]
struct RippleState(Rc<RefCell<RippleInner>>);

/// Capa de onda. Va como hijo (posición absoluta, `inset-0`) del elemento pulsable.
pub struct Ripple {
    color: Hsla,
    radii: Corners<f32>,
}

/// Onda de pulsación con `color` (ya con su opacidad) y el `radius` uniforme de las esquinas del
/// botón (`f32::MAX` para `rounded_full`).
pub fn ripple(color: Hsla, radius: f32) -> Ripple {
    Ripple { color, radii: Corners::all(radius) }
}

/// Onda de pulsación con radios independientes por esquina (ideal para `SegmentEdge::Left`/`Right`
/// en `SplitButton` y `ButtonGroup`, donde el borde interior es recto).
pub fn ripple_corners_ex(color: Hsla, radii: Corners<f32>) -> Ripple {
    Ripple { color, radii }
}

/// Color de onda por defecto sobre superficies neutras.
pub fn ripple_color(p: Palette) -> Hsla {
    p.fg.opacity(if p.dark { 0.16 } else { 0.12 })
}

/// Color de onda sobre un fondo sólido (botón primario, peligro…): usa su color de texto.
pub fn ripple_on(fg: Hsla) -> Hsla {
    fg.opacity(0.24)
}

impl Element for Ripple {
    type RequestLayoutState = ();
    type PrepaintState = Hitbox;

    fn id(&self) -> Option<ElementId> {
        Some(ElementId::Name("sw-ripple".into()))
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        // Absoluto respecto al padre directo (Taffy no necesita `relative`) y a toda su caja.
        let mut style = Style::default();
        style.position = gpui::Position::Absolute;
        style.inset.top = px(0.0).into();
        style.inset.left = px(0.0).into();
        style.inset.right = px(0.0).into();
        style.inset.bottom = px(0.0).into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _rl: &mut (),
        window: &mut Window,
        _cx: &mut App,
    ) -> Hitbox {
        // `Normal`: no bloquea el hover, el clic ni el cursor del botón que hay debajo.
        window.insert_hitbox(bounds, HitboxBehavior::Normal)
    }

    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _rl: &mut (),
        hitbox: &mut Hitbox,
        window: &mut Window,
        _cx: &mut App,
    ) {
        let Some(id) = id else { return };
        let state = window.with_element_state::<RippleState, _>(id, |st, _| {
            let st = st.unwrap_or_default();
            (st.clone(), st)
        });

        {
            let hb = hitbox.clone();
            let st = state.clone();
            window.on_mouse_event(move |ev: &MouseDownEvent, phase, window, _cx| {
                if phase == DispatchPhase::Bubble && ev.button == MouseButton::Left && hb.is_hovered(window) {
                    st.0.borrow_mut().press = Some((Instant::now(), ev.position - hb.bounds.origin));
                    window.refresh();
                }
            });
        }

        let press = state.0.borrow().press;
        let Some((start, origin)) = press else { return };
        let elapsed = start.elapsed();
        let total = Duration::from_millis(RIPPLE_MS);
        if elapsed >= total {
            state.0.borrow_mut().press = None;
            return;
        }
        let t = elapsed.as_secs_f32() / total.as_secs_f32();
        let grow = ease_out_fluid((t / 0.6).min(1.0));
        let alpha = if t < 0.35 { 1.0 } else { 1.0 - ((t - 0.35) / 0.65) };

        let w = f32::from(bounds.size.width);
        let h = f32::from(bounds.size.height);
        let ox = f32::from(origin.x).clamp(0.0, w);
        let oy = f32::from(origin.y).clamp(0.0, h);
        let far = [(0.0, 0.0), (w, 0.0), (0.0, h), (w, h)]
            .iter()
            .map(|(x, y)| ((x - ox).powi(2) + (y - oy).powi(2)).sqrt())
            .fold(0.0f32, f32::max);
        let r = (far * grow).max(4.0);

        let quad_bounds = ripple_quad(w, h, ox, oy, r);
        let corners = ripple_corners(w, h, quad_bounds, r, self.radii);
        let b = Bounds::new(
            point(bounds.origin.x + px(quad_bounds.0), bounds.origin.y + px(quad_bounds.1)),
            size(px(quad_bounds.2), px(quad_bounds.3)),
        );
        let color = self.color.opacity(self.color.a * alpha.clamp(0.0, 1.0));
        window.paint_quad(fill(b, color).corner_radii(corners));
        window.request_animation_frame();
    }
}

/// Caja (x, y, ancho, alto) del círculo de la onda recortada a la del botón.
fn ripple_quad(w: f32, h: f32, ox: f32, oy: f32, r: f32) -> (f32, f32, f32, f32) {
    let x0 = (ox - r).max(0.0);
    let y0 = (oy - r).max(0.0);
    let x1 = (ox + r).min(w);
    let y1 = (oy + r).min(h);
    (x0, y0, (x1 - x0).max(0.0), (y1 - y0).max(0.0))
}

/// Esquinas de la onda: donde toca una esquina del botón usa el radio propio de esa esquina; en el
/// resto, el del círculo (sin pasar de la mitad del lado más corto).
fn ripple_corners(w: f32, h: f32, q: (f32, f32, f32, f32), r: f32, btn_radii: Corners<f32>) -> Corners<Pixels> {
    let (x0, y0, qw, qh) = q;
    let x1 = x0 + qw;
    let y1 = y0 + qh;
    let half = (qw.min(qh)) / 2.0;
    let max_btn = w.min(h) / 2.0;
    let eps = 0.5;
    let pick = |at_x: bool, at_y: bool, corner_r: f32| {
        let btn = corner_r.min(max_btn);
        px(if at_x && at_y { btn.min(half) } else { r.min(half) })
    };
    Corners {
        top_left: pick(x0 <= eps, y0 <= eps, btn_radii.top_left),
        top_right: pick(x1 >= w - eps, y0 <= eps, btn_radii.top_right),
        bottom_left: pick(x0 <= eps, y1 >= h - eps, btn_radii.bottom_left),
        bottom_right: pick(x1 >= w - eps, y1 >= h - eps, btn_radii.bottom_right),
    }
}

/// Comportamiento pulsable común: cursor de mano, una leve bajada al pulsar y la onda.
pub trait Pressable: Sized {
    /// Onda con `color` y esquinas uniformes de `radius`. No toca el fondo ni el hover del elemento.
    fn ripple(self, color: Hsla, radius: f32) -> Self;
    /// Onda con `color` y radios independientes por esquina.
    fn ripple_corners(self, color: Hsla, radii: Corners<f32>) -> Self;
    /// Onda neutra + cursor + respuesta al pulsar. Si `hover_bg` es `Some`, añade también el fondo
    /// de hover (para elementos que no tenían ninguno).
    fn pressable(self, hover_bg: Option<Hsla>, radius: f32, p: Palette) -> Self;
}

impl Pressable for Stateful<Div> {
    fn ripple(self, color: Hsla, radius: f32) -> Self {
        self.child(ripple(color, radius))
    }

    fn ripple_corners(self, color: Hsla, radii: Corners<f32>) -> Self {
        self.child(ripple_corners_ex(color, radii))
    }

    fn pressable(self, hover_bg: Option<Hsla>, radius: f32, p: Palette) -> Self {
        let mut el = self.cursor_pointer().active(|s| s.opacity(0.9));
        if let Some(bg) = hover_bg {
            el = el.hover(move |s| s.bg(bg));
        }
        el.child(ripple(ripple_color(p), radius))
    }
}

/* ── ScrollShadow ─────────────────────────────────────────────────────────── */

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScrollAxis {
    Vertical,
    Horizontal,
}

/// Envoltura con sombra de desplazamiento. Ver [`scroll_shadow`].
pub struct ScrollShadow {
    id: ElementId,
    scroll: Option<Stateful<Div>>,
    child: Option<AnyElement>,
    handle: Option<ScrollHandle>,
    axis: ScrollAxis,
    fade: Hsla,
    depth: f32,
    radius: f32,
    wheel_to_horizontal: bool,
}

/// Envuelve un contenedor con `overflow_*_scroll()` y pinta un degradado de `fade` (el color del
/// fondo que hay detrás) en los bordes con contenido oculto. `id` debe ser único entre sus hermanos.
///
/// También reparte la rueda: GPUI la entrega a todas las cajas que hay bajo el ratón y convierte la
/// vertical en lateral dentro de las horizontales, así que se movían dos a la vez. Aquí cada caja
/// solo responde a su eje ([`keeps_wheel`]) y, mientras se mueve, la página de detrás se queda quieta.
pub fn scroll_shadow(id: impl Into<ElementId>, scroll: Stateful<Div>, axis: ScrollAxis, fade: Hsla) -> ScrollShadow {
    ScrollShadow {
        id: id.into(),
        scroll: Some(scroll.restrict_scroll_to_axis()),
        child: None,
        handle: None,
        axis,
        fade,
        depth: if axis == ScrollAxis::Vertical { 20.0 } else { 28.0 },
        radius: 0.0,
        wheel_to_horizontal: false,
    }
}

impl ScrollShadow {
    /// Usa un `ScrollHandle` que ya existe (p. ej. el del scroll principal), en vez de uno propio.
    pub fn handle(mut self, handle: &ScrollHandle) -> Self {
        self.handle = Some(handle.clone());
        self
    }

    /// Alto (o ancho) del degradado.
    pub fn depth(mut self, px_: f32) -> Self {
        self.depth = px_;
        self
    }

    /// Radio de las esquinas del contenedor, para que el degradado no se salga de ellas.
    pub fn rounded(mut self, px_: f32) -> Self {
        self.radius = px_;
        self
    }

    /// En una tira horizontal (p. ej. pestañas desplazables), convierte la rueda vertical del ratón
    /// en desplazamiento horizontal y bloquea el scroll vertical de la página de detrás mientras el
    /// puntero esté encima.
    pub fn wheel_to_horizontal(mut self, yes: bool) -> Self {
        self.wheel_to_horizontal = yes;
        self
    }
}

impl Element for ScrollShadow {
    type RequestLayoutState = ScrollHandle;
    type PrepaintState = Hitbox;

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ScrollHandle) {
        let handle = match (&self.handle, id) {
            (Some(h), _) => h.clone(),
            (None, Some(id)) => window.with_element_state::<ScrollHandle, _>(id, |h, _| {
                let h = h.unwrap_or_default();
                (h.clone(), h)
            }),
            (None, None) => ScrollHandle::new(),
        };
        let scroll = self.scroll.take().expect("ScrollShadow sin contenido");
        let scroll = if self.handle.is_some() { scroll } else { scroll.track_scroll(&handle) };
        let mut child = scroll.into_any_element();
        let layout = child.request_layout(window, cx);
        self.child = Some(child);
        (layout, handle)
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _handle: &mut ScrollHandle,
        window: &mut Window,
        cx: &mut App,
    ) -> Hitbox {
        let hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);
        if let Some(child) = self.child.as_mut() {
            child.prepaint(window, cx);
        }
        hitbox
    }

    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        handle: &mut ScrollHandle,
        hitbox: &mut Hitbox,
        window: &mut Window,
        cx: &mut App,
    ) {
        let off = handle.offset();
        let max = handle.max_offset();
        let (scrolled, total) = match self.axis {
            ScrollAxis::Vertical => (-f32::from(off.y), f32::from(max.y)),
            ScrollAxis::Horizontal => (-f32::from(off.x), f32::from(max.x)),
        };
        // Se registra antes de pintar lo de dentro: en la fase de burbuja corre después de ello y
        // antes que la página, que es a quien hay que parar.
        if total > 0.5
            && let Some(id) = id
        {
            let last = window.with_element_state::<WheelLatch, _>(id, |l, _| {
                let l = l.unwrap_or_default();
                (l.clone(), l)
            });
            let (hitbox, axis, wheel_h, scroll_handle) = (hitbox.clone(), self.axis, self.wheel_to_horizontal, handle.clone());
            window.on_mouse_event(move |ev: &ScrollEvent, phase, window, cx| {
                if phase != DispatchPhase::Bubble || !hitbox.should_handle_scroll(window) {
                    return;
                }
                let delta = ev.delta.pixel_delta(window.line_height());
                let dx: f32 = delta.x.into();
                let dy: f32 = delta.y.into();
                if axis == ScrollAxis::Horizontal && wheel_h {
                    let cur = scroll_handle.offset();
                    let live_total: f32 = scroll_handle.max_offset().x.into();
                    if let Some(next_x) = horizontal_wheel_next_x(f32::from(cur.x), dx, dy, live_total) {
                        scroll_handle.set_offset(point(px(next_x), cur.y));
                        window.refresh();
                    }
                    // Mientras el ratón esté sobre una barra horizontal desplazable, la rueda nunca
                    // mueve la página vertical que hay detrás.
                    last.0.set(Some(Instant::now()));
                    cx.stop_propagation();
                    return;
                }
                if keeps_wheel(axis, dx, dy, scrolled, total, last.0.get().map(|t| t.elapsed())) {
                    last.0.set(Some(Instant::now()));
                    cx.stop_propagation();
                }
            });
        }
        if let Some(child) = self.child.as_mut() {
            child.paint(window, cx);
        }
        if total <= 0.5 {
            return;
        }
        let (start_a, end_a) = shadow_strengths(scrolled, total, self.depth);
        let d = px(self.depth);
        let r = px(self.radius);
        let clear = self.fade.opacity(0.0);
        let mut edge = |b: Bounds<Pixels>, angle: f32, a: f32, corners: Corners<Pixels>| {
            if a > 0.01 {
                let bg = linear_gradient(angle, linear_color_stop(self.fade.opacity(self.fade.a * a), 0.0), linear_color_stop(clear, 1.0));
                window.paint_quad(fill(b, bg).corner_radii(corners));
            }
        };
        let zero = px(0.0);
        match self.axis {
            ScrollAxis::Vertical => {
                let h = d.min(bounds.size.height / 2.0);
                let top = Bounds::new(bounds.origin, size(bounds.size.width, h));
                let bottom = Bounds::new(point(bounds.origin.x, bounds.bottom() - h), size(bounds.size.width, h));
                edge(top, 180.0, start_a, Corners { top_left: r, top_right: r, bottom_left: zero, bottom_right: zero });
                edge(bottom, 0.0, end_a, Corners { top_left: zero, top_right: zero, bottom_left: r, bottom_right: r });
            }
            ScrollAxis::Horizontal => {
                let w = d.min(bounds.size.width / 2.0);
                let left = Bounds::new(bounds.origin, size(w, bounds.size.height));
                let right = Bounds::new(point(bounds.right() - w, bounds.origin.y), size(w, bounds.size.height));
                edge(left, 90.0, start_a, Corners { top_left: r, top_right: zero, bottom_left: r, bottom_right: zero });
                edge(right, 270.0, end_a, Corners { top_left: zero, top_right: r, bottom_left: zero, bottom_right: r });
            }
        }
    }
}

/// Cuándo se movió por última vez una caja con la rueda.
#[derive(Clone, Default)]
struct WheelLatch(Rc<Cell<Option<Instant>>>);

/// Mientras la rueda no pare este tiempo, sigue siendo de la caja donde empezó.
pub const WHEEL_LATCH: Duration = Duration::from_millis(350);

/// Si la rueda (`dx`, `dy`) se queda en una caja de `axis` que lleva `scrolled` de `total`: cuando
/// va en su eje y aún puede moverse hacia ahí, o cuando acaba de llegar al final sin parar la rueda
/// (`since_last`), para que la página no salte de golpe. Tras una pausa, la página vuelve a moverse.
pub fn keeps_wheel(axis: ScrollAxis, dx: f32, dy: f32, scrolled: f32, total: f32, since_last: Option<Duration>) -> bool {
    let (along, across) = match axis {
        ScrollAxis::Vertical => (dy, dx),
        ScrollAxis::Horizontal => (dx, dy),
    };
    if total <= 0.5 || along.abs() < 0.01 || along.abs() < across.abs() {
        return false;
    }
    let moves = if along < 0.0 { scrolled < total - 0.5 } else { scrolled > 0.5 };
    moves || since_last.is_some_and(|t| t < WHEEL_LATCH)
}

/// Convierte un giro vertical de rueda (`dy`) en la nueva posición `x` de una barra horizontal
/// (`-total..=0`). Devuelve `None` si el gesto ya era horizontal (`dx`) o no hay desplazamiento.
pub fn horizontal_wheel_next_x(cur_x: f32, dx: f32, dy: f32, total: f32) -> Option<f32> {
    if total <= 0.5 || dy.abs() < 0.01 || dy.abs() <= dx.abs() {
        return None;
    }
    Some((cur_x + dy).clamp(-total, 0.0))
}

/// Intensidad (0‒1) de la sombra del inicio y del final según lo desplazado: sube a lo largo de
/// `depth` píxeles para que entre suave y no parpadee al llegar a un extremo.
pub fn shadow_strengths(scrolled: f32, total: f32, depth: f32) -> (f32, f32) {
    if total <= 0.5 {
        return (0.0, 0.0);
    }
    let depth = depth.max(1.0);
    let start = (scrolled / depth).clamp(0.0, 1.0);
    let end = ((total - scrolled) / depth).clamp(0.0, 1.0);
    (start, end)
}

/* ── KeepInWindow ─────────────────────────────────────────────────────────── */

/// Margen mínimo entre un popover y el borde de la ventana.
pub const WINDOW_MARGIN: f32 = 8.0;

/// Ver [`keep_in_window`].
pub struct KeepInWindow {
    child: Option<AnyElement>,
    margin: f32,
}

/// Desplaza `child` (un popover, menú o tarjeta flotante) lo justo para que quede entero dentro de
/// la ventana con [`WINDOW_MARGIN`]. Si es más grande que la ventana, prima su esquina superior
/// izquierda. Mantiene su maqueta: solo cambia dónde se pinta.
pub fn keep_in_window(child: impl IntoElement) -> KeepInWindow {
    KeepInWindow { child: Some(child.into_any_element()), margin: WINDOW_MARGIN }
}

/// Cuánto mover una caja (`start`, `len`) para que quepa en `[0, view]` con `margin`.
pub fn fit_shift(start: f32, len: f32, view: f32, margin: f32) -> f32 {
    let lo = margin;
    let hi = view - margin;
    if len >= hi - lo {
        return lo - start;
    }
    if start < lo {
        lo - start
    } else if start + len > hi {
        hi - (start + len)
    } else {
        0.0
    }
}

impl Element for KeepInWindow {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let layout = self.child.as_mut().expect("KeepInWindow sin contenido").request_layout(window, cx);
        (layout, ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _rl: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let view = window.viewport_size();
        let dx = fit_shift(f32::from(bounds.origin.x), f32::from(bounds.size.width), f32::from(view.width), self.margin);
        let dy = fit_shift(f32::from(bounds.origin.y), f32::from(bounds.size.height), f32::from(view.height), self.margin);
        if let Some(child) = self.child.as_mut() {
            window.with_element_offset(point(px(dx), px(dy)), |window| {
                child.prepaint(window, cx);
            });
        }
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _rl: &mut (),
        _pp: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Some(child) = self.child.as_mut() {
            child.paint(window, cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_wheel_moves_only_one_box() {
        use ScrollAxis::{Horizontal as H, Vertical as V};
        let (now, old) = (Some(Duration::from_millis(20)), Some(Duration::from_secs(2)));
        // La lista se mueve hacia abajo mientras le queda.
        assert!(keeps_wheel(V, 0.0, -60.0, 0.0, 200.0, None));
        // Al llegar al final sin parar la rueda, la página no salta; tras una pausa, sí se mueve.
        assert!(keeps_wheel(V, 0.0, -60.0, 200.0, 200.0, now));
        assert!(!keeps_wheel(V, 0.0, -60.0, 200.0, 200.0, old));
        assert!(!keeps_wheel(V, 0.0, 60.0, 0.0, 200.0, None));
        // Sin nada que deslizar, la rueda es de la página.
        assert!(!keeps_wheel(V, 0.0, -60.0, 0.0, 0.0, now));
        // Un tablero no se queda con la rueda vertical, solo con la lateral.
        assert!(!keeps_wheel(H, 0.0, -60.0, 0.0, 900.0, now));
        assert!(keeps_wheel(H, -60.0, 0.0, 0.0, 900.0, None));
    }

    #[test]
    fn horizontal_wheel_maps_vertical_delta_clamped() {
        // Rueda hacia abajo (dy < 0) avanza a la derecha (x más negativo).
        assert_eq!(horizontal_wheel_next_x(0.0, 0.0, -60.0, 240.0), Some(-60.0));
        // No pasa del final ni del inicio.
        assert_eq!(horizontal_wheel_next_x(-220.0, 0.0, -60.0, 240.0), Some(-240.0));
        assert_eq!(horizontal_wheel_next_x(-20.0, 0.0, 60.0, 240.0), Some(0.0));
        // Si ya es gesto horizontal o no hay overflow, devuelve None.
        assert_eq!(horizontal_wheel_next_x(0.0, -60.0, 0.0, 240.0), None);
        assert_eq!(horizontal_wheel_next_x(0.0, 0.0, -60.0, 0.0), None);
    }

    #[test]
    fn fit_shift_keeps_box_inside() {
        assert_eq!(fit_shift(100.0, 200.0, 1000.0, 8.0), 0.0);
        assert_eq!(fit_shift(900.0, 200.0, 1000.0, 8.0), -108.0);
        assert_eq!(fit_shift(-20.0, 200.0, 1000.0, 8.0), 28.0);
        // Más grande que la ventana: prima el inicio.
        assert_eq!(fit_shift(50.0, 2000.0, 1000.0, 8.0), -42.0);
    }

    #[test]
    fn shadows_follow_scroll() {
        assert_eq!(shadow_strengths(0.0, 0.0, 20.0), (0.0, 0.0));
        assert_eq!(shadow_strengths(0.0, 300.0, 20.0), (0.0, 1.0));
        assert_eq!(shadow_strengths(300.0, 300.0, 20.0), (1.0, 0.0));
        assert_eq!(shadow_strengths(10.0, 300.0, 20.0), (0.5, 1.0));
    }

    #[test]
    fn ripple_corners_follow_button() {
        // Onda que ya cubre todo un botón píldora de 100×32: esquinas = radio del botón (16).
        let q = ripple_quad(100.0, 32.0, 50.0, 16.0, 200.0);
        assert_eq!(q, (0.0, 0.0, 100.0, 32.0));
        let c = ripple_corners(100.0, 32.0, q, 200.0, Corners::all(f32::MAX));
        assert_eq!(c.top_left, px(16.0));
        assert_eq!(c.top_right, px(16.0));
        // Segmento derecho de un SplitButton: borde izquierdo recto (0) y derecho píldora (16).
        let right = ripple_corners(
            32.0,
            32.0,
            ripple_quad(32.0, 32.0, 16.0, 16.0, 80.0),
            80.0,
            Corners { top_left: 0.0, top_right: 16.0, bottom_right: 16.0, bottom_left: 0.0 },
        );
        assert_eq!((right.top_left, right.top_right, right.bottom_right, right.bottom_left), (px(0.0), px(16.0), px(16.0), px(0.0)));
        // Onda pequeña en el centro: círculo.
        let q = ripple_quad(100.0, 32.0, 50.0, 16.0, 6.0);
        let c = ripple_corners(100.0, 32.0, q, 6.0, Corners::all(f32::MAX));
        assert_eq!(c.top_left, px(6.0));
    }
}
