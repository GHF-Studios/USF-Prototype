//! Snapshot decoding lives here, never in spatial representations.
use super::*;
use usf_runtime_api::{ObservationContext, UniverseSnapshot};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProviderId {
    CoordinateFrame,
    StoredField,
    PointMasses,
    Velocities,
    ComputedVectors,
    ComputedScalars,
    ComputedMagnitude,
    Trajectories,
    OrbitalSemantics,
    Phenomena,
}
#[derive(Clone, Copy, Debug)]
pub struct ProviderDescriptor {
    pub id: ProviderId,
    pub label: &'static str,
    pub kind: DatasetKind,
}
pub const PROVIDERS: &[ProviderDescriptor] = &[
    ProviderDescriptor {
        id: ProviderId::CoordinateFrame,
        label: "World coordinate frame",
        kind: DatasetKind::CoordinateFrame,
    },
    ProviderDescriptor {
        id: ProviderId::StoredField,
        label: "Stored field/address",
        kind: DatasetKind::StoredValues,
    },
    ProviderDescriptor {
        id: ProviderId::PointMasses,
        label: "POC point masses",
        kind: DatasetKind::WorldPoints,
    },
    ProviderDescriptor {
        id: ProviderId::Velocities,
        label: "POC velocities",
        kind: DatasetKind::WorldVectors,
    },
    ProviderDescriptor {
        id: ProviderId::ComputedVectors,
        label: "Computed vector samples",
        kind: DatasetKind::WorldVectors,
    },
    ProviderDescriptor {
        id: ProviderId::ComputedScalars,
        label: "Computed scalar samples",
        kind: DatasetKind::WorldScalars,
    },
    ProviderDescriptor {
        id: ProviderId::ComputedMagnitude,
        label: "Computed vector magnitudes",
        kind: DatasetKind::WorldScalars,
    },
    ProviderDescriptor {
        id: ProviderId::Trajectories,
        label: "Content trajectories",
        kind: DatasetKind::Trajectories,
    },
    ProviderDescriptor {
        id: ProviderId::OrbitalSemantics,
        label: "POC orbital semantics adapter",
        kind: DatasetKind::OrbitalSemantics,
    },
    ProviderDescriptor {
        id: ProviderId::Phenomena,
        label: "Phenomenon hierarchy/details",
        kind: DatasetKind::Phenomena,
    },
];
impl ProviderId {
    pub fn kind(self) -> DatasetKind {
        match self {
            Self::CoordinateFrame => DatasetKind::CoordinateFrame,
            Self::StoredField => DatasetKind::StoredValues,
            Self::PointMasses => DatasetKind::WorldPoints,
            Self::Velocities | Self::ComputedVectors => DatasetKind::WorldVectors,
            Self::ComputedScalars | Self::ComputedMagnitude => DatasetKind::WorldScalars,
            Self::Trajectories => DatasetKind::Trajectories,
            Self::OrbitalSemantics => DatasetKind::OrbitalSemantics,
            Self::Phenomena => DatasetKind::Phenomena,
        }
    }
}
/// A selected provider and optional explicit field/address/Phenomenon. POC adapters use the
/// observation scale when no explicit address is supplied; stored fields require
/// their exact address. Computed requests may omit the address to include all.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProviderRequest {
    pub id: ProviderId,
    pub field_id: Option<String>,
    pub address: Option<String>,
    /// Optional typed selection filter for providers that expose per-Phenomenon data.
    pub phenomenon_id: Option<PhenomenonId>,
}
impl ProviderRequest {
    pub fn new(id: ProviderId) -> Self {
        Self {
            id,
            field_id: None,
            address: None,
            phenomenon_id: None,
        }
    }
    pub fn stored(field_id: impl Into<String>, address: impl Into<String>) -> Self {
        Self {
            id: ProviderId::StoredField,
            field_id: Some(field_id.into()),
            address: Some(address.into()),
            phenomenon_id: None,
        }
    }
    pub fn computed(
        id: ProviderId,
        field_id: impl Into<String>,
        address: impl Into<String>,
    ) -> Self {
        Self {
            id,
            field_id: Some(field_id.into()),
            address: Some(address.into()),
            phenomenon_id: None,
        }
    }
}
fn field_value<'a>(
    snapshot: &'a UniverseSnapshot,
    field: &str,
    address: &str,
) -> Result<&'a InspectableValue, String> {
    snapshot
        .fields
        .iter()
        .find(|item| item.id == field)
        .and_then(|item| item.entries.iter().find(|entry| entry.address == address))
        .map(|entry| &entry.value)
        .ok_or_else(|| format!("No stored value at {field}/{address}"))
}
fn member<'a>(value: &'a InspectableValue, name: &str) -> Result<&'a InspectableValue, String> {
    if let InspectableValue::Record { fields, .. } = value {
        return fields
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value)
            .ok_or_else(|| format!("Missing {name}"));
    }
    Err("Expected record".into())
}
fn number(value: &InspectableValue) -> Result<f64, String> {
    match value {
        InspectableValue::Scalar(value) if value.is_finite() => Ok(*value),
        _ => Err("Expected finite scalar".into()),
    }
}
fn vector(values: &[f64]) -> Result<[f64; 3], String> {
    if values.len() == 3 && values.iter().all(|value| value.is_finite()) {
        Ok([values[0], values[1], values[2]])
    } else {
        Err("Expected finite 3D vector".into())
    }
}
fn vec3(value: &InspectableValue) -> Result<[f64; 3], String> {
    match value {
        InspectableValue::Vector(values) => vector(values),
        _ => Err("Expected 3D vector".into()),
    }
}
fn text(value: &InspectableValue) -> Result<String, String> {
    match value {
        InspectableValue::Text(value) => Ok(value.clone()),
        _ => Err("Expected text".into()),
    }
}
struct Mass {
    id: PhenomenonId,
    mass: f64,
    position: [f64; 3],
    velocity: [f64; 3],
}
// This is the POC presentation adapter, not a Core schema. Phenomena own
// mass, position and velocity; the scalar mass Field is sampled separately.
// Scale 0 is this POC's spatial manifestation, not an actor storage address.
fn masses(snapshot: &UniverseSnapshot, address: &str) -> Result<Vec<Mass>, String> {
    if address != "0" {
        return Ok(Vec::new());
    }
    snapshot
        .phenomena
        .iter()
        .filter(|item| item.type_id.as_deref() == Some("point-mass"))
        .map(|item| {
            let property = |name: &str| {
                item.properties
                    .iter()
                    .find(|property| property.id == name)
                    .map(|property| &property.value)
                    .ok_or_else(|| format!("Phenomenon #{} is missing {name}", item.id.get()))
            };
            Ok(Mass {
                id: item.id,
                mass: number(property("mass")?)?,
                position: vec3(property("position")?)?,
                velocity: vec3(property("velocity")?)?,
            })
        })
        .collect()
}

fn points(snapshot: &UniverseSnapshot, address: &str) -> Result<Vec<WorldPoint>, String> {
    Ok(masses(snapshot, address)?
        .into_iter()
        .map(|mass| WorldPoint {
            source: SourceIdentity::PhenomenonProperty {
                phenomenon_id: mass.id,
                property_id: "position".into(),
            },
            phenomenon_id: Some(mass.id),
            position: mass.position,
            weight: Some(mass.mass),
            label: snapshot
                .phenomena
                .iter()
                .find(|item| item.id == mass.id)
                .map(|item| item.name.clone())
                .unwrap_or_else(|| format!("Phenomenon {}", mass.id.get())),
        })
        .collect())
}
fn trajectories(snapshot: &UniverseSnapshot, selected: Option<PhenomenonId>) -> Vec<Trajectory> {
    snapshot
        .trajectories
        .iter()
        .filter(|item| selected.is_none_or(|id| id == item.phenomenon_id))
        .map(|item| Trajectory {
            source: SourceIdentity::Trajectory {
                phenomenon_id: item.phenomenon_id,
                segment_id: item.segment_id,
                kind: item.kind,
            },
            snapshot: item.clone(),
        })
        .collect()
}
fn orbital(snapshot: &UniverseSnapshot) -> Result<super::OrbitalSemantics, String> {
    let state = snapshot
        .semantic_states
        .iter()
        .find(|state| state.definition_id == "orbital-semantics")
        .ok_or("No orbital semantic state observation")?;
    let value = &state.value;
    let elements = member(value, "elements")?;
    let elements = match elements {
        InspectableValue::Record { fields, .. } if fields.is_empty() => None,
        _ => Some(OrbitalElements {
            semi_major_axis: number(member(elements, "semi_major_axis")?)?,
            eccentricity: number(member(elements, "eccentricity")?)?,
            inclination: number(member(elements, "inclination")?)?,
            longitude_ascending_node: number(member(elements, "longitude_ascending_node")?)?,
            argument_periapsis: number(member(elements, "argument_periapsis")?)?,
            mean_anomaly: number(member(elements, "mean_anomaly")?)?,
        }),
    };
    let InspectableValue::Sequence(pair) = member(value, "pair")? else {
        return Err("Expected orbital pair".into());
    };
    let pair = pair
        .iter()
        .map(|item| match item {
            InspectableValue::PhenomenonRef(id) => Ok(*id),
            _ => Err("Expected pair Phenomenon reference".to_owned()),
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(super::OrbitalSemantics {
        source: SourceIdentity::OrbitalSemantics {
            semantic_state_id: state.id.clone(),
            definition_id: state.definition_id.clone(),
            subject_ids: state.subject_ids.clone(),
        },
        active_model: text(member(value, "active_model")?)?,
        pair,
        barycenter: vec3(member(value, "barycenter")?)?,
        barycenter_velocity: vec3(member(value, "barycenter_velocity")?)?,
        elements,
    })
}

pub fn provide(
    snapshot: &UniverseSnapshot,
    context: &ObservationContext,
    request: &ProviderRequest,
) -> Result<VisualizationData, String> {
    let address = request
        .address
        .as_deref()
        .or(context.scale.as_deref())
        .unwrap_or("0");
    let mut label = PROVIDERS
        .iter()
        .find(|item| item.id == request.id)
        .map(|item| item.label)
        .unwrap_or("Visualization")
        .to_owned();
    let mut description = String::new();
    let data = match request.id {
        ProviderId::CoordinateFrame => {
            Dataset::CoordinateFrame(crate::viewport::world_grid_lines())
        }
        ProviderId::StoredField => {
            let field_id = request.field_id.as_deref().ok_or("Choose a stored field")?;
            let address = request
                .address
                .as_deref()
                .ok_or("Choose a stored address")?;
            let value = field_value(snapshot, field_id, address)?.clone();
            if let Some(field) = snapshot.fields.iter().find(|field| field.id == field_id) {
                label = field.name.clone();
            }
            Dataset::StoredValues(vec![StoredValue {
                source: SourceIdentity::StoredField {
                    field_id: field_id.into(),
                    address: address.into(),
                },
                value,
            }])
        }
        ProviderId::PointMasses => Dataset::WorldPoints(
            points(snapshot, address)?
                .into_iter()
                .filter(|point| {
                    request
                        .phenomenon_id
                        .is_none_or(|id| point.phenomenon_id == Some(id))
                })
                .collect(),
        ),
        ProviderId::Velocities => Dataset::WorldVectors(
            masses(snapshot, address)?
                .into_iter()
                .filter(|mass| request.phenomenon_id.is_none_or(|id| id == mass.id))
                .map(|mass| WorldSample {
                    source: SourceIdentity::PhenomenonProperty {
                        phenomenon_id: mass.id,
                        property_id: "velocity".into(),
                    },
                    phenomenon_id: Some(mass.id),
                    position: mass.position,
                    value: Ok(mass.velocity),
                })
                .collect(),
        ),
        ProviderId::ComputedVectors
        | ProviderId::ComputedScalars
        | ProviderId::ComputedMagnitude => {
            let field_id = request
                .field_id
                .as_deref()
                .ok_or("Choose a computed field")?;
            let samples: Vec<_> = snapshot
                .computed_field_samples
                .iter()
                .filter(|sample| {
                    sample.field_id == field_id
                        && request
                            .address
                            .as_deref()
                            .is_none_or(|address| sample.address == address)
                })
                .collect();
            if let Some(sample) = samples.first() {
                label = sample.field_name.clone();
                description = sample.description.clone();
            }
            let mut vectors = Vec::new();
            let mut scalars = Vec::new();
            for sample in samples {
                let source = SourceIdentity::ComputedSample {
                    field_id: sample.field_id.clone(),
                    source_field_id: sample.source_field_id.clone(),
                    address: sample.address.clone(),
                    probe_id: sample.probe_id,
                };
                // No world glyph exists for a non-3D location. Report rather than
                // silently projecting it into a different coordinate domain.
                let position = vector(&sample.location)?;
                let result = sample.result.as_ref().map_err(Clone::clone);
                if request.id == ProviderId::ComputedVectors {
                    vectors.push(WorldSample {
                        source,
                        phenomenon_id: None,
                        position,
                        value: result.and_then(vec3),
                    });
                } else {
                    let value = result.and_then(|value| {
                        if request.id == ProviderId::ComputedMagnitude {
                            vec3(value).map(|v| v[0].hypot(v[1]).hypot(v[2]))
                        } else {
                            number(value)
                        }
                    });
                    scalars.push(WorldSample {
                        source,
                        phenomenon_id: None,
                        position,
                        value,
                    });
                }
            }
            if request.id == ProviderId::ComputedVectors {
                Dataset::WorldVectors(vectors)
            } else {
                Dataset::WorldScalars(scalars)
            }
        }
        ProviderId::Trajectories => Dataset::Trajectories(trajectories(
            snapshot,
            request.phenomenon_id.or(context.selected_phenomenon),
        )),
        ProviderId::OrbitalSemantics => {
            description = "Adapter over the POC orbital semantic state observation".into();
            Dataset::OrbitalSemantics(orbital(snapshot)?)
        }
        ProviderId::Phenomena => {
            let selected_id = request.phenomenon_id.or(context.selected_phenomenon);
            let selected = snapshot
                .phenomena
                .iter()
                .find(|item| Some(item.id) == selected_id)
                .cloned();
            // Generic Phenomena need no POC spatial properties. The POC adapter
            // decodes only its authored type; malformed properties remain errors.
            let spatial = points(snapshot, address)?
                .into_iter()
                .filter(|point| selected_id.is_none_or(|id| point.phenomenon_id == Some(id)))
                .collect();
            Dataset::Phenomena(super::Phenomena {
                hierarchy: snapshot.phenomena.clone(),
                selected,
                points: spatial,
                trajectories: trajectories(snapshot, selected_id),
            })
        }
    };
    Ok(VisualizationData {
        provider: request.clone(),
        label,
        description,
        declared_unit: None,
        data,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use usf_runtime_api::{TrajectoryKind, TrajectoryPoint, TrajectorySnapshot};

    fn id(value: u64) -> PhenomenonId {
        PhenomenonId::new(value)
    }

    fn snapshot() -> UniverseSnapshot {
        UniverseSnapshot {
            seed: 1,
            update_count: 0,
            status: String::new(),
            scales: vec!["0".into()],
            fields: vec![],
            semantic_states: vec![],
            phenomena: vec![],
            trajectories: vec![
                TrajectorySnapshot {
                    phenomenon_id: id(1),
                    segment_id: 0,
                    model: "test".into(),
                    kind: TrajectoryKind::History,
                    points: vec![TrajectoryPoint {
                        simulation_time: 0.0,
                        position: vec![0.0, 0.0, 0.0],
                    }],
                },
                TrajectorySnapshot {
                    phenomenon_id: id(2),
                    segment_id: 0,
                    model: "test".into(),
                    kind: TrajectoryKind::History,
                    points: vec![TrajectoryPoint {
                        simulation_time: 0.0,
                        position: vec![1.0, 0.0, 0.0],
                    }],
                },
            ],
            computed_field_samples: vec![],
        }
    }

    #[test]
    fn orbital_provider_preserves_absence_and_never_uses_field_values() {
        let mut snapshot = snapshot();
        let request = ProviderRequest::new(ProviderId::OrbitalSemantics);
        let context = ObservationContext::default();
        assert_eq!(
            provide(&snapshot, &context, &request).unwrap_err(),
            "No orbital semantic state observation"
        );
        snapshot
            .semantic_states
            .push(usf_runtime_api::SemanticStateSnapshot {
                id: usf::SemanticStateId::new("orbital-state/test"),
                definition_id: "orbital-semantics".into(),
                subject_ids: vec![],
                value: InspectableValue::Record {
                    type_name: "OrbitalSemanticState".into(),
                    fields: vec![
                        (
                            "active_model".into(),
                            InspectableValue::Text("softened-n-body".into()),
                        ),
                        ("pair".into(), InspectableValue::Sequence(vec![])),
                        (
                            "elements".into(),
                            InspectableValue::Record {
                                type_name: "OrbitalElements".into(),
                                fields: vec![],
                            },
                        ),
                        ("barycenter".into(), InspectableValue::Vector(vec![0.0; 3])),
                        (
                            "barycenter_velocity".into(),
                            InspectableValue::Vector(vec![0.0; 3]),
                        ),
                    ],
                },
            });
        let Dataset::OrbitalSemantics(state) = provide(&snapshot, &context, &request).unwrap().data
        else {
            panic!("orbital dataset expected");
        };
        assert_eq!(state.active_model, "softened-n-body");
        assert!(state.pair.is_empty());
        assert!(state.elements.is_none());
        assert_eq!(
            provide(
                &snapshot,
                &context,
                &ProviderRequest::stored("orbital-semantics", "0")
            )
            .unwrap_err(),
            "No stored value at orbital-semantics/0"
        );
        snapshot.semantic_states[0].value = InspectableValue::Text("unavailable".into());
        assert_eq!(
            provide(&snapshot, &context, &request).unwrap_err(),
            "Expected record"
        );
    }

    #[test]
    fn typed_phenomenon_filter_returns_only_matching_trajectories_and_empty_for_absent_id() {
        let snapshot = snapshot();
        let context = ObservationContext::default();
        let selected = provide(
            &snapshot,
            &context,
            &ProviderRequest {
                id: ProviderId::Trajectories,
                field_id: None,
                address: None,
                phenomenon_id: Some(id(2)),
            },
        )
        .unwrap();
        let Dataset::Trajectories(paths) = selected.data else {
            panic!("trajectory dataset")
        };
        assert_eq!(paths.len(), 1);
        assert_eq!(paths[0].snapshot.phenomenon_id, id(2));

        let absent = provide(
            &snapshot,
            &context,
            &ProviderRequest {
                id: ProviderId::Trajectories,
                field_id: None,
                address: None,
                phenomenon_id: Some(id(99)),
            },
        )
        .unwrap();
        let Dataset::Trajectories(paths) = absent.data else {
            panic!("trajectory dataset")
        };
        assert!(paths.is_empty());
    }
}
