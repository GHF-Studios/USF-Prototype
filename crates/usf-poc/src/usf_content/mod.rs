//! Rust module tree for the POC's authored concept units.
//!
//! This source-side module glue includes only typed concept files from the
//! sibling `usf-content/` directory. POC implementation helpers live beside
//! this module under `src/`.

pub mod classifiers;
pub mod fields;
pub mod geometry;
#[path = "../../usf-content/Geometry.content.rs"]
pub mod geometry_content;
#[path = "../../usf-content/Gravity.content.rs"]
pub mod gravity;
#[path = "../../usf-content/Gravity.model.rs"]
pub mod gravity_model;
pub mod kernels;
pub mod phenomena;
pub mod relations;
#[path = "../../usf-content/ScaleDomain.poc.rs"]
pub mod scales;
pub mod scenarios;
pub mod semantic_states;
pub mod universes;
