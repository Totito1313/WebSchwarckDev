//! `schwarck-ui` — Biblioteca completa de diseño HeroUI v3 Schwarck en Rust + GPUI (0 % Chromium).
//!
//! Módulos:
//! - [`icons`]: 88 iconos vectoriales oficiales `@gravity-ui/icons` embebidos (cero emojis).
//! - [`tokens`]: Paletas exactas Claro (`#f1f2f3`) y Oscuro AMOLED (`#000000`) + verificación WCAG 2.1.
//! - [`motion`]: Animaciones GPU 120 FPS (`--ease-out-fluid`, cross-fade, deslizamiento de tabs/switches).
//! - [`buttons`]: Botones HeroUI v3, `SplitButton`, `ButtonGroup`, `ToggleButtonGroup`, `CloseButton`.
//! - [`controls`]: `Switch` exacto (perilla `1.375:1` + iconos interactivos), `Checkbox`, `Radio`, `Slider`,
//!   `NumberStepper`, `Tag`, `ColorSwatch`, `Chip`.
//! - [`tabs`]: `Segment` y `Tabs` con indicador deslizante real medido por `on_children_prepainted`.
//! - [`charts`]: Gráficos vectoriales GPU (`sparkline`, `composed_chart` Bar/Line/Area, `donut_chart`, `progress_circle`).
//! - [`overlays`]: `Dropdown`, `Popover`, `Alert`, `Card`, `BadgeAnchor`, `Accordion`, `Breadcrumbs`,
//!   `Pagination`, `AvatarGroup`, `Skeleton`, `Loader`, `Stepper`, `Timeline`, `Separator`.
//! - [`components`]: `Widget`, `PageHeader`, `KpiGroup`, `TrendChip`, `Kanban`, `Empty`, `ToastBanner`.

pub mod buttons;
pub mod charts;
pub mod components;
pub mod controls;
pub mod datagrid;
pub mod feedback;
pub mod tooltip;
pub mod fields;
pub mod fonts;
pub mod icons;
pub mod motion;
pub mod overlays;
pub mod pickers;
pub mod tabs;
pub mod tokens;

pub use buttons::*;
pub use charts::*;
pub use components::*;
pub use controls::*;
pub use datagrid::*;
pub use feedback::*;
pub use tooltip::*;
pub use fields::*;
pub use fonts::*;
pub use icons::*;
pub use motion::*;
pub use overlays::*;
pub use pickers::*;
pub use tabs::*;
pub use tokens::*;
