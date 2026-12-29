//! Runtime contract implementation for the POC's authored Universe.

mod cube_universe_state;
mod poc_universe_state;
pub(crate) mod scale_relations;
pub(crate) mod transition;
pub(crate) mod transition_tick;
pub use cube_universe_state::CubeUniverseState;
pub use poc_universe_state::PocUniverseState;
