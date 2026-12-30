//! Runtime contract implementation for the POC's authored Universe.

pub(crate) mod gravity_relations;
mod poc_universe_state;
pub(crate) mod transition;
pub(crate) mod transition_tick;
pub use poc_universe_state::PocUniverseState;
pub(crate) use poc_universe_state::geometry_runtime;
