#[path = "generation/chart.rs"]
mod chart;
#[path = "generation/index.rs"]
mod index;
#[path = "generation/presentation.rs"]
mod presentation;
#[path = "generation/realization.rs"]
mod realization;
#[path = "generation/schedule.rs"]
mod schedule;
#[path = "generation/service.rs"]
mod service;
#[path = "generation/state.rs"]
mod state;

pub(super) use schedule::register_generation_schedule;
pub(crate) use service::service_view;
pub(super) use state::{CubeGenerationState, CubePresentationState};
