//! USF domain contracts and their ECS manifestations.
//!
//! The contracts themselves come from `usf-core`; this module adds only the
//! pieces that are specific to representing those contracts in ECS storage.

mod field;
mod phenomenon;
mod semantic_state;
mod universe;

pub use field::FieldRepresentation;
pub use phenomenon::{Phenomenon, PhenomenonKind};
pub use semantic_state::AcceptedSemanticState;
pub use universe::UniverseComposition;

pub use usf_core::{
    Classifier, Field, FieldId, FieldInstance, FieldRead, Kernel, PhenomenonId, SemanticState,
    SemanticStateId, UniverseDefinition, UniverseState,
};

/// Core contracts and ECS-facing semantic manifestations used by USF content.
pub mod prelude {
    pub use super::{
        AcceptedSemanticState, Classifier, Field, FieldId, FieldInstance, FieldRead,
        FieldRepresentation, Kernel, Phenomenon, PhenomenonId, PhenomenonKind, SemanticState,
        SemanticStateId, UniverseComposition, UniverseDefinition, UniverseState,
    };
}
