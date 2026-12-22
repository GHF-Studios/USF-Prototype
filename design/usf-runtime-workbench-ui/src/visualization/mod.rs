//! Workbench-only presentation data. Source identity and values stay in their
//! source domains; projection and drawing belong to representation consumers.
pub mod providers;
pub mod representations;

use usf::{phenomenon::PhenomenonId, SemanticStateId};
use usf_runtime_api::{InspectableValue, PhenomenonSnapshot, TrajectoryKind, TrajectorySnapshot};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DatasetKind {
    CoordinateFrame,
    StoredValues,
    WorldPoints,
    WorldVectors,
    WorldScalars,
    Trajectories,
    OrbitalSemantics,
    Phenomena,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SourceIdentity {
    PhenomenonProperty {
        phenomenon_id: PhenomenonId,
        property_id: String,
    },
    StoredField {
        field_id: String,
        address: String,
    },
    ComputedSample {
        field_id: String,
        // None means content sampled directly from Phenomena.
        source_field_id: Option<String>,
        address: String,
        probe_id: Option<u64>,
    },
    Trajectory {
        phenomenon_id: PhenomenonId,
        segment_id: u64,
        kind: TrajectoryKind,
    },
    OrbitalSemantics {
        semantic_state_id: SemanticStateId,
        definition_id: String,
        subject_ids: Vec<PhenomenonId>,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct StoredValue {
    pub source: SourceIdentity,
    pub value: InspectableValue,
}

#[derive(Clone, Debug, PartialEq)]
pub struct WorldPoint {
    pub source: SourceIdentity,
    pub phenomenon_id: Option<PhenomenonId>,
    pub position: [f64; 3],
    pub label: String,
    pub weight: Option<f64>,
}

/// Errors remain sample-local and retain their probe/source identity.
#[derive(Clone, Debug, PartialEq)]
pub struct WorldSample<T> {
    pub source: SourceIdentity,
    pub phenomenon_id: Option<PhenomenonId>,
    pub position: [f64; 3],
    pub value: Result<T, String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Trajectory {
    pub source: SourceIdentity,
    pub snapshot: TrajectorySnapshot,
}

#[derive(Clone, Debug, PartialEq)]
pub struct OrbitalElements {
    pub semi_major_axis: f64,
    pub eccentricity: f64,
    pub inclination: f64,
    pub longitude_ascending_node: f64,
    pub argument_periapsis: f64,
    pub mean_anomaly: f64,
}

/// Adapter over the POC's content-defined semantic state observation.
/// Angles are retained in source radians; other POC values have no assigned units.
#[derive(Clone, Debug, PartialEq)]
pub struct OrbitalSemantics {
    pub source: SourceIdentity,
    pub active_model: String,
    pub pair: Vec<PhenomenonId>,
    pub barycenter: [f64; 3],
    pub barycenter_velocity: [f64; 3],
    pub elements: Option<OrbitalElements>,
}

/// Parent IDs are display associations. Selection is copied from observation.
#[derive(Clone, Debug, PartialEq)]
pub struct Phenomena {
    pub hierarchy: Vec<PhenomenonSnapshot>,
    pub selected: Option<PhenomenonSnapshot>,
    pub points: Vec<WorldPoint>,
    pub trajectories: Vec<Trajectory>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WorldGridLine {
    pub start: [f64; 3],
    pub end: [f64; 3],
    pub axis: usize,
    pub major: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Dataset {
    CoordinateFrame(Vec<WorldGridLine>),
    StoredValues(Vec<StoredValue>),
    WorldPoints(Vec<WorldPoint>),
    WorldVectors(Vec<WorldSample<[f64; 3]>>),
    WorldScalars(Vec<WorldSample<f64>>),
    Trajectories(Vec<Trajectory>),
    OrbitalSemantics(OrbitalSemantics),
    Phenomena(Phenomena),
}

impl Dataset {
    pub fn kind(&self) -> DatasetKind {
        match self {
            Self::CoordinateFrame(_) => DatasetKind::CoordinateFrame,
            Self::StoredValues(_) => DatasetKind::StoredValues,
            Self::WorldPoints(_) => DatasetKind::WorldPoints,
            Self::WorldVectors(_) => DatasetKind::WorldVectors,
            Self::WorldScalars(_) => DatasetKind::WorldScalars,
            Self::Trajectories(_) => DatasetKind::Trajectories,
            Self::OrbitalSemantics(_) => DatasetKind::OrbitalSemantics,
            Self::Phenomena(_) => DatasetKind::Phenomena,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct VisualizationData {
    pub provider: providers::ProviderRequest,
    pub label: String,
    pub description: String,
    /// None means no content-declared unit. Never infer physical units here.
    pub declared_unit: Option<String>,
    pub data: Dataset,
}

#[cfg(test)]
mod tests {
    use super::providers::{provide, ProviderId, ProviderRequest};
    use super::representations::{compatible_methods, MethodId, ViewInstance};
    use super::*;
    use usf_runtime_api::{
        ComputedFieldSample, FieldEntrySnapshot, FieldSnapshot, ObservationContext,
    };

    fn snapshot() -> usf_runtime_api::UniverseSnapshot {
        usf_runtime_api::UniverseSnapshot {
            seed: 1,
            update_count: 7,
            status: "test".into(),
            scales: vec!["2".into()],
            fields: vec![FieldSnapshot {
                id: "custom".into(),
                name: "Custom".into(),
                address_type: "Scale".into(),
                value_type: "Scalar".into(),
                entries: vec![FieldEntrySnapshot {
                    address: "2".into(),
                    value: usf_runtime_api::InspectableValue::Scalar(11.0),
                }],
            }],
            semantic_states: vec![],
            phenomena: vec![],
            trajectories: vec![],
            computed_field_samples: vec![ComputedFieldSample {
                field_id: "acceleration".into(),
                source_field_id: Some("custom".into()),
                field_name: "Acceleration".into(),
                description: "unitless".into(),
                address: "2".into(),
                probe_id: Some(19),
                location: vec![4.0, 5.0, 6.0],
                result: Ok(usf_runtime_api::InspectableValue::Vector(vec![
                    0.0, -3.0, 0.0,
                ])),
            }],
        }
    }

    #[test]
    fn providers_preserve_field_address_probe_and_source_identity() {
        let snapshot = snapshot();
        let context = ObservationContext {
            scale: Some("2".into()),
            ..Default::default()
        };
        let stored = provide(&snapshot, &context, &ProviderRequest::stored("custom", "2")).unwrap();
        let Dataset::StoredValues(values) = stored.data else {
            panic!("stored value dataset")
        };
        assert_eq!(
            values[0].source,
            SourceIdentity::StoredField {
                field_id: "custom".into(),
                address: "2".into()
            }
        );
        assert_eq!(
            values[0].value,
            usf_runtime_api::InspectableValue::Scalar(11.0)
        );
        let vectors = provide(
            &snapshot,
            &context,
            &ProviderRequest::computed(ProviderId::ComputedVectors, "acceleration", "2"),
        )
        .unwrap();
        let Dataset::WorldVectors(values) = vectors.data else {
            panic!("vector dataset")
        };
        assert_eq!(
            values[0].source,
            SourceIdentity::ComputedSample {
                field_id: "acceleration".into(),
                source_field_id: Some("custom".into()),
                address: "2".into(),
                probe_id: Some(19),
            }
        );
        assert_eq!(values[0].position, [4.0, 5.0, 6.0]);
        assert_eq!(values[0].value, Ok([0.0, -3.0, 0.0]));
        assert_eq!(
            snapshot.computed_field_samples[0].location,
            vec![4.0, 5.0, 6.0]
        );
    }

    #[test]
    fn catalog_offers_only_compatible_methods_and_rejects_bad_composition() {
        assert_eq!(
            compatible_methods(DatasetKind::WorldVectors)
                .map(|method| method.id)
                .collect::<Vec<_>>(),
            vec![MethodId::Vectors]
        );
        assert!(
            ViewInstance::new(ProviderRequest::stored("custom", "2"), MethodId::Vectors).is_err()
        );
        let view = ViewInstance::new(
            ProviderRequest::computed(ProviderId::ComputedVectors, "acceleration", "2"),
            MethodId::Vectors,
        )
        .unwrap();
        let data = provide(&snapshot(), &ObservationContext::default(), &view.provider).unwrap();
        assert!(view.validate(&data).is_ok());
        let stored = provide(
            &snapshot(),
            &ObservationContext::default(),
            &ProviderRequest::stored("custom", "2"),
        )
        .unwrap();
        assert!(view.validate(&stored).is_err());
    }
}

#[cfg(test)]
mod adapter_tests {
    use super::providers::{provide, ProviderId, ProviderRequest, PROVIDERS};
    use super::representations::{MethodId, ViewInstance, METHODS};
    use super::*;
    use usf_runtime_api::{FieldProbe, ObservationContext};

    #[test]
    fn real_poc_adapters_preserve_world_data_and_selection_without_mutating_snapshot() {
        let session = crate::session::WorkbenchSession::new(usf_poc::gravity_poc(), 42);
        let snapshot = session.observe();
        let original = snapshot.clone();
        let context = session.context();
        let point_data = provide(
            &snapshot,
            context,
            &ProviderRequest::new(ProviderId::PointMasses),
        )
        .unwrap();
        let Dataset::WorldPoints(points) = point_data.data else {
            panic!("points")
        };
        assert!(!points.is_empty());
        assert_eq!(
            points[0].source,
            SourceIdentity::PhenomenonProperty {
                phenomenon_id: points[0].phenomenon_id.unwrap(),
                property_id: "position".into()
            }
        );
        let selected = points[0].phenomenon_id.unwrap();
        let context = ObservationContext {
            selected_phenomenon: Some(selected),
            ..context.clone()
        };
        let detail = provide(
            &snapshot,
            &context,
            &ProviderRequest::new(ProviderId::Phenomena),
        )
        .unwrap();
        let Dataset::Phenomena(detail) = detail.data else {
            panic!("phenomena")
        };
        assert_eq!(detail.selected.as_ref().map(|item| item.id), Some(selected));
        assert_eq!(detail.points.len(), 1);
        assert_eq!(detail.points[0].position, points[0].position);
        assert!(detail
            .trajectories
            .iter()
            .all(|item| item.snapshot.phenomenon_id == selected));
        let semantic = provide(
            &snapshot,
            &context,
            &ProviderRequest::new(ProviderId::OrbitalSemantics),
        )
        .unwrap();
        assert_eq!(semantic.declared_unit, None);
        assert!(semantic.description.contains("semantic state observation"));
        let Dataset::OrbitalSemantics(semantic) = semantic.data else {
            panic!("orbital")
        };
        assert_eq!(
            semantic.source,
            SourceIdentity::OrbitalSemantics {
                semantic_state_id: usf::SemanticStateId::new("orbital-state/primary"),
                definition_id: "orbital-semantics".into(),
                subject_ids: vec![]
            }
        );
        assert!(!semantic.active_model.is_empty());
        assert_eq!(snapshot, original);
    }

    #[test]
    fn catalog_matrix_rejects_all_incompatible_provider_method_pairs() {
        assert_eq!(
            METHODS.iter().map(|method| method.id).collect::<Vec<_>>(),
            vec![
                MethodId::Grid,
                MethodId::Points,
                MethodId::Vectors,
                MethodId::Scalars,
                MethodId::Paths,
            ]
        );
        assert!(
            super::representations::compatible_methods(DatasetKind::OrbitalSemantics)
                .next()
                .is_none()
        );
        assert!(
            super::representations::compatible_methods(DatasetKind::Phenomena)
                .next()
                .is_none()
        );
        for provider in PROVIDERS {
            assert_eq!(provider.kind, provider.id.kind());
            for method in METHODS {
                let request = ProviderRequest::new(provider.id);
                assert_eq!(
                    ViewInstance::new(request, method.id).is_ok(),
                    method.accepts == provider.kind
                );
            }
        }
        // Same-shaped datasets from different stored fields cannot be routed to
        // the selected field's view merely because both accept the value tree.
        let session = crate::session::WorkbenchSession::new(usf_poc::gravity_poc(), 42);
        let snapshot = session.observe();
        let view = ViewInstance::new(
            ProviderRequest::new(ProviderId::PointMasses),
            MethodId::Points,
        )
        .unwrap();
        let other = provide(
            &snapshot,
            session.context(),
            &ProviderRequest {
                id: ProviderId::PointMasses,
                field_id: Some("other".into()),
                address: None,
                phenomenon_id: None,
            },
        )
        .unwrap();
        assert!(view.validate(&other).is_err());
    }

    #[test]
    fn computed_providers_preserve_errors_probe_identity_and_vector_magnitude() {
        let mut session = crate::session::WorkbenchSession::new(usf_poc::gravity_poc(), 42);
        session.context_mut().field_probes = vec![FieldProbe {
            id: 8,
            location: vec![4.0, 5.0, 6.0],
        }];
        let mut snapshot = session.observe();
        let sample = snapshot
            .computed_field_samples
            .iter_mut()
            .find(|sample| sample.probe_id == Some(8))
            .unwrap();
        let field = sample.field_id.clone();
        sample.result = Ok(InspectableValue::Vector(vec![3.0, 4.0, 0.0]));
        let mut failed = sample.clone();
        failed.probe_id = Some(9);
        failed.result = Err("singularity".into());
        snapshot.computed_field_samples.push(failed);
        let request = ProviderRequest::computed(ProviderId::ComputedMagnitude, &field, "0");
        let data = provide(&snapshot, session.context(), &request).unwrap();
        let Dataset::WorldScalars(samples) = data.data else {
            panic!("scalars")
        };
        let success = samples
            .iter()
            .find(|sample| {
                matches!(
                    sample.source,
                    SourceIdentity::ComputedSample {
                        probe_id: Some(8),
                        ..
                    }
                )
            })
            .unwrap();
        assert_eq!(success.value, Ok(5.0));
        assert_eq!(success.position, [4.0, 5.0, 6.0]);
        let failed = samples
            .iter()
            .find(|sample| {
                matches!(
                    sample.source,
                    SourceIdentity::ComputedSample {
                        probe_id: Some(9),
                        ..
                    }
                )
            })
            .unwrap();
        assert_eq!(failed.value, Err("singularity".into()));
        assert!(provide(
            &snapshot,
            session.context(),
            &ProviderRequest::stored("missing", "0")
        )
        .is_err());
        assert!(provide(
            &snapshot,
            session.context(),
            &ProviderRequest::stored("point-masses", "missing")
        )
        .is_err());
    }

    #[test]
    fn trajectories_retain_segment_model_kind_and_time_and_are_not_semantic_fields() {
        let mut session = crate::session::WorkbenchSession::new(usf_poc::gravity_poc(), 42);
        session.step();
        let snapshot = session.observe();
        assert!(!snapshot.trajectories.is_empty());
        let data = provide(
            &snapshot,
            session.context(),
            &ProviderRequest::new(ProviderId::Trajectories),
        )
        .unwrap();
        let Dataset::Trajectories(paths) = data.data else {
            panic!("trajectories")
        };
        assert_eq!(paths.len(), snapshot.trajectories.len());
        for (path, original) in paths.iter().zip(&snapshot.trajectories) {
            assert_eq!(&path.snapshot, original);
            assert_eq!(
                path.source,
                SourceIdentity::Trajectory {
                    phenomenon_id: original.phenomenon_id,
                    segment_id: original.segment_id,
                    kind: original.kind
                }
            );
        }
    }
}
