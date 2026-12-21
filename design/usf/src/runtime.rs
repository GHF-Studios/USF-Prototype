use crate::{definition::DefinitionInventory, phenomenon::PhenomenonId};

/// A request for a content-defined view of the current Universe State.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ObservationContext {
    pub scale: Option<String>,
    pub location: Vec<f64>,
    pub radius: f64,
    pub selected_phenomenon: Option<PhenomenonId>,
    pub field_probes: Vec<FieldProbe>,
}

/// A generic request to evaluate observable computed fields at one location.
///
/// The probe ID is returned with its sample so callers can correlate results
/// with the locations they requested, independent of result ordering. Every
/// observable computed field may return one sample for each probe; results are
/// identified by `(field_id, probe_id)`. IDs must be unique within one
/// `ObservationContext::field_probes` request. Location dimensionality is
/// defined by each field, so one field may accept a probe another rejects.
#[derive(Clone, Debug, PartialEq)]
pub struct FieldProbe {
    pub id: u64,
    pub location: Vec<f64>,
}

#[cfg(test)]
mod tests {
    use super::{ComputedFieldSample, FieldProbe, InspectableValue, ObservationContext};

    #[test]
    fn phenomenon_snapshot_owns_typed_properties_without_field_entries() {
        use super::PhenomenonSnapshot;
        use crate::phenomenon::PhenomenonId;
        use crate::PhenomenonPropertySnapshot;

        let mut properties = vec![
            PhenomenonPropertySnapshot {
                id: "weight".into(),
                value: InspectableValue::Scalar(2.5),
            },
            PhenomenonPropertySnapshot {
                id: "direction".into(),
                value: InspectableValue::Vector(vec![1.0, 2.0]),
            },
        ];
        let snapshot = PhenomenonSnapshot {
            id: PhenomenonId::new(7),
            type_id: Some("actor".into()),
            name: "Example".into(),
            kind: "test".into(),
            parent_id: None,
            properties: properties.clone(),
        };
        properties[0].value = InspectableValue::Scalar(99.0);
        assert_eq!(snapshot.type_id.as_deref(), Some("actor"));
        assert_eq!(snapshot.properties[0].id, "weight");
        assert_eq!(snapshot.properties[0].value, InspectableValue::Scalar(2.5));
        assert_eq!(
            snapshot.properties[1].value,
            InspectableValue::Vector(vec![1.0, 2.0])
        );
        let universe = super::UniverseSnapshot {
            seed: 1,
            update_count: 0,
            status: "Ready".into(),
            scales: vec![],
            fields: vec![],
            semantic_states: vec![],
            phenomena: vec![snapshot.clone()],
            computed_field_samples: vec![],
            trajectories: vec![],
        };
        assert_eq!(universe.phenomena[0], snapshot);
        assert!(universe.fields.is_empty());
        assert!(universe.semantic_states.is_empty());
        let untyped = PhenomenonSnapshot {
            type_id: None,
            properties: vec![],
            ..snapshot
        };
        assert_eq!(untyped.type_id, None);
        assert!(untyped.properties.is_empty());
    }

    #[test]
    fn phenomenon_commands_transport_owned_identifiers_and_typed_values() {
        use super::RuntimeCommand;
        use crate::phenomenon::PhenomenonId;
        use crate::PhenomenonPropertyValue;

        let id = PhenomenonId::new(7);
        let set = RuntimeCommand::SetPhenomenonProperty {
            phenomenon_id: id,
            property_id: "label".into(),
            value: InspectableValue::Text("edited".into()),
        };
        let RuntimeCommand::SetPhenomenonProperty {
            phenomenon_id,
            property_id,
            value,
        } = set
        else {
            panic!("expected a property command");
        };
        assert_eq!(phenomenon_id, id);
        assert_eq!(property_id, "label");
        assert_eq!(value, InspectableValue::Text("edited".into()));

        let mut values = vec![PhenomenonPropertyValue {
            id: "direction".into(),
            value: InspectableValue::Vector(vec![3.0, 4.0]),
        }];
        let create = RuntimeCommand::CreatePhenomenon {
            type_id: "actor".into(),
            properties: values.clone(),
        };
        values.clear();
        let RuntimeCommand::CreatePhenomenon {
            type_id,
            properties,
        } = create
        else {
            panic!("expected a creation command");
        };
        assert_eq!(type_id, "actor");
        assert_eq!(properties.len(), 1);
        assert_eq!(properties[0].id, "direction");
        assert_eq!(
            properties[0].value,
            InspectableValue::Vector(vec![3.0, 4.0])
        );

        let remove = RuntimeCommand::RemovePhenomenon { phenomenon_id: id };
        let RuntimeCommand::RemovePhenomenon { phenomenon_id } = remove else {
            panic!("expected a removal command");
        };
        assert_eq!(phenomenon_id, id);
    }

    #[test]
    fn universe_state_returns_content_allocated_creation_identity() {
        use super::{RuntimeCommand, RuntimeError, UniverseState};
        use crate::phenomenon::PhenomenonId;
        use crate::RuntimeCommandOutcome;

        struct ContentState;
        impl UniverseState for ContentState {
            fn observe(&self, _: &ObservationContext) -> super::UniverseSnapshot {
                unreachable!("this fixture only exercises command outcomes")
            }
            fn apply(
                &mut self,
                command: RuntimeCommand,
            ) -> Result<RuntimeCommandOutcome, RuntimeError> {
                match command {
                    RuntimeCommand::CreatePhenomenon { .. } => Ok(
                        RuntimeCommandOutcome::PhenomenonCreated(PhenomenonId::new(91)),
                    ),
                    _ => Ok(RuntimeCommandOutcome::Applied),
                }
            }
            fn step(&mut self) -> Result<(), RuntimeError> {
                Ok(())
            }
            fn reset(&mut self) {}
        }
        let mut state: Box<dyn UniverseState> = Box::new(ContentState);
        assert_eq!(
            state.apply(RuntimeCommand::CreatePhenomenon {
                type_id: "content-owned-type".into(),
                properties: vec![],
            }),
            Ok(RuntimeCommandOutcome::PhenomenonCreated(PhenomenonId::new(
                91
            )))
        );
        assert_eq!(
            state.apply(RuntimeCommand::RemovePhenomenon {
                phenomenon_id: PhenomenonId::new(91),
            }),
            Ok(RuntimeCommandOutcome::Applied)
        );
    }

    #[test]
    fn computed_samples_support_phenomena_or_field_sources() {
        let direct = ComputedFieldSample {
            field_id: "computed".into(),
            source_field_id: None,
            field_name: "Computed".into(),
            description: "Content evaluation".into(),
            address: "origin".into(),
            location: vec![0.0],
            probe_id: None,
            result: Ok(InspectableValue::Scalar(4.0)),
        };
        let from_field = ComputedFieldSample {
            source_field_id: Some("input".into()),
            ..direct.clone()
        };
        assert_eq!(direct.source_field_id, None);
        assert_eq!(from_field.source_field_id.as_deref(), Some("input"));
        assert_eq!(from_field.result, Ok(InspectableValue::Scalar(4.0)));
    }

    #[test]
    fn observation_context_and_samples_carry_probe_identity_and_outcome() {
        let probe = FieldProbe {
            id: 17,
            location: vec![1.0, 2.0, 3.0],
        };
        let context = ObservationContext {
            field_probes: vec![probe.clone()],
            ..ObservationContext::default()
        };
        let success = ComputedFieldSample {
            field_id: "gravity".into(),
            source_field_id: Some("masses".into()),
            field_name: "Gravity".into(),
            description: "test sample".into(),
            address: "0".into(),
            location: probe.location.clone(),
            probe_id: Some(probe.id),
            result: Ok(InspectableValue::Vector(vec![0.0, -1.0, 0.0])),
        };
        let failure = ComputedFieldSample {
            probe_id: Some(18),
            location: vec![4.0, 5.0, 6.0],
            result: Err("sample is singular".into()),
            ..success.clone()
        };

        assert_eq!(context.field_probes, vec![probe]);
        assert_eq!(success.probe_id, Some(17));
        assert!(matches!(success.result, Ok(InspectableValue::Vector(_))));
        assert_eq!(failure.result, Err("sample is singular".into()));
    }

    #[test]
    fn universe_definition_exposes_its_authored_inventory() {
        use super::{
            RuntimeCommand, RuntimeError, UniverseDefinition, UniverseSnapshot, UniverseState,
        };
        use crate::definition::DefinitionInventory;

        struct Definition;
        struct State;

        impl UniverseDefinition for Definition {
            fn inventory(&self) -> DefinitionInventory {
                DefinitionInventory {
                    phenomenon_types: vec![],
                    fields: vec![],
                    kernels: vec![],
                    classifiers: vec![],
                    semantic_states: vec![],
                }
            }

            fn instantiate(&self, _seed: u64) -> Box<dyn UniverseState> {
                Box::new(State)
            }
        }

        impl UniverseState for State {
            fn observe(&self, _context: &super::ObservationContext) -> UniverseSnapshot {
                unreachable!("inventory access must not instantiate or observe state")
            }

            fn apply(
                &mut self,
                _command: RuntimeCommand,
            ) -> Result<super::RuntimeCommandOutcome, RuntimeError> {
                unreachable!("inventory access must not mutate state")
            }

            fn step(&mut self) -> Result<(), RuntimeError> {
                unreachable!("inventory access must not step state")
            }

            fn reset(&mut self) {
                unreachable!("inventory access must not reset state")
            }
        }

        assert_eq!(
            Definition.inventory(),
            DefinitionInventory {
                phenomenon_types: vec![],
                fields: vec![],
                kernels: vec![],
                classifiers: vec![],
                semantic_states: vec![],
            }
        );
    }

    #[test]
    fn universe_snapshot_owns_actual_and_predicted_trajectory_segments() {
        use super::{TrajectoryKind, TrajectoryPoint, TrajectorySnapshot, UniverseSnapshot};
        use crate::phenomenon::PhenomenonId;

        let actual = TrajectorySnapshot {
            phenomenon_id: PhenomenonId::new(4),
            segment_id: 2,
            model: "softened N-body".into(),
            kind: TrajectoryKind::History,
            points: vec![
                TrajectoryPoint {
                    simulation_time: 1.0,
                    position: vec![0.0, 1.0, 2.0],
                },
                TrajectoryPoint {
                    simulation_time: 2.0,
                    position: vec![1.0, 2.0, 3.0],
                },
            ],
        };
        let predicted = TrajectorySnapshot {
            model: "Kepler two-body".into(),
            kind: TrajectoryKind::Prediction,
            ..actual.clone()
        };
        let snapshot = UniverseSnapshot {
            seed: 1,
            update_count: 2,
            status: "Ready".into(),
            scales: Vec::new(),
            fields: Vec::new(),
            semantic_states: Vec::new(),
            phenomena: Vec::new(),
            computed_field_samples: Vec::new(),
            trajectories: vec![actual.clone(), predicted.clone()],
        };

        assert_eq!(snapshot.trajectories, [actual, predicted]);
        assert_eq!(snapshot.trajectories[0].points[1].simulation_time, 2.0);
        assert_eq!(snapshot.trajectories[0].kind, TrajectoryKind::History);
        assert_eq!(snapshot.trajectories[1].kind, TrajectoryKind::Prediction);
    }
}

/// A definition authored against USF Core can create a live state for a run.
pub trait UniverseDefinition {
    /// Return the explicit content inventory for this definition.
    fn inventory(&self) -> DefinitionInventory;

    fn instantiate(&self, seed: u64) -> Box<dyn UniverseState>;
}

/// Minimal backend-neutral operations available to a runtime host.
pub trait UniverseState {
    /// Return the ordinary center sample and any field samples requested by
    /// `context`. A field should return one response per explicit probe,
    /// including a sample-local error when that probe cannot be evaluated.
    /// Implementations may order results freely; callers correlate them by
    /// `(field_id, probe_id)`. A failed individual sample does not fail the
    /// containing observation.
    fn observe(&self, context: &ObservationContext) -> UniverseSnapshot;
    /// Apply content-defined intent. Content validates types, properties, and
    /// lifecycle rules and allocates identities for newly created Phenomena.
    fn apply(&mut self, command: RuntimeCommand) -> Result<RuntimeCommandOutcome, RuntimeError>;
    fn step(&mut self) -> Result<(), RuntimeError>;
    fn reset(&mut self);
}

/// A state-changing operation available to a runtime host.
///
/// Commands affect the instantiated Universe State. They do not alter its
/// `UniverseDefinition` or the code that will instantiate future runs.
#[derive(Clone, Debug, PartialEq)]
pub enum RuntimeCommand {
    SetPhenomenonProperty {
        phenomenon_id: PhenomenonId,
        property_id: String,
        value: InspectableValue,
    },
    CreatePhenomenon {
        type_id: String,
        properties: Vec<PhenomenonPropertyValue>,
    },
    RemovePhenomenon {
        phenomenon_id: PhenomenonId,
    },
    SetFieldValue {
        field_id: String,
        address: String,
        value: InspectableValue,
    },
    DuplicateSequenceItem {
        field_id: String,
        address: String,
        path: Vec<usize>,
    },
}

/// Content-reported result of a successful runtime command.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RuntimeCommandOutcome {
    Applied,
    PhenomenonCreated(PhenomenonId),
}

/// An owned property value supplied to content when creating a Phenomenon.
/// Core imposes no type or property validity policy.
#[derive(Clone, Debug, PartialEq)]
pub struct PhenomenonPropertyValue {
    pub id: String,
    pub value: InspectableValue,
}

/// An owned observation of one content-defined Phenomenon property.
#[derive(Clone, Debug, PartialEq)]
pub struct PhenomenonPropertySnapshot {
    pub id: String,
    pub value: InspectableValue,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RuntimeError(pub String);

impl std::fmt::Display for RuntimeError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for RuntimeError {}

/// Owned, backend-free projection of a running Universe for generic tools.
#[derive(Clone, Debug, PartialEq)]
pub struct UniverseSnapshot {
    pub seed: u64,
    pub update_count: u64,
    pub status: String,
    pub scales: Vec<String>,
    pub fields: Vec<FieldSnapshot>,
    pub semantic_states: Vec<SemanticStateSnapshot>,
    pub phenomena: Vec<PhenomenonSnapshot>,
    pub computed_field_samples: Vec<ComputedFieldSample>,
    /// Content-provided time-stamped world-space observations. Core does not
    /// generate or persist them, and they imply no physics or display mode.
    pub trajectories: Vec<TrajectorySnapshot>,
}

/// A content-defined semantic value concerning zero or more Phenomena.
/// Subject association is observational and implies no ownership or authority.
#[derive(Clone, Debug, PartialEq)]
pub struct SemanticStateSnapshot {
    /// ID of the authored semantic-state definition describing this value.
    pub definition_id: String,
    pub subject_ids: Vec<PhenomenonId>,
    pub value: InspectableValue,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TrajectoryPoint {
    pub simulation_time: f64,
    pub position: Vec<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TrajectorySnapshot {
    pub phenomenon_id: PhenomenonId,
    /// Content-defined segment identity, stable within this run. Segment IDs
    /// change at reset, discontinuous edits, and model handoffs.
    pub segment_id: u64,
    /// Presentation provenance label for the content-defined producing model.
    pub model: String,
    /// Distinguishes captured history, predicted motion, and idealized geometry.
    pub kind: TrajectoryKind,
    pub points: Vec<TrajectoryPoint>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrajectoryKind {
    History,
    Prediction,
    Geometry,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FieldSnapshot {
    pub id: String,
    pub name: String,
    pub address_type: String,
    pub value_type: String,
    pub entries: Vec<FieldEntrySnapshot>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FieldEntrySnapshot {
    pub address: String,
    pub value: InspectableValue,
}

#[derive(Clone, Debug, PartialEq)]
pub enum InspectableValue {
    Scalar(f64),
    Vector(Vec<f64>),
    Text(String),
    PhenomenonRef(PhenomenonId),
    Record {
        type_name: String,
        fields: Vec<(String, InspectableValue)>,
    },
    Sequence(Vec<InspectableValue>),
    Opaque {
        type_name: String,
        summary: String,
    },
}

/// Content-authored properties, label/classification, and display association for an actor.
/// Parentage here is observational metadata; it does not define generative rules.
#[derive(Clone, Debug, PartialEq)]
pub struct PhenomenonSnapshot {
    pub id: PhenomenonId,
    /// Optional authored type identity; no Core validation is implied.
    pub type_id: Option<String>,
    pub properties: Vec<PhenomenonPropertySnapshot>,
    pub name: String,
    pub kind: String,
    pub parent_id: Option<PhenomenonId>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ComputedFieldSample {
    pub field_id: String,
    /// `None` when content computes directly from Phenomena; `Some(id)` when
    /// the sample originates from an input Field.
    pub source_field_id: Option<String>,
    pub field_name: String,
    pub description: String,
    pub address: String,
    pub location: Vec<f64>,
    /// `None` denotes the context's ordinary center sample; `Some(id)` is a
    /// response to a corresponding `FieldProbe` request. Probe IDs are unique
    /// per request and scoped to this observation; combine with `field_id` to
    /// identify a response.
    pub probe_id: Option<u64>,
    /// A failed sample is local to this point and does not invalidate the
    /// containing Universe snapshot or other successful samples.
    pub result: Result<InspectableValue, String>,
}
