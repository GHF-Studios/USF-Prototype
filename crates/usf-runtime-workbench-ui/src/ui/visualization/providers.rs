//! Snapshot decoding lives here, never in spatial representations.
use super::*;
use crate::runtime::{
    InspectableValue, ObservationContext, RuntimeAccess, SpatialExtent, UniverseSnapshot,
};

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
    pub category: ProviderCategory,
    pub choices: fn(&UniverseSnapshot) -> Vec<(String, ProviderRequest)>,
    pub default_in: ProviderDefault,
    pub visible_by_default: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProviderDefault {
    Universe,
    AllViews,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProviderCategory {
    World,
    Fields,
    Phenomena,
    Paths,
    Geometry,
}

impl ProviderCategory {
    pub const ORDER: [Self; 5] = [
        Self::World,
        Self::Fields,
        Self::Phenomena,
        Self::Paths,
        Self::Geometry,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::World => "World",
            Self::Fields => "Fields",
            Self::Phenomena => "Phenomena",
            Self::Paths => "Paths",
            Self::Geometry => "Geometry",
        }
    }
}

/// Providers are registered with the workbench, then queried for the choices
/// available in the current snapshot. The menu does not maintain a second
/// hand-written list of sources or categories.
#[derive(Default)]
pub struct ProviderRegistry {
    providers: Vec<ProviderDescriptor>,
}

impl ProviderRegistry {
    pub fn builtins() -> Self {
        let mut registry = Self::default();
        registry.register(ProviderDescriptor {
            id: ProviderId::CoordinateFrame,
            category: ProviderCategory::World,
            choices: crate::ui::visualization::provider_config::coordinate_frame_choices,
            default_in: ProviderDefault::AllViews,
            visible_by_default: true,
        });
        registry.register(ProviderDescriptor {
            id: ProviderId::PhenomenonPoints,
            category: ProviderCategory::Phenomena,
            choices: crate::ui::visualization::provider_config::phenomenon_point_choices,
            default_in: ProviderDefault::AllViews,
            visible_by_default: true,
        });
        registry.register(ProviderDescriptor {
            id: ProviderId::PhenomenonVectors,
            category: ProviderCategory::Phenomena,
            choices: crate::ui::visualization::provider_config::phenomenon_vector_choices,
            default_in: ProviderDefault::AllViews,
            visible_by_default: false,
        });
        registry.register(ProviderDescriptor {
            id: ProviderId::ComputedVectors,
            category: ProviderCategory::Fields,
            choices: crate::ui::visualization::provider_config::computed_vector_choices,
            default_in: ProviderDefault::Universe,
            visible_by_default: true,
        });
        registry.register(ProviderDescriptor {
            id: ProviderId::ComputedScalars,
            category: ProviderCategory::Fields,
            choices: crate::ui::visualization::provider_config::computed_scalar_choices,
            default_in: ProviderDefault::Universe,
            visible_by_default: true,
        });
        registry.register(ProviderDescriptor {
            id: ProviderId::Trajectories,
            category: ProviderCategory::Paths,
            choices: crate::ui::visualization::provider_config::trajectory_choices,
            default_in: ProviderDefault::AllViews,
            visible_by_default: true,
        });
        registry.register(ProviderDescriptor {
            id: ProviderId::SpatialGeometry,
            category: ProviderCategory::Geometry,
            choices: crate::ui::visualization::provider_config::geometry_choices,
            default_in: ProviderDefault::AllViews,
            visible_by_default: true,
        });
        registry
    }

    pub fn register(&mut self, provider: ProviderDescriptor) {
        assert!(
            !self
                .providers
                .iter()
                .any(|existing| existing.id == provider.id),
            "visualization provider IDs must be unique"
        );
        self.providers.push(provider);
    }

    pub fn iter(&self) -> impl Iterator<Item = &ProviderDescriptor> {
        self.providers.iter()
    }
}
impl ProviderId {
    pub const fn label(self) -> &'static str {
        match self {
            Self::CoordinateFrame => "World",
            Self::StoredField => "Stored values",
            Self::PhenomenonPoints => "Phenomenon positions",
            Self::PhenomenonVectors => "Phenomenon vectors",
            Self::ComputedVectors => "Vector Field",
            Self::ComputedScalars => "Scalar Field",
            Self::Trajectories => "Trajectories",
            Self::SpatialGeometry => "Spatial geometry",
        }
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
        let Some((_, radius)) = scale_region(snapshot, &context.scale) else {
            continue;
        };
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

fn scale_region(snapshot: &UniverseSnapshot, scale: &str) -> Option<([f64; 3], f64)> {
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    let mut found = false;
    for phenomenon in snapshot.phenomena.iter().filter(|item| item.scale == scale) {
        if let Some(extent) = phenomenon.spatial_extent {
            for axis in 0..3 {
                min[axis] = min[axis].min(extent.center[axis] - extent.radius);
                max[axis] = max[axis].max(extent.center[axis] + extent.radius);
            }
            found = true;
        }
    }
    for mesh in snapshot
        .spatial_geometry
        .iter()
        .filter(|mesh| mesh.scale == scale)
    {
        for point in &mesh.vertices {
            for axis in 0..3 {
                min[axis] = min[axis].min(point[axis]);
                max[axis] = max[axis].max(point[axis]);
            }
            found = true;
        }
    }
    found.then(|| {
        let center = std::array::from_fn(|axis| (min[axis] + max[axis]) * 0.5);
        let radius = (0..3)
            .map(|axis| (max[axis] - center[axis]).powi(2))
            .sum::<f64>()
            .sqrt()
            .max(1.0);
        (center, radius)
    })
}

pub fn scale_extent(snapshot: &UniverseSnapshot, scale: &str) -> Option<SpatialExtent> {
    let (center, radius) = scale_region(snapshot, scale)?;
    Some(SpatialExtent { center, radius })
}

pub fn scale_atlas_extent(snapshot: &UniverseSnapshot) -> Option<SpatialExtent> {
    let offsets = scale_chart_offsets(snapshot);
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    let mut found = false;
    for (scale, offset) in offsets {
        let Some((mut center, radius)) = scale_region(snapshot, &scale) else {
            continue;
        };
        center[0] += offset;
        for axis in 0..3 {
            min[axis] = min[axis].min(center[axis] - radius);
            max[axis] = max[axis].max(center[axis] + radius);
        }
        found = true;
    }
    if !found {
        return None;
    }
    let center = std::array::from_fn(|axis| (min[axis] + max[axis]) * 0.5);
    let radius = (0..3)
        .map(|axis| (max[axis] - center[axis]).powi(2))
        .sum::<f64>()
        .sqrt()
        .max(1.0);
    Some(SpatialExtent { center, radius })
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
                scale: Some(item.scale.clone()),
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
    let mut label = request.id().label().to_owned();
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
            let camera = camera_position.unwrap_or(boom_origin);
            if context.scale.as_deref() == Some("all") {
                let offsets = scale_chart_offsets(snapshot);
                let mut lines = Vec::new();
                for (scale, offset) in offsets {
                    let local_origin =
                        scale_region(snapshot, &scale).map_or(boom_origin, |(center, _)| center);
                    let local_camera = [camera[0] - offset, camera[1], camera[2]];
                    lines.extend(
                        crate::ui::viewport::world_grid_lines(local_origin, local_camera)
                            .into_iter()
                            .map(|mut line| {
                                line.start[0] += offset;
                                line.end[0] += offset;
                                line
                            }),
                    );
                }
                Dataset::CoordinateFrame(lines)
            } else {
                Dataset::CoordinateFrame(crate::ui::viewport::world_grid_lines(boom_origin, camera))
            }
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
        } => {
            let offsets =
                (context.scale.as_deref() == Some("all")).then(|| scale_chart_offsets(snapshot));
            let mut samples = vectors(snapshot, position_property_id, property_id)?;
            samples
                .retain(|sample| phenomenon_id.is_none_or(|id| sample.phenomenon_id == Some(id)));
            if let Some(offsets) = offsets {
                for sample in &mut samples {
                    sample.position[0] += sample
                        .scale
                        .as_deref()
                        .and_then(|scale| offsets.get(scale))
                        .copied()
                        .unwrap_or(0.0);
                }
            }
            Dataset::WorldVectors(samples)
        }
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
            let state = state.ok_or("Computed Field sampling needs a live Universe State")?;
            let mut vectors = Vec::new();
            let mut scalars = Vec::new();
            let all_scales = selected_address.is_none() && context.scale.as_deref() == Some("all");
            let scales = if all_scales {
                snapshot
                    .scale_contexts
                    .iter()
                    .filter(|scale| {
                        snapshot
                            .fields
                            .iter()
                            .any(|field| field.id == *field_id && field.scale == scale.scale)
                    })
                    .map(|scale| scale.scale.as_str())
                    .collect::<Vec<_>>()
            } else {
                vec![selected_address
                    .as_deref()
                    .or(context.scale.as_deref())
                    .unwrap_or("0")]
            };
            let offsets = all_scales.then(|| scale_chart_offsets(snapshot));
            let fallback_center = vector(&context.location).unwrap_or([0.0; 3]);
            for scale in scales {
                let region = scale_region(snapshot, scale);
                let center = region.map_or(fallback_center, |(center, _)| center);
                let radius = region.map(|(_, radius)| radius);
                let locations = sampling.locations(center, radius);
                let addresses = locations
                    .iter()
                    .map(|location| &location[..])
                    .collect::<Vec<_>>();
                let sampled = state
                    .sample_field_batch(field_id, scale, &addresses)
                    .map_err(|error| error.to_string())?;
                let offset = offsets
                    .as_ref()
                    .and_then(|offsets| offsets.get(scale))
                    .copied()
                    .unwrap_or(0.0);
                for (mut location, sample) in locations.into_iter().zip(sampled) {
                    location[0] += offset;
                    let result = sample.ok_or_else(|| {
                        format!("Field `{field_id}` has no representation at `{scale}`.")
                    });
                    let source = SourceIdentity::ComputedField {
                        field_id: field_id.into(),
                        address: scale.into(),
                    };
                    if matches!(request, ProviderRequest::ComputedVectors { .. }) {
                        vectors.push(WorldSample {
                            source,
                            phenomenon_id: None,
                            scale: Some(scale.into()),
                            position: location,
                            value: result.as_ref().map_err(Clone::clone).and_then(vec3),
                        });
                    } else {
                        scalars.push(WorldSample {
                            source,
                            phenomenon_id: None,
                            scale: Some(scale.into()),
                            position: location,
                            value: result.as_ref().map_err(Clone::clone).and_then(number),
                        });
                    }
                }
            }
            if matches!(request, ProviderRequest::ComputedVectors { .. }) {
                Dataset::WorldVectors(vectors)
            } else {
                Dataset::WorldScalars(scalars)
            }
        }
        ProviderRequest::Trajectories { phenomenon_id } => {
            let mut paths = trajectories(snapshot, phenomenon_id.or(context.selected_phenomenon));
            if context.scale.as_deref() == Some("all") {
                let offsets = scale_chart_offsets(snapshot);
                for path in &mut paths {
                    let offset = offsets.get(&path.snapshot.scale).copied().unwrap_or(0.0);
                    for point in &mut path.snapshot.points {
                        if let Some(x) = point.position.first_mut() {
                            *x += offset;
                        }
                    }
                }
            }
            Dataset::Trajectories(paths)
        }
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
