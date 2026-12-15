//! 採寸値から型紙を製図する、SolidCraft に依存しない純粋な Rust のライブラリ。

pub mod dxf;
pub mod emit;
pub mod expr;
pub mod model;
pub mod pdf;
pub mod sizes;
pub mod skirt;

pub use emit::{Command, emit, script_json};
pub use expr::Expr;
pub use model::{Curve, Label, ParamDef, Path, Piece, Pt, Role};
pub use sizes::SIZES;
pub use skirt::{SkirtMeasurements, params, tight_skirt, validate, warnings};
