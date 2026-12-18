//! A small executable research surface for the Universal Simulation Framework.
//!
//! Bevy provides private execution machinery here; callers use USF concepts
//! such as fields, scales, kernels, universes, and runtime updates.

mod field;
mod kernel;
mod runtime;
mod universe;

pub use field::{FieldError, FieldKey, FieldStore, Scale};
pub use kernel::{Kernel, KernelContext};
pub use runtime::UsfRuntime;
pub use universe::{Universe, UniverseDefinition, UniverseSeed};
