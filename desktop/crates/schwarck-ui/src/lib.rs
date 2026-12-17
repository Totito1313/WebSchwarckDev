//! `schwarck-ui` — Biblioteca completa de diseño HeroUI v3 Schwarck en Rust + GPUI (0 % Chromium).
//!
//! Arquitectura por capas (`desktop/PLAN_UX_COMPONENTES.md`):
//! - [`tokens`]: `Palette`, `AppTheme`, `Tone`, `Space`, `Radius`, `TextStyle`, `ControlSize`, `UiTokenExt`.
//! - [`actions`]: `SplitButton`, `MenuButton`, `CopyButton` (y [`buttons`] base).
//! - [`inputs`]: `SearchField`, `Stepper`, `Segmented`, `Tabs`.
//! - [`display`]: `Card`, `Stat`, `StatusPill`.
//! - [`layout`]: `PageHeader`, `Toolbar`, `ListView`, `Kanban`, `ScrollArea`.
//! - [`overlays`]: `Menu` + `MenuState`, `Toast`, `Alert`, `Breadcrumbs`, `Pagination`, `Timeline`.
//! - [`widgets`]: `WidgetBoard`, `WidgetFrame`, `WidgetSpec`, `WidgetSize`, `Density`.
//! - [`icons`], [`motion`], [`controls`], [`tabs`], [`charts`], [`datagrid`], [`feedback`],
//!   [`tooltip`], [`fields`], [`fonts`], [`pickers`], [`components`].

pub mod actions;
pub mod buttons;
pub mod charts;
pub mod components;
pub mod controls;
pub mod datagrid;
pub mod display;
pub mod feedback;
pub mod fields;
pub mod fonts;
pub mod icons;
pub mod inputs;
pub mod layout;
pub mod motion;
pub mod overlays;
pub mod pages_ui;
pub mod pickers;
pub mod studio;
pub mod tabs;
pub mod tokens;
pub mod tooltip;
pub mod widgets;
pub mod work_ui;

pub use actions::*;
pub use buttons::*;
pub use charts::*;
pub use components::*;
pub use controls::*;
pub use datagrid::*;
pub use display::*;
pub use feedback::*;
pub use fields::*;
pub use fonts::*;
pub use icons::*;
pub use inputs::*;
pub use layout::*;
pub use motion::*;
pub use overlays::*;
pub use pages_ui::*;
pub use pickers::*;
pub use studio::*;
pub use tabs::*;
pub use tokens::*;
pub use tooltip::*;
pub use widgets::*;
pub use work_ui::*;
