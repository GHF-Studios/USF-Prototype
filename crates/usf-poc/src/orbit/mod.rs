//! POC integration for orbital classification and model selection.

mod coordinator;
pub(crate) mod evolution;
pub(crate) mod model_selection;

pub(crate) use coordinator::OrbitalCoordinator;
