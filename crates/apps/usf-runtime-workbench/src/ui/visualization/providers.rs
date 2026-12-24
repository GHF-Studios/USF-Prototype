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
    Trajectories,
}
#[derive(Clone, Copy, Debug)]
pub struct ProviderDescriptor {
    pub id: ProviderId,
    pub label: &'static str,
    pub kind: DatasetKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProbeSelection {
    /// Include the observer location and every explicitly requested probe.
    All,
    /// Include only the implicit sample at `ObservationContext::location`.
    ObservationLocation,
    /// Include only probes explicitly requested by the workbench.
    Requested,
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
        id: ProviderId::Trajectories,
        label: "Content trajectories",
        kind: DatasetKind::Trajectories,
    },
];
impl ProviderId {
    pub fn from_computed_value(value: &InspectableValue) -> Option<Self> {
        match value {
            InspectableValue::Scalar(_) => Some(Self::ComputedScalars),
            InspectableValue::Vector(values) if values.len() == 3 => Some(Self::ComputedVectors),
            _ => None,
        }
    }

    pub fn accepts_computed_value(self, value: &InspectableValue) -> bool {
        Self::from_computed_value(value) == Some(self)
    }

    pub fn kind(self) -> DatasetKind {
        match self {
            Self::CoordinateFrame => DatasetKind::CoordinateFrame,
            Self::StoredField => DatasetKind::StoredValues,
            Self::PhenomenonPoints => DatasetKind::WorldPoints,
            Self::PhenomenonVectors => DatasetKind::WorldVectors,
            Self::ComputedVectors => DatasetKind::WorldVectors,
            Self::ComputedScalars => DatasetKind::WorldScalars,
            Self::Trajectories => DatasetKind::Trajectories,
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
    /// Which observations of a computed Field should be returned.
    pub probe_selection: ProbeSelection,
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
            probe_selection: ProbeSelection::All,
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
            probe_selection: ProbeSelection::All,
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
            probe_selection: ProbeSelection::All,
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
                radius: item.spatial_extent.map(|extent| extent.radius),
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

pub fn provide(
    snapshot: &UniverseSnapshot,
    context: &ObservationContext,
    request: &ProviderRequest,
) -> Result<VisualizationData, String> {
    provide_with_camera(snapshot, context, request, None)
}

pub fn provide_for_view(
    snapshot: &UniverseSnapshot,
    context: &ObservationContext,
    request: &ProviderRequest,
    camera_position: [f64; 3],
) -> Result<VisualizationData, String> {
    provide_with_camera(snapshot, context, request, Some(camera_position))
}

fn provide_with_camera(
    snapshot: &UniverseSnapshot,
    context: &ObservationContext,
    request: &ProviderRequest,
    camera_position: Option<[f64; 3]>,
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
            let boom_origin = std::array::from_fn(|axis| {
                context
                    .location
                    .get(axis)
                    .copied()
                    .filter(|value| value.is_finite())
                    .unwrap_or(0.0)
            });
            Dataset::CoordinateFrame(crate::ui::viewport::world_grid_lines(
                boom_origin,
                camera_position.unwrap_or(boom_origin),
            ))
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
        ProviderId::ComputedVectors | ProviderId::ComputedScalars => {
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
                        && match request.probe_selection {
                            ProbeSelection::All => true,
                            ProbeSelection::ObservationLocation => sample.probe_id.is_none(),
                            ProbeSelection::Requested => sample.probe_id.is_some(),
                        }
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
                    let value = result.and_then(number);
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
    };
    Ok(VisualizationData {
        provider: request.clone(),
        label,
        description,
        declared_unit: None,
        data,
    })
}
