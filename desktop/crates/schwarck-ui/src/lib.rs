//! `schwarck-ui` — Biblioteca completa de componentes HeroUI Schwarck en Rust + GPUI (0 % Chromium).
//!
//! Transcripción fiel de `src/ui/theme.css`, `src/ui/kit/`, `src/ui/pro/` y `src/ui/catalog/`:
//! - `tokens`: paleta Claro/Oscuro AMOLED exacta + verificación WCAG de contraste.
//! - `motion`: motor de animaciones GPU a 120 FPS (`AnimationExt`, `ease_out_quint`, transiciones).
//! - `buttons`: todos los tipos de botones HeroUI (`Primary`, `Secondary`, `Tertiary`, `Soft`,
//!   `Outline`, `Ghost`, `Danger`, `DangerSoft`, `IconOnly`, `ButtonGroup`, `ToggleButton`).
//! - `components`: `Widget`, `PageHeader`, `KpiGroup`, `TrendChip`, `ComposedChart`,
//!   `ProgressMeter`, `Kanban`, `Segment`, `TabsBar`, `SwitchField`, `Avatar`, `Chip`, `Empty`, `ToastBanner`.

pub mod buttons;
pub mod components;
pub mod motion;
pub mod tokens;

pub use buttons::*;
pub use components::*;
pub use motion::*;
pub use tokens::*;
