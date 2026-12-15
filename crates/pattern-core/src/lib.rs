//! 採寸値から型紙を製図する、SolidCraft に依存しない純粋な Rust のライブラリ。

pub mod expr;
pub mod model;

pub use expr::Expr;
pub use model::{Curve, Label, ParamDef, Path, Piece, Pt, Role};
