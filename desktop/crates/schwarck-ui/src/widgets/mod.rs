//! Motor único de widgets (`WidgetBoard`, `WidgetFrame`, `WidgetSpec`, `WidgetSize`, `Density`)
//! de `schwarck-ui` (Fase 5 de `PLAN_UX_COMPONENTES.md`).

pub mod board;
pub mod density;
pub mod fill_rows;
pub mod placement;
pub mod widget_frame;

pub use board::*;
pub use density::*;
pub use fill_rows::*;
pub use placement::*;
pub use widget_frame::*;
