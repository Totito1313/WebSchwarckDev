//! Capas flotantes, menús unificados y avisos HeroUI v3 de `schwarck-ui`:
//! - [`menu`]: `Menu` + `MenuState` (estado único para todos los menús de la app).
//! - [`toast`]: `Toast` con pista de progreso dentro de la tarjeta y estilo HeroUI v3.
//! - [`legacy`]: piezas previas retrocompatibles (`hero_card`, `popover_surface`, `dropdown_item`,
//!   `hero_alert`, `breadcrumbs`, `pagination_bar`, `pro_timeline`, etc.).

pub mod legacy;
pub mod menu;
pub mod toast;

pub use legacy::*;
pub use menu::*;
pub use toast::*;
