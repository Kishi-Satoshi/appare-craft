//! 採寸値から型紙を製図する、SolidCraft に依存しない純粋な Rust のライブラリ。

pub mod aline;
pub mod apron;
pub mod babyhat;
pub mod babyvest;
pub mod belt;
pub mod bloomers;
pub mod bodice;
pub mod camisole;
pub mod cardigan;
pub mod collar;
pub mod dress;
pub mod dxf;
pub mod emit;
pub mod expr;
pub mod facing;
pub mod flare;
pub mod flatcollar;
pub mod fly;
pub mod french;
pub mod gather;
pub mod geom;
pub mod hat;
pub mod hoodie;
pub mod jogger;
pub mod lapel;
pub mod leggings;
pub mod marker;
pub mod model;
pub mod opencollar;
pub mod outline;
pub mod pants;
pub mod pantsyoke;
pub mod pdf;
pub mod peplum;
pub mod pleat;
pub mod pocket;
pub mod salopette;
pub mod shirtcollar;
pub mod shirtyoke;
pub mod sidepocket;
pub mod sizes;
pub mod skirt;
pub mod sleeve;
pub mod slit;
pub mod smock;
pub mod stai;
pub mod sweat;
pub mod tee;
pub mod tuck;
pub mod tulip;
pub mod twopiece;
pub mod vest;
pub mod wrap;
pub mod yoke;

pub use aline::{ALineOptions, a_line_params, a_line_skirt, max_flare, validate_a_line};
pub use bodice::{
    BodiceMeasurements, bodice_block, bodice_params, validate_bodice, warnings_bodice,
};
pub use collar::{
    CollarOptions, CollarSizes, collar_adjust_secant, collar_adjust_step, collar_params,
    collar_piece, collar_sizes, validate_collar, warnings_collar,
};
pub use emit::{Command, emit, script_json};
pub use expr::Expr;
pub use model::{Curve, Label, ParamDef, Path, Piece, Pt, Role};
pub use pants::{PantsMeasurements, pants, pants_params, validate_pants, warnings_pants};
pub use sizes::SIZES;
pub use skirt::{SkirtMeasurements, params, tight_skirt, validate, warnings};
pub use sleeve::{
    SleeveOptions, SleeveSizes, cap_adjust_secant, cap_adjust_step, sleeve_params, sleeve_piece,
    sleeve_sizes, validate_sleeve,
};
