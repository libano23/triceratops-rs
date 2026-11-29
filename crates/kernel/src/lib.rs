//! tri-kernel: exact B-rep solids on the solidcore kernel (feature `solidcore`).
//!
//! Every solidcore type stays inside this crate; the rest of Triceratops sees `Solid`,
//! `KernelError` and plain `glam`/`tri_geom` values.

#[cfg(feature = "solidcore")]
mod blend;
#[cfg(feature = "solidcore")]
mod convert;
#[cfg(feature = "solidcore")]
mod exactify;
#[cfg(feature = "solidcore")]
mod faces;
#[cfg(feature = "solidcore")]
mod freeform;
#[cfg(feature = "solidcore")]
mod pipe;
#[cfg(feature = "solidcore")]
mod screw;
#[cfg(feature = "solidcore")]
mod solid;
#[cfg(feature = "solidcore")]
mod mesh;
#[cfg(feature = "solidcore")]
mod step;

#[cfg(feature = "solidcore")]
pub use solid::{BooleanOp, KernelError, Solid};
#[cfg(feature = "solidcore")]
pub use blend::RoundKind;
#[cfg(feature = "solidcore")]
pub use exactify::exactify;
#[cfg(feature = "solidcore")]
pub use pipe::pipe_solid;
#[cfg(feature = "solidcore")]
pub use screw::{fit_helix, screw_solid, Helix};
#[cfg(feature = "solidcore")]
pub use mesh::export_mesh;
#[cfg(feature = "solidcore")]
pub use step::step_text;
