mod composition;
pub use composition::{CompiledFieldUse, CompiledInput, CompiledNode};
pub mod definition;
pub mod gravity;
pub mod phenomena;
pub mod runtime;

pub fn compiled_composition() -> &'static [CompiledNode] {
    composition::compiled_graph()
}
