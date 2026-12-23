//! Snapshot decoding lives here, never in spatial representations.
use super::*;
use crate::runtime_api::{ObservationContext, UniverseSnapshot};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProviderId {
    CoordinateFrame,
    StoredField,
    PhenomenonPoints,
    PhenomenonVectors,
    ComputedVectors,
    ComputedScalars,
    ComputedMagnitude,
    Trajectories,
    OrbitalSemantics,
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
        id: ProviderId::PhenomenonPoints,
        label: "Phenomenon locations",
        kind: DatasetKind::WorldPoints,
    },
    ProviderDescriptor {
        id: ProviderId::PhenomenonVectors,
        label: "Phenomenon vectors",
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
];
impl ProviderId {
    pub fn kind(self) -> DatasetKind {
        match self {
            Self::CoordinateFrame => DatasetKind::CoordinateFrame,
            Self::StoredField => DatasetKind::StoredValues,
            Self::PhenomenonPoints => DatasetKind::WorldPoints,
            Self::PhenomenonVectors => DatasetKind::WorldVectors,
            Self::ComputedVectors => DatasetKind::WorldVectors,
            Self::ComputedScalars | Self::ComputedMagnitude => DatasetKind::WorldScalars,
            Self::Trajectories => DatasetKind::Trajectories,
            Self::OrbitalSemantics => DatasetKind::OrbitalSemantics,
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
    /// Property selected for content-defined Phenomenon vector projection.
    pub property_id: Option<String>,
    /// Vector base property selected for content-defined vector projection.
    pub position_property_id: Option<String>,
    /// Optional typed selection filter for providers that expose per-Phenomenon data.
    pub phenomenon_id: Option<PhenomenonId>,
}
impl ProviderRequest {
    pub fn new(id: ProviderId) -> Self {
        Self {
            id,
            field_id: None,
            address: None,
            property_id: None,
            position_property_id: None,
            phenomenon_id: None,
        }
    }
    pub fn stored(field_id: impl Into<String>, address: impl Into<String>) -> Self {
        Self {
            id: ProviderId::StoredField,
            field_id: Some(field_id.into()),
            address: Some(address.into()),
            property_id: None,
            position_property_id: None,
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
            property_id: None,
            position_property_id: None,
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
fn points(snapshot: &UniverseSnapshot, property_id: &str) -> Result<Vec<WorldPoint>, String> {
    Ok(snapshot
        .phenomena
        .iter()
        .filter_map(|item| {
            let property = item
                .properties
                .iter()
                .find(|property| property.id == property_id)?;
            Some((item, property))
        })
        .filter_map(|(item, property)| {
            let position = vec3(&property.value).ok()?;
            Some(WorldPoint {
                source: SourceIdentity::PhenomenonProperty {
                    phenomenon_id: item.id,
                    property_id: property_id.into(),
                },
                phenomenon_id: Some(item.id),
                position,
                weight: None,
                label: item.name.clone(),
            })
        })
        .collect())
}

fn vectors(
    snapshot: &UniverseSnapshot,
    position_property_id: &str,
    value_property_id: &str,
) -> Result<Vec<WorldSample<[f64; 3]>>, String> {
    Ok(snapshot
        .phenomena
        .iter()
        .filter_map(|item| {
            let position = item
                .properties
                .iter()
                .find(|property| property.id == position_property_id)?;
            let value = item
                .properties
                .iter()
                .find(|property| property.id == value_property_id)?;
            Some((item, position, value))
        })
        .filter_map(|(item, position, value)| {
            let position = vec3(&position.value).ok()?;
            let value = vec3(&value.value);
            Some(WorldSample {
                source: SourceIdentity::PhenomenonProperty {
                    phenomenon_id: item.id,
                    property_id: value_property_id.into(),
                },
                phenomenon_id: Some(item.id),
                position,
                value,
            })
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
    let mut label = PROVIDERS
        .iter()
        .find(|item| item.id == request.id)
        .map(|item| item.label)
        .unwrap_or("Visualization")
        .to_owned();
    let mut description = String::new();
    let data = match request.id {
        ProviderId::CoordinateFrame => {
            Dataset::CoordinateFrame(crate::ui::viewport::world_grid_lines())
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
        ProviderId::PhenomenonPoints => Dataset::WorldPoints(
            points(
                snapshot,
                request
                    .property_id
                    .as_deref()
                    .ok_or("Choose a Phenomenon vector property")?,
            )?
            .into_iter()
            .filter(|point| {
                request
                    .phenomenon_id
                    .is_none_or(|id| point.phenomenon_id == Some(id))
            })
            .collect(),
        ),
        ProviderId::PhenomenonVectors => Dataset::WorldVectors(
            vectors(
                snapshot,
                request
                    .position_property_id
                    .as_deref()
                    .ok_or("Choose a Phenomenon position property")?,
                request
                    .property_id
                    .as_deref()
                    .ok_or("Choose a Phenomenon vector property")?,
            )?
            .into_iter()
            .filter(|sample| {
                request
                    .phenomenon_id
                    .is_none_or(|id| sample.phenomenon_id == Some(id))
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
    };
    Ok(VisualizationData {
        provider: request.clone(),
        label,
        description,
        declared_unit: None,
        data,
    })
}
