//! Snapshot decoding lives here, never in spatial representations.
use super::*;
use crate::runtime::{InspectableValue, ObservationContext, RuntimeAccess, UniverseSnapshot};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProviderId {
    CoordinateFrame,
    StoredField,
    PhenomenonPoints,
    PhenomenonVectors,
    ComputedVectors,
    ComputedScalars,
    Trajectories,
    SpatialGeometry,
}
#[derive(Clone, Copy, Debug)]
pub struct ProviderDescriptor {
    pub id: ProviderId,
    pub label: &'static str,
}

pub const PROVIDERS: &[ProviderDescriptor] = &[
    ProviderDescriptor {
        id: ProviderId::CoordinateFrame,
        label: "World",
    },
    ProviderDescriptor {
        id: ProviderId::StoredField,
        label: "Stored values",
    },
    ProviderDescriptor {
        id: ProviderId::PhenomenonPoints,
        label: "Phenomenon positions",
    },
    ProviderDescriptor {
        id: ProviderId::PhenomenonVectors,
        label: "Phenomenon vectors",
    },
    ProviderDescriptor {
        id: ProviderId::ComputedVectors,
        label: "Vector Field",
    },
    ProviderDescriptor {
        id: ProviderId::ComputedScalars,
        label: "Scalar Field",
    },
    ProviderDescriptor {
        id: ProviderId::Trajectories,
        label: "Trajectories",
    },
    ProviderDescriptor {
        id: ProviderId::SpatialGeometry,
        label: "Spatial geometry",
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
            Self::ComputedScalars => DatasetKind::WorldScalars,
            Self::Trajectories => DatasetKind::Trajectories,
            Self::SpatialGeometry => DatasetKind::SpatialGeometry,
        }
    }
}
/// A configured source for one visualization. Each source carries only the
/// parameters that source can use; stored values, sampled Fields and
/// Phenomenon projections cannot be assembled from unrelated optional fields.
#[derive(Clone, Debug, PartialEq)]
pub enum ProviderRequest {
    CoordinateFrame,
    StoredField {
        field_id: String,
        address: String,
    },
    PhenomenonPoints {
        property_id: String,
        phenomenon_id: Option<PhenomenonId>,
    },
    PhenomenonVectors {
        position_property_id: String,
        property_id: String,
        phenomenon_id: Option<PhenomenonId>,
    },
    ComputedVectors {
        field_id: String,
        /// None samples at the current observation scale.
        address: Option<String>,
        sampling: FieldSamplingLayout,
    },
    ComputedScalars {
        field_id: String,
        /// None samples at the current observation scale.
        address: Option<String>,
        sampling: FieldSamplingLayout,
    },
    Trajectories {
        phenomenon_id: Option<PhenomenonId>,
    },
    SpatialGeometry,
}
impl ProviderRequest {
    pub fn id(&self) -> ProviderId {
        match self {
            Self::CoordinateFrame => ProviderId::CoordinateFrame,
            Self::StoredField { .. } => ProviderId::StoredField,
            Self::PhenomenonPoints { .. } => ProviderId::PhenomenonPoints,
            Self::PhenomenonVectors { .. } => ProviderId::PhenomenonVectors,
            Self::ComputedVectors { .. } => ProviderId::ComputedVectors,
            Self::ComputedScalars { .. } => ProviderId::ComputedScalars,
            Self::Trajectories { .. } => ProviderId::Trajectories,
            Self::SpatialGeometry => ProviderId::SpatialGeometry,
        }
    }
    pub fn kind(&self) -> DatasetKind {
        self.id().kind()
    }
    pub fn set_phenomenon_filter(&mut self, selected: Option<PhenomenonId>) {
        match self {
            Self::PhenomenonPoints { phenomenon_id, .. }
            | Self::PhenomenonVectors { phenomenon_id, .. }
            | Self::Trajectories { phenomenon_id } => *phenomenon_id = selected,
            _ => {}
        }
    }
    pub fn point_property(&self) -> Option<&str> {
        match self {
            Self::PhenomenonPoints { property_id, .. } => Some(property_id),
            _ => None,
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
                scale: item.scale.clone(),
                position,
                radius: item.spatial_extent.map(|extent| extent.radius),
                weight: None,
                label: item.name.clone(),
            })
        })
        .collect())
}

/// Lay out the distinct local charts side by side for an all-scale overview.
/// This is only an inspection layout; it does not claim a shared physical chart.
pub fn scale_chart_offsets(snapshot: &UniverseSnapshot) -> std::collections::BTreeMap<String, f64> {
    let mut offsets = std::collections::BTreeMap::new();
    let mut cursor = 0.0;
    for context in &snapshot.scale_contexts {
        let meshes = snapshot
            .spatial_geometry
            .iter()
            .filter(|mesh| mesh.scale == context.scale)
            .collect::<Vec<_>>();
        if meshes.is_empty() {
            continue;
        }
        let radius = meshes
            .iter()
            .flat_map(|mesh| &mesh.vertices)
            .map(|point| point[0].hypot(point[1]).hypot(point[2]))
            .fold(1.0_f64, f64::max);
        let offset = if offsets.is_empty() {
            0.0
        } else {
            cursor + radius + 2.0
        };
        offsets.insert(context.scale.clone(), offset);
        cursor = offset + radius;
    }
    offsets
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
    provide_with_camera(snapshot, context, request, None, None)
}

pub fn provide_for_view(
    snapshot: &UniverseSnapshot,
    context: &ObservationContext,
    request: &ProviderRequest,
    camera_position: [f64; 3],
    state: &dyn RuntimeAccess,
) -> Result<VisualizationData, String> {
    provide_with_camera(
        snapshot,
        context,
        request,
        Some(camera_position),
        Some(state),
    )
}

fn provide_with_camera(
    snapshot: &UniverseSnapshot,
    context: &ObservationContext,
    request: &ProviderRequest,
    camera_position: Option<[f64; 3]>,
    state: Option<&dyn RuntimeAccess>,
) -> Result<VisualizationData, String> {
    let mut label = PROVIDERS
        .iter()
        .find(|item| item.id == request.id())
        .map(|item| item.label)
        .unwrap_or("Visualization")
        .to_owned();
    let mut description = String::new();
    let data = match request {
        ProviderRequest::CoordinateFrame => {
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
        ProviderRequest::StoredField { field_id, address } => {
            let value = field_value(snapshot, field_id, address)?.clone();
            if let Some(field) = snapshot.fields.iter().find(|field| field.id == *field_id) {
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
        ProviderRequest::PhenomenonPoints {
            property_id,
            phenomenon_id,
        } => {
            let offsets =
                (context.scale.as_deref() == Some("all")).then(|| scale_chart_offsets(snapshot));
            Dataset::WorldPoints(
                points(snapshot, property_id)?
                    .into_iter()
                    .filter(|point| phenomenon_id.is_none_or(|id| point.phenomenon_id == Some(id)))
                    .map(|mut point| {
                        if let Some(offsets) = &offsets {
                            point.position[0] += offsets.get(&point.scale).copied().unwrap_or(0.0);
                        }
                        point
                    })
                    .collect(),
            )
        }
        ProviderRequest::PhenomenonVectors {
            position_property_id,
            property_id,
            phenomenon_id,
        } => Dataset::WorldVectors(
            vectors(snapshot, position_property_id, property_id)?
                .into_iter()
                .filter(|sample| phenomenon_id.is_none_or(|id| sample.phenomenon_id == Some(id)))
                .collect(),
        ),
        ProviderRequest::ComputedVectors {
            field_id,
            address: selected_address,
            sampling,
        }
        | ProviderRequest::ComputedScalars {
            field_id,
            address: selected_address,
            sampling,
        } => {
            let field = snapshot
                .fields
                .iter()
                .find(|field| field.id == *field_id)
                .ok_or_else(|| {
                    format!("Field `{field_id}` is unavailable at the selected scale.")
                })?;
            label = field.name.clone();
            description = field.representation.clone();
            let address = selected_address
                .as_deref()
                .or(context.scale.as_deref())
                .unwrap_or("0");
            let center = vector(&context.location).unwrap_or([0.0; 3]);
            let state = state.ok_or("Computed Field sampling needs a live Universe State")?;
            let locations =
                sampling.locations(center, snapshot.spatial_extent.map(|extent| extent.radius));
            let addresses = locations
                .iter()
                .map(|location| &location[..])
                .collect::<Vec<_>>();
            let sampled = state
                .sample_field_batch(field_id, address, &addresses)
                .map_err(|error| error.to_string())?;
            let mut vectors = Vec::new();
            let mut scalars = Vec::new();
            let source = SourceIdentity::ComputedField {
                field_id: field_id.into(),
                address: address.into(),
            };
            for (location, sample) in locations.into_iter().zip(sampled) {
                let result = sample.ok_or_else(|| {
                    format!("Field `{field_id}` has no representation at `{address}`.")
                });
                if matches!(request, ProviderRequest::ComputedVectors { .. }) {
                    vectors.push(WorldSample {
                        source: source.clone(),
                        phenomenon_id: None,
                        position: location,
                        value: result.as_ref().map_err(Clone::clone).and_then(vec3),
                    });
                } else {
                    let value = result.as_ref().map_err(Clone::clone).and_then(number);
                    scalars.push(WorldSample {
                        source: source.clone(),
                        phenomenon_id: None,
                        position: location,
                        value,
                    });
                }
            }
            if matches!(request, ProviderRequest::ComputedVectors { .. }) {
                Dataset::WorldVectors(vectors)
            } else {
                Dataset::WorldScalars(scalars)
            }
        }
        ProviderRequest::Trajectories { phenomenon_id } => Dataset::Trajectories(trajectories(
            snapshot,
            phenomenon_id.or(context.selected_phenomenon),
        )),
        ProviderRequest::SpatialGeometry => {
            let all_scales = context.scale.as_deref() == Some("all");
            let offsets = all_scales.then(|| scale_chart_offsets(snapshot));
            if all_scales {
                description = "All-scale atlas. Each scale-local chart is spaced apart for inspection; the spacing is display-only.".into();
            }
            Dataset::SpatialGeometry(
                snapshot
                    .spatial_geometry
                    .iter()
                    .cloned()
                    .filter(|mesh| {
                        context
                            .scale
                            .as_deref()
                            .is_none_or(|scale| scale == "all" || mesh.scale == scale)
                    })
                    .map(|snapshot| SpatialGeometry {
                        display_offset: [
                            offsets
                                .as_ref()
                                .and_then(|offsets| offsets.get(&snapshot.scale))
                                .copied()
                                .unwrap_or(0.0),
                            0.0,
                            0.0,
                        ],
                        snapshot,
                    })
                    .collect(),
            )
        }
    };
    Ok(VisualizationData {
        source: request.clone(),
        label,
        description,
        declared_unit: None,
        data,
    })
}
