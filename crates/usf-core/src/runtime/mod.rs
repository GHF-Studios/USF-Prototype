//! Runtime interaction contract for hosted Universe content.

mod snapshot;
mod value;

pub use snapshot::*;
pub use value::{InspectableValue, PhenomenonPropertySnapshot, PhenomenonPropertyValue};

use crate::definition::DefinitionInventory;
use crate::{
    field::FieldId,
    phenomenon::{PhenomenonId, RealizationId, SpatialChartId},
    semantic_state::SemanticStateId,
    UniverseState,
};

/// A request for a content-defined view of the current Universe State.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ObservationContext {
    /// Scale-view scope. `All` is an observation mode, never a scale domain.
    pub scale: ScaleSelection,
    pub location: Vec<f64>,
    pub radius: f64,
    /// Optional camera demand in one scale-local chart. Merely storing this in
    /// an observation context has no effect. Content may process it through
    /// `RuntimeAccess::service_view` to update temporary view residency or to
    /// request content-defined work that creates canonical realizations.
    pub view_demand: Option<ViewDemand>,
    pub selected_phenomenon: Option<PhenomenonId>,
    /// Optional exact local realization selected within that Phenomenon.
    pub selected_realization: Option<RealizationId>,
}

/// Identity needed to interpret an address inside one local Field chart.
/// Fields whose address spaces are global to a scale may ignore this value;
/// Fields with multiple local charts must require it rather than silently
/// mixing equal numeric coordinates from different realizations.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FieldSampleContext {
    pub chart: Option<SpatialChartId>,
}

/// A caller-supplied set of six planes intended to describe a view volume in a
/// local chart. The intended inward-facing convention is that points inside
/// satisfy `normal · point + offset >= 0` for every plane. The anchor identifies
/// the coordinate chart, independently of whether a Phenomenon has a
/// realization in it.
///
/// Frustum planes keep this contract independent of a particular camera or
/// rendering backend while supporting perspective and orthographic views.
#[derive(Clone, Debug, PartialEq)]
pub struct ViewDemand {
    pub chart_anchor: Option<SpatialChartId>,
    /// Scale at which this view stops asking the renderer for finer detail.
    /// This is a presentation request, not a world-generation mandate; content
    /// may use it when deciding which realizations to prepare.
    pub scale_floor: Option<String>,
    pub planes: [[f64; 4]; 6],
}

impl ViewDemand {
    /// Checks that every plane has finite coefficients and a nonzero normal.
    /// This does not prove that the planes are inward-facing, bounded, or form
    /// a nonempty volume; those geometric properties remain the caller's
    /// responsibility.
    pub fn is_valid(&self) -> bool {
        self.planes.iter().all(|plane| {
            plane.iter().all(|value| value.is_finite())
                && plane[..3].iter().any(|component| *component != 0.0)
        })
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum ScaleSelection {
    /// Let the active content choose its normal observation scale.
    #[default]
    Default,
    /// Compose observations from every declared scale domain.
    All,
    /// Observe one exact content-defined scale label.
    Specific(String),
}

impl ScaleSelection {
    pub fn specific(&self) -> Option<&str> {
        match self {
            Self::Specific(scale) => Some(scale),
            Self::Default | Self::All => None,
        }
    }

    pub fn is_all(&self) -> bool {
        matches!(self, Self::All)
    }
}

/// Observation and mutation operations exposed by one authored Universe.
pub trait RuntimeAccess: UniverseState<Error = RuntimeError> {
    /// Descriptions belonging to the exact authored definition that created
    /// this runtime state.
    fn definition_inventory(&self) -> DefinitionInventory;
    /// Return a content-defined projection of the current Universe State.
    fn observe(&self, context: &ObservationContext) -> UniverseSnapshot;
    /// Explicitly process view demand, separately from observing. Content may
    /// update temporary presentation residency and may perform other
    /// content-defined realization work; these are distinct outcomes. This
    /// operation must not advance simulation time. The return value reports
    /// whether the observable state changed.
    fn service_view(&mut self, _context: &ObservationContext) -> Result<bool, RuntimeError> {
        Ok(false)
    }
    /// Sample one declared Field through this runtime exchange's numeric
    /// spatial-coordinate projection. This does not expose every possible
    /// typed `Field::Address`; content/host adapters map supported coordinates
    /// and chart context to concrete addresses. Spatial layouts and the number
    /// of samples belong to the requesting representation, not to the
    /// Universe observation contract.
    fn sample_field(
        &self,
        field_id: &FieldId,
        scale: &str,
        context: FieldSampleContext,
        location: &[f64],
    ) -> Result<Option<InspectableValue>, RuntimeError>;
    /// Sample one Field at a batch of addresses, returning one result per
    /// input address in the same order. Hosts with direct access to the Field
    /// representation can resolve it once for the whole batch; the default
    /// preserves the single-address behavior by forwarding individual samples.
    fn sample_field_batch(
        &self,
        field_id: &FieldId,
        scale: &str,
        context: FieldSampleContext,
        locations: &[&[f64]],
    ) -> Result<Vec<Option<InspectableValue>>, RuntimeError> {
        locations
            .iter()
            .map(|location| self.sample_field(field_id, scale, context, location))
            .collect()
    }
    /// Apply content-defined intent. Content validates types, properties, and
    /// lifecycle rules and allocates identities for newly created Phenomena.
    fn apply(&mut self, command: RuntimeCommand) -> Result<RuntimeCommandOutcome, RuntimeError>;
}

/// A state-changing operation available to a runtime host.
///
/// Commands affect the instantiated Universe State. They do not alter its
/// `UniverseDefinition` or the code that will instantiate future runs.
#[derive(Clone, Debug, PartialEq)]
pub enum RuntimeCommand {
    SetPhenomenonProperty {
        phenomenon_id: PhenomenonId,
        /// Select an exact scale-local realization when the content exposes
        /// more than one realization for a logical Phenomenon.
        realization_id: Option<RealizationId>,
        /// Target one scale-local manifestation of the logical Phenomenon.
        scale: String,
        property_id: String,
        value: InspectableValue,
    },
    /// Ask content to replace one Phenomenon's typed manifestation while
    /// retaining its logical identity. Property/state transfer is content-defined.
    ReplacePhenomenonRepresentation {
        phenomenon_id: PhenomenonId,
        type_id: String,
    },
    CreatePhenomenon {
        type_id: String,
        /// Scale-local destination for the new manifestation.
        scale: String,
        properties: Vec<PhenomenonPropertyValue>,
    },
    RemovePhenomenon {
        phenomenon_id: PhenomenonId,
    },
    /// Request removal of one Field procedure by its own identity. Content
    /// decides whether the procedure can be removed and what linked accepted
    /// state must change with it.
    RemoveFieldContribution {
        field_id: String,
        scale: String,
        procedure_id: String,
    },
    /// Request a content-validated change to one observed semantic-state
    /// instance. This ID targets an instance, not its definition. Subject
    /// identities come from the corresponding snapshot and are validated by
    /// content; they do not imply ownership or transition power.
    SetSemanticStateValue {
        semantic_state_id: SemanticStateId,
        subject: SemanticSubjectSnapshot,
        value: InspectableValue,
    },
}

/// Content-reported result of a successful runtime command.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RuntimeCommandOutcome {
    Applied,
    PhenomenonCreated(PhenomenonId),
    PhenomenonRepresentationChanged(PhenomenonId),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RuntimeError(pub String);

impl std::fmt::Display for RuntimeError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for RuntimeError {}
