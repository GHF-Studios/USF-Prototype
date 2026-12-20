#[cfg(feature = "runtime")]
mod composition;
pub mod composition_graph;
#[cfg(feature = "runtime")]
pub use composition::{CompiledFieldUse, CompiledInput, CompiledNode};
#[cfg(feature = "runtime")]
pub mod definition;
#[cfg(feature = "runtime")]
pub mod gravity;
#[cfg(feature = "runtime")]
pub mod phenomena;
#[cfg(feature = "runtime")]
pub mod runtime;

#[cfg(feature = "runtime")]
pub fn compiled_composition() -> &'static [CompiledNode] {
    composition::compiled_graph()
}
