//! One authored Universe with distinct logical Phenomena and scale-local models.
#![forbid(unsafe_code)]

pub mod geometry;
mod materialization;
pub mod model;
mod plugins;
mod runtime;
pub mod usf_content;

pub use plugins::PocPlugins;
pub use runtime::{ModelView, PocCommand, PocUniverseState, PocView};
pub use usf_content::PocUniverseDefinition;
