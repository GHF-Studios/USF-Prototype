//! Snapshot decoding lives here, never in spatial representations.
use super::*;
use crate::runtime::{
    InspectableValue, ObservationContext, RuntimeAccess, SpatialExtent, UniverseSnapshot,
};
use std::any::Any;
use std::collections::{HashMap, hash_map::DefaultHasher};
use std::fmt;
use std::hash::{Hash, Hasher};
use std::sync::Arc;
use usf_core::{AddressedPosition, LocalPosition, Scale, ScalePathAddress};

const MAX_SURFACE_TOPOLOGY_CACHE_ENTRIES: usize = 256;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum ProviderId {
    CoordinateFrame,
    StoredField,
    PhenomenonPoints,
    PhenomenonVectors,
    ComputedVectors,
    ComputedScalars,
    Trajectories,
    SpatialGeometry,
    Custom(String),
}
#[derive(Clone)]
pub struct ProviderDescriptor {
    pub id: ProviderId,
    pub category: ProviderCategory,
    pub choices: Arc<dyn Fn(&UniverseSnapshot) -> Vec<(String, ProviderRequest)> + Send + Sync>,
    pub default_in: ProviderDefault,
    pub visible_by_default: bool,
    pub resolve: Option<ProviderResolver>,
    pub controls: Option<ProviderControls>,
}

pub type ProviderResolver = fn(
    &UniverseSnapshot,
    &ObservationContext,
    &ProviderRequest,
    Option<[f64; 3]>,
    Option<&dyn RuntimeAccess>,
) -> Result<VisualizationData, String>;
pub type ProviderControls =
    fn(&mut egui::Ui, &UniverseSnapshot, &ObservationContext, &mut ProviderRequest);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProviderDefault {
    Universe,
    AllViews,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ProviderCategory {
    id: String,
    label: String,
}

impl ProviderCategory {
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
        }
    }

    pub fn label(&self) -> &str {
        &self.label
    }

    pub fn id(&self) -> &str {
        &self.id
    }
}

/// Providers are registered with the workbench, then queried for the choices
/// available in the current snapshot. The menu does not maintain a second
/// hand-written list of sources or categories.
#[derive(Default)]
pub struct ProviderRegistry {
    providers: Vec<ProviderDescriptor>,
    composite_grid_cache: std::sync::Mutex<Option<(u64, Arc<[WorldGridLine]>)>>,
    surface_topology_cache: std::sync::Mutex<HashMap<usize, (Arc<[[u32; 3]]>, Arc<[SurfaceEdge]>)>>,
}

impl ProviderRegistry {
    pub fn builtins() -> Self {
        let mut registry = Self::default();
        registry.register(ProviderDescriptor {
            id: ProviderId::CoordinateFrame,
            category: ProviderCategory::new("world", "World"),
            choices: Arc::new(crate::ui::visualization::provider_config::coordinate_frame_choices),
            default_in: ProviderDefault::AllViews,
            visible_by_default: true,
            resolve: None,
            controls: None,
        });
        registry.register(ProviderDescriptor {
            id: ProviderId::PhenomenonPoints,
            category: ProviderCategory::new("phenomena", "Phenomena"),
            choices: Arc::new(crate::ui::visualization::provider_config::phenomenon_point_choices),
            default_in: ProviderDefault::AllViews,
            visible_by_default: true,
            resolve: None,
            controls: None,
        });
        registry.register(ProviderDescriptor {
            id: ProviderId::PhenomenonVectors,
            category: ProviderCategory::new("phenomena", "Phenomena"),
            choices: Arc::new(crate::ui::visualization::provider_config::phenomenon_vector_choices),
            default_in: ProviderDefault::AllViews,
            visible_by_default: false,
            resolve: None,
            controls: None,
        });
        registry.register(ProviderDescriptor {
            id: ProviderId::ComputedVectors,
            category: ProviderCategory::new("fields", "Fields"),
            choices: Arc::new(crate::ui::visualization::provider_config::computed_vector_choices),
            default_in: ProviderDefault::Universe,
            visible_by_default: true,
            resolve: None,
            controls: None,
        });
        registry.register(ProviderDescriptor {
            id: ProviderId::ComputedScalars,
            category: ProviderCategory::new("fields", "Fields"),
            choices: Arc::new(crate::ui::visualization::provider_config::computed_scalar_choices),
            default_in: ProviderDefault::Universe,
            visible_by_default: true,
            resolve: None,
            controls: None,
        });
        registry.register(ProviderDescriptor {
            id: ProviderId::Trajectories,
            category: ProviderCategory::new("paths", "Paths"),
            choices: Arc::new(crate::ui::visualization::provider_config::trajectory_choices),
            default_in: ProviderDefault::AllViews,
            visible_by_default: true,
            resolve: None,
            controls: None,
        });
        registry.register(ProviderDescriptor {
            id: ProviderId::SpatialGeometry,
            category: ProviderCategory::new("geometry", "Geometry"),
            choices: Arc::new(crate::ui::visualization::provider_config::geometry_choices),
            default_in: ProviderDefault::AllViews,
            visible_by_default: true,
            resolve: None,
            controls: None,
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

    /// Registers a source with its own request type, controls, and resolver.
    /// Custom sources can provide any existing dataset contract; representation
    /// methods remain independently selected from the shared method registry.
    pub fn register_custom<T: Any + Clone + PartialEq + fmt::Debug + Send + Sync>(
        &mut self,
        id: impl Into<String>,
        category: ProviderCategory,
        label: impl Into<String>,
        kind: DatasetKind,
        choices: fn(&UniverseSnapshot) -> Vec<(String, T)>,
        resolve: ProviderResolver,
        controls: ProviderControls,
        default_in: ProviderDefault,
        visible_by_default: bool,
    ) {
        let id = id.into();
        let provider_id = ProviderId::Custom(id.clone());
        let label = label.into();
        let choices = move |snapshot: &UniverseSnapshot| {
            choices(snapshot)
                .into_iter()
                .map(|(choice, config)| {
                    let label = if choice.is_empty() {
                        label.clone()
                    } else {
                        format!("{} · {choice}", label)
                    };
                    (
                        choice,
                        ProviderRequest::custom(id.clone(), label, kind, config),
                    )
                })
                .collect()
        };
        self.register(ProviderDescriptor {
            id: provider_id,
            category,
            choices: Arc::new(choices),
            default_in,
            visible_by_default,
            resolve: Some(resolve),
            controls: Some(controls),
        });
    }

    pub fn categories(&self) -> Vec<ProviderCategory> {
        let mut categories = Vec::new();
        for provider in &self.providers {
            if !categories
                .iter()
                .any(|seen: &ProviderCategory| seen.id == provider.category.id)
            {
                categories.push(provider.category.clone());
            }
        }
        categories
    }

    pub fn get(&self, id: &ProviderId) -> Option<&ProviderDescriptor> {
        self.providers.iter().find(|provider| &provider.id == id)
    }

    pub fn provide(
        &self,
        snapshot: &UniverseSnapshot,
        context: &ObservationContext,
        request: &ProviderRequest,
    ) -> Result<VisualizationData, String> {
        self.provide_with_camera(snapshot, context, request, None, None)
    }

    pub fn provide_with_camera(
        &self,
        snapshot: &UniverseSnapshot,
        context: &ObservationContext,
        request: &ProviderRequest,
        camera_position: Option<[f64; 3]>,
        state: Option<&dyn RuntimeAccess>,
    ) -> Result<VisualizationData, String> {
        if let ProviderRequest::Custom { provider_id, .. } = request {
            let descriptor = self
                .get(&ProviderId::Custom(provider_id.clone()))
                .ok_or_else(|| {
                    format!("Visualization provider `{provider_id}` is not registered.")
                })?;
            let resolve = descriptor
                .resolve
                .ok_or_else(|| format!("Provider `{provider_id}` has no resolver."))?;
            return resolve(snapshot, context, request, camera_position, state);
        }
        provide_with_camera(
            snapshot,
            context,
            request,
            camera_position,
            state,
            Some(&self.composite_grid_cache),
            Some(&self.surface_topology_cache),
            None,
        )
    }

    fn provide_in_addressed_view(
        &self,
        snapshot: &UniverseSnapshot,
        context: &ObservationContext,
        request: &ProviderRequest,
        camera_position: [f64; 3],
        state: &dyn RuntimeAccess,
        focus_address: &ScalePathAddress,
    ) -> Result<VisualizationData, String> {
        if let ProviderRequest::Custom { .. } = request {
            return self.provide_with_camera(
                snapshot,
                context,
                request,
                Some(camera_position),
                Some(state),
            );
        }
        provide_with_camera(
            snapshot,
            context,
            request,
            Some(camera_position),
            Some(state),
            Some(&self.composite_grid_cache),
            Some(&self.surface_topology_cache),
            Some(focus_address),
        )
    }

    pub fn draw_source_controls(
        &self,
        ui: &mut egui::Ui,
        request: &mut ProviderRequest,
        snapshot: &UniverseSnapshot,
        observation: &ObservationContext,
    ) {
        if let ProviderRequest::Custom { provider_id, .. } = request {
            if let Some(controls) = self
                .get(&ProviderId::Custom(provider_id.clone()))
                .and_then(|provider| provider.controls)
            {
                controls(ui, snapshot, observation, request);
            }
        } else {
            crate::ui::visualization::provider_config::draw_source_controls(
                ui,
                request,
                snapshot,
                observation,
            );
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = &ProviderDescriptor> {
        self.providers.iter()
    }
}

impl ProviderId {
    pub fn label(&self) -> String {
        match self {
            Self::CoordinateFrame => "World".into(),
            Self::StoredField => "Stored values".into(),
            Self::PhenomenonPoints => "Phenomenon positions".into(),
            Self::PhenomenonVectors => "Phenomenon vectors".into(),
            Self::ComputedVectors => "Vector Field".into(),
            Self::ComputedScalars => "Scalar Field".into(),
            Self::Trajectories => "Trajectories".into(),
            Self::SpatialGeometry => "Spatial geometry".into(),
            Self::Custom(id) => id.clone(),
        }
    }
}
/// A custom source configuration stored with a viewport layer.
///
/// The UI crate clones this value when a view is copied and compares it when
/// checking whether a layer still matches its data. Provider code accesses its
/// own concrete configuration through [`ProviderRequest::custom_config`] and
/// [`ProviderRequest::custom_config_mut`].
trait CloneProviderConfig: Any + fmt::Debug + Send + Sync {
    fn clone_box(&self) -> Box<dyn CloneProviderConfig>;
    fn as_any(&self) -> &dyn Any;
    fn as_any_mut(&mut self) -> &mut dyn Any;
    fn equals(&self, other: &dyn CloneProviderConfig) -> bool;
}

impl<T> CloneProviderConfig for T
where
    T: Any + Clone + PartialEq + fmt::Debug + Send + Sync,
{
    fn clone_box(&self) -> Box<dyn CloneProviderConfig> {
        Box::new(self.clone())
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
    fn equals(&self, other: &dyn CloneProviderConfig) -> bool {
        other.as_any().downcast_ref::<T>() == Some(self)
    }
}

pub struct ProviderConfig(Box<dyn CloneProviderConfig>);

impl ProviderConfig {
    fn new<T>(config: T) -> Self
    where
        T: Any + Clone + PartialEq + fmt::Debug + Send + Sync,
    {
        Self(Box::new(config))
    }

    pub fn get<T: Any>(&self) -> Option<&T> {
        self.0.as_any().downcast_ref()
    }
    pub fn get_mut<T: Any>(&mut self) -> Option<&mut T> {
        self.0.as_any_mut().downcast_mut()
    }
}

impl Clone for ProviderConfig {
    fn clone(&self) -> Self {
        Self(self.0.clone_box())
    }
}
impl fmt::Debug for ProviderConfig {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}
impl PartialEq for ProviderConfig {
    fn eq(&self, other: &Self) -> bool {
        self.0.equals(other.0.as_ref())
    }
}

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
    Custom {
        provider_id: String,
        label: String,
        kind: DatasetKind,
        config: ProviderConfig,
    },
}
impl ProviderRequest {
    fn custom<T>(provider_id: String, label: String, kind: DatasetKind, config: T) -> Self
    where
        T: Any + Clone + PartialEq + fmt::Debug + Send + Sync,
    {
        Self::Custom {
            provider_id,
            label,
            kind,
            config: ProviderConfig::new(config),
        }
    }

    pub fn custom_config<T: Any>(&self) -> Option<&T> {
        match self {
            Self::Custom { config, .. } => config.get(),
            _ => None,
        }
    }
    pub fn custom_config_mut<T: Any>(&mut self) -> Option<&mut T> {
        match self {
            Self::Custom { config, .. } => config.get_mut(),
            _ => None,
        }
    }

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
            Self::Custom { provider_id, .. } => ProviderId::Custom(provider_id.clone()),
        }
    }
    pub fn kind(&self) -> DatasetKind {
        match self {
            Self::CoordinateFrame => DatasetKind::CoordinateFrame,
            Self::StoredField { .. } => DatasetKind::StoredValues,
            Self::PhenomenonPoints { .. } => DatasetKind::WorldPoints,
            Self::PhenomenonVectors { .. } | Self::ComputedVectors { .. } => {
                DatasetKind::WorldVectors
            }
            Self::ComputedScalars { .. } => DatasetKind::WorldScalars,
            Self::Trajectories { .. } => DatasetKind::Trajectories,
            Self::SpatialGeometry => DatasetKind::SpatialGeometry,
            Self::Custom { kind, .. } => *kind,
        }
    }

    pub fn label(&self) -> String {
        match self {
            Self::Custom { label, .. } => label.clone(),
            _ => self.id().label(),
        }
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
    let mut points = Vec::new();
    for item in &snapshot.phenomena {
        let Some(property) = item
            .properties
            .iter()
            .find(|property| property.id == property_id)
        else {
            continue;
        };
        let Ok(position) = vec3(&property.value) else {
            continue;
        };
        for model in snapshot
            .phenomenon_models
            .iter()
            .filter(|model| model.phenomenon_id == item.id)
        {
            points.push(WorldPoint {
                source: SourceIdentity::PhenomenonProperty {
                    phenomenon_id: item.id,
                    property_id: property_id.into(),
                },
                phenomenon_id: Some(item.id),
                realization_id: Some(model.realization_id),
                scale: model.scale.clone(),
                position,
                radius: model.spatial_extent.map(|extent| extent.radius),
                weight: None,
                label: item.name.clone(),
            });
        }
    }
    Ok(points)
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

/// Build a view-only projection for one scale-local geometry snapshot. In a
/// composite observation, authored realization mappings are followed toward
/// their coarser target charts. Unmapped chart groups retain an inspection
/// offset rather than being presented as physically connected.
pub fn geometry_projection(
    snapshot: &UniverseSnapshot,
    geometry: &SpatialGeometrySnapshot,
    composite: bool,
) -> GeometryViewProjection {
    geometry_projection_at_anchor(
        snapshot,
        geometry,
        composite,
        snapshot.selected_scale.as_deref(),
    )
}

/// Build a view-only projection using the camera's live scale as the
/// composite anchor. A composite observation deliberately does not choose a
/// scale itself, so `snapshot.selected_scale` is not reliable for a camera
/// that has crossed scale boundaries since the observation was created.
pub fn geometry_projection_at_anchor(
    snapshot: &UniverseSnapshot,
    geometry: &SpatialGeometrySnapshot,
    composite: bool,
    anchor_scale: Option<&str>,
) -> GeometryViewProjection {
    if composite {
        if let Some(anchor_scale) = anchor_scale
            .or(snapshot.selected_scale.as_deref())
            .or_else(|| snapshot.scales.first().map(String::as_str))
        {
            return scale_projection_to_anchor(snapshot, geometry, anchor_scale);
        }
    }
    let root_realization = geometry
        .realization_id
        .and_then(|id| root_realization(snapshot, id));
    scale_projection_from_root(snapshot, &geometry.scale, composite, root_realization)
}

fn scale_projection_to_anchor(
    snapshot: &UniverseSnapshot,
    geometry: &SpatialGeometrySnapshot,
    anchor_scale: &str,
) -> GeometryViewProjection {
    let mut projection = GeometryViewProjection {
        linear: identity_basis(),
        translation: [0.0; 3],
        steps: Vec::new(),
        draw_order: 0,
        visible: true,
        omission_reason: None,
    };
    let Some(source) = geometry.realization_id else {
        return invisible_projection("Geometry has no realization identity.");
    };
    let Some(anchor) = snapshot
        .phenomenon_models
        .iter()
        .find(|candidate| candidate.scale == anchor_scale)
        .map(|candidate| candidate.realization_id)
    else {
        return invisible_projection("The selected scale has no observed realization.");
    };
    if source == anchor {
        return projection;
    }

    // Composite observations also include the immediate finer model. Its
    // relation points from child (source) to parent (target), so map it into
    // the anchor by walking that direction directly. The ancestor walk below
    // intentionally does the opposite: it starts at the anchor and reverses
    // each parent-to-child mapping.
    if let Some(descendant) = projection_from_descendant(snapshot, source, anchor) {
        return descendant;
    }

    // Walk from the selected realization toward its ancestors, then reverse
    // the bounded chart transforms. Keeping each step separate preserves the
    // selected chart around 0 even after 70 radix-10 rebases; one composed
    // f64 affine transform would lose those offsets when added to its parent
    // translation near 0.5.
    let mut current = anchor;
    let mut visited = std::collections::BTreeSet::new();
    let mut inverse_steps = Vec::new();
    while current != source {
        if !visited.insert(current) {
            return invisible_projection("Realization mapping contains a cycle.");
        }
        let Some(mapping) = snapshot
            .realization_relations
            .iter()
            .find(|mapping| mapping.source == current)
        else {
            return invisible_projection("No realization path connects this scale to the anchor.");
        };
        let Some(_) = snapshot
            .phenomenon_models
            .iter()
            .find(|candidate| candidate.realization_id == mapping.source)
        else {
            return invisible_projection("A mapped source model is absent from the view.");
        };
        // A realization's chart is always the full normalized unit cube.
        // `local_bounds` describes only where this model's geometry happens
        // to occupy that chart; using it here stretches partial edge cells to
        // fill their parent region and compounds the distortion at each scale.
        let source_center = [0.5_f64; 3];
        let source_half_extent = [0.5_f64; 3];
        let (Some(target_center), Some(target_half_extent), Some(basis)) = (
            mapping.source_region_center,
            mapping.source_region_half_extent,
            mapping.source_basis_in_target,
        ) else {
            return invisible_projection("Realization mapping has no bounded target region.");
        };
        if target_center.iter().any(|value| !value.is_finite())
            || target_half_extent
                .iter()
                .any(|value| !value.is_finite() || *value <= 0.0)
            || source_half_extent
                .iter()
                .any(|value| !value.is_finite() || *value <= 0.0)
            || basis.iter().flatten().any(|value| !value.is_finite())
        {
            return invisible_projection("Realization mapping contains invalid chart values.");
        }
        let forward = std::array::from_fn(|row| {
            std::array::from_fn(|column| {
                basis[row][column] * target_half_extent[column] / source_half_extent[column]
            })
        });
        let transformed_source_center = apply_linear(forward, source_center);
        let forward_translation =
            std::array::from_fn(|axis| target_center[axis] - transformed_source_center[axis]);
        let Some(inverse) = inverse_linear(forward) else {
            return invisible_projection("Realization mapping cannot be inverted.");
        };
        let inverse_translation = apply_linear(inverse, forward_translation).map(|value| -value);
        let diagonal_scale = (inverse[0][1] == 0.0
            && inverse[0][2] == 0.0
            && inverse[1][0] == 0.0
            && inverse[1][2] == 0.0
            && inverse[2][0] == 0.0
            && inverse[2][1] == 0.0)
            .then(|| [inverse[0][0], inverse[1][1], inverse[2][2]]);
        inverse_steps.push(crate::ui::visualization::ProjectionStep {
            linear: inverse,
            diagonal_scale,
            translation: inverse_translation,
        });
        current = mapping.target;
    }
    inverse_steps.reverse();
    projection.draw_order = -(inverse_steps.len() as i32);
    projection.steps = inverse_steps;
    projection
}

fn projection_from_descendant(
    snapshot: &UniverseSnapshot,
    source: usf_core::phenomenon::RealizationId,
    anchor: usf_core::phenomenon::RealizationId,
) -> Option<GeometryViewProjection> {
    let mut current = source;
    let mut visited = std::collections::BTreeSet::new();
    let mut steps = Vec::new();
    while current != anchor {
        if !visited.insert(current) {
            return None;
        }
        let mapping = snapshot
            .realization_relations
            .iter()
            .find(|mapping| mapping.source == current)?;
        let (Some(center), Some(half_extent), Some(basis)) = (
            mapping.source_region_center,
            mapping.source_region_half_extent,
            mapping.source_basis_in_target,
        ) else {
            return None;
        };
        if center.iter().any(|value| !value.is_finite())
            || half_extent
                .iter()
                .any(|value| !value.is_finite() || *value <= 0.0)
            || basis.iter().flatten().any(|value| !value.is_finite())
        {
            return None;
        }

        // The realization chart is the unit cube. Map its center and basis
        // into the addressed region of its parent, keeping each scale-local
        // step separate so deep paths never collapse into a global float.
        let linear = std::array::from_fn(|row| {
            std::array::from_fn(|column| basis[row][column] * half_extent[column] * 2.0)
        });
        let transformed_center = apply_linear(linear, [0.5; 3]);
        let translation = std::array::from_fn(|axis| center[axis] - transformed_center[axis]);
        let diagonal_scale = (linear[0][1] == 0.0
            && linear[0][2] == 0.0
            && linear[1][0] == 0.0
            && linear[1][2] == 0.0
            && linear[2][0] == 0.0
            && linear[2][1] == 0.0)
            .then(|| [linear[0][0], linear[1][1], linear[2][2]]);
        steps.push(crate::ui::visualization::ProjectionStep {
            linear,
            diagonal_scale,
            translation,
        });
        current = mapping.target;
    }
    Some(GeometryViewProjection {
        linear: identity_basis(),
        translation: [0.0; 3],
        draw_order: steps.len() as i32,
        steps,
        visible: true,
        omission_reason: None,
    })
}

fn invisible_projection(reason: &str) -> GeometryViewProjection {
    GeometryViewProjection {
        linear: identity_basis(),
        translation: [0.0; 3],
        steps: Vec::new(),
        draw_order: 0,
        visible: false,
        omission_reason: Some(reason.into()),
    }
}

fn phenomenon_projection(
    snapshot: &UniverseSnapshot,
    phenomenon_id: PhenomenonId,
    realization_id: Option<usf_core::phenomenon::RealizationId>,
    scale: &str,
    composite: bool,
    anchor_scale: Option<&str>,
) -> GeometryViewProjection {
    let realization_id = realization_id.or_else(|| {
        snapshot
            .phenomenon_models
            .iter()
            .find(|model| model.phenomenon_id == phenomenon_id && model.scale == scale)
            .map(|model| model.realization_id)
    });
    realization_id.map_or_else(
        || scale_projection_at_anchor(snapshot, scale, composite, anchor_scale),
        |realization_id| {
            scale_projection_for_realization(snapshot, realization_id, composite, anchor_scale)
        },
    )
}

pub fn scale_projection(
    snapshot: &UniverseSnapshot,
    scale: &str,
    composite: bool,
) -> GeometryViewProjection {
    scale_projection_at_anchor(snapshot, scale, composite, None)
}

fn scale_projection_at_anchor(
    snapshot: &UniverseSnapshot,
    scale: &str,
    composite: bool,
    anchor_scale: Option<&str>,
) -> GeometryViewProjection {
    if !composite {
        return GeometryViewProjection {
            linear: identity_basis(),
            translation: [0.0; 3],
            steps: Vec::new(),
            draw_order: 0,
            visible: true,
            omission_reason: None,
        };
    }
    snapshot
        .phenomenon_models
        .iter()
        .find(|model| model.scale == scale)
        .map(|model| model.realization_id)
        .map_or_else(
            || invisible_projection("This scale has no observed Phenomenon Model."),
            |realization| {
                scale_projection_for_realization(snapshot, realization, composite, anchor_scale)
            },
        )
}

fn scale_projection_for_realization(
    snapshot: &UniverseSnapshot,
    realization: usf_core::phenomenon::RealizationId,
    composite: bool,
    anchor_scale: Option<&str>,
) -> GeometryViewProjection {
    if !composite {
        return GeometryViewProjection {
            linear: identity_basis(),
            translation: [0.0; 3],
            steps: Vec::new(),
            draw_order: 0,
            visible: true,
            omission_reason: None,
        };
    }
    let Some(anchor_scale) = anchor_scale.or(snapshot.selected_scale.as_deref()) else {
        return invisible_projection("Composite view has no active scale anchor.");
    };
    let Some(model) = snapshot
        .phenomenon_models
        .iter()
        .find(|model| model.realization_id == realization)
    else {
        return invisible_projection("Phenomenon Model is absent from this observation.");
    };
    let Some(bounds) = model.local_bounds else {
        return invisible_projection("Phenomenon Model has no local chart bounds.");
    };
    let geometry = SpatialGeometrySnapshot {
        phenomenon_id: model.phenomenon_id,
        realization_id: Some(model.realization_id),
        realization_address: None,
        scale: model.scale.clone(),
        name: String::new(),
        local_bounds: Some(bounds),
        sampling_divisions: None,
        vertices: Arc::from([]),
        triangles: Arc::from([]),
        vertex_colors: Arc::from([]),
        parent_morph: None,
        child_transition_strip: None,
    };
    scale_projection_to_anchor(snapshot, &geometry, anchor_scale)
}

fn root_realization(
    snapshot: &UniverseSnapshot,
    realization_id: usf_core::phenomenon::RealizationId,
) -> Option<usf_core::phenomenon::RealizationId> {
    let mut current = snapshot
        .phenomenon_models
        .iter()
        .find(|model| model.realization_id == realization_id)?;
    let mut visited = std::collections::BTreeSet::new();
    loop {
        if !visited.insert(current.realization_id) {
            return None;
        }
        let Some(parent_id) = snapshot
            .realization_relations
            .iter()
            .find(|relation| relation.source == current.realization_id)
            .map(|relation| relation.target)
        else {
            return Some(current.realization_id);
        };
        current = snapshot
            .phenomenon_models
            .iter()
            .find(|model| model.realization_id == parent_id)?;
    }
}

fn scale_projection_from_root(
    snapshot: &UniverseSnapshot,
    scale: &str,
    composite: bool,
    root: Option<usf_core::phenomenon::RealizationId>,
) -> GeometryViewProjection {
    let mut projection = GeometryViewProjection {
        linear: identity_basis(),
        translation: [0.0; 3],
        steps: Vec::new(),
        draw_order: 0,
        visible: true,
        omission_reason: None,
    };
    if !composite {
        return projection;
    }
    let Some(root) = root else {
        if let Some(offset) = scale_chart_offsets(snapshot).get(scale).copied() {
            projection.translation[0] = offset;
            projection.omission_reason = Some(
                "No realization mapping is exposed; shown in local-chart inspection layout.".into(),
            );
        } else {
            projection.visible = false;
            projection.omission_reason =
                Some("This scale has no observed spatial realization.".into());
        }
        return projection;
    };

    let connected = snapshot
        .realization_relations
        .iter()
        .any(|mapping| mapping.source == root || mapping.target == root);
    if !connected && snapshot.scale_contexts.len() > 1 {
        projection.translation[0] = scale_chart_offsets(snapshot)
            .get(scale)
            .copied()
            .unwrap_or(0.0);
        projection.omission_reason =
            Some("This chart has no authored realization mapping; shown separately.".into());
        return projection;
    }

    let mut current = root;
    let mut visited = std::collections::BTreeSet::new();
    while let Some(mapping) = snapshot
        .realization_relations
        .iter()
        .find(|mapping| mapping.source == current)
    {
        if !visited.insert(current) {
            projection.visible = false;
            projection.omission_reason = Some("Realization mapping contains a cycle.".into());
            return projection;
        }
        let Some(_) = snapshot
            .phenomenon_models
            .iter()
            .find(|model| model.realization_id == mapping.source)
        else {
            projection.visible = false;
            projection.omission_reason =
                Some("Mapped source realization is absent from the observation.".into());
            return projection;
        };
        // Map the whole source chart, never its clipped physical geometry.
        // A partial mesh is not a coordinate frame.
        let source_center = [0.5_f64; 3];
        let source_half_extent = [0.5_f64; 3];
        let (Some(target_center), Some(target_half_extent), Some(basis)) = (
            mapping.source_region_center,
            mapping.source_region_half_extent,
            mapping.source_basis_in_target,
        ) else {
            projection.visible = false;
            projection.omission_reason =
                Some("Realization mapping has no bounded target region.".into());
            return projection;
        };
        if target_half_extent
            .iter()
            .any(|value| !value.is_finite() || *value <= 0.0)
            || source_half_extent
                .iter()
                .any(|value| !value.is_finite() || *value <= 0.0)
            || target_center.iter().any(|value| !value.is_finite())
            || basis.iter().flatten().any(|value| !value.is_finite())
        {
            projection.visible = false;
            projection.omission_reason =
                Some("Realization mapping cannot be represented finitely.".into());
            return projection;
        }
        let step_linear: [[f64; 3]; 3] = std::array::from_fn(|row| {
            std::array::from_fn(|column| {
                basis[row][column] * target_half_extent[column] / source_half_extent[column]
            })
        });
        let transformed_source_center = apply_linear(step_linear, source_center);
        let step_translation: [f64; 3] =
            std::array::from_fn(|axis| target_center[axis] - transformed_source_center[axis]);
        let transformed_translation = apply_linear(step_linear, projection.translation);
        projection.translation =
            std::array::from_fn(|axis| transformed_translation[axis] + step_translation[axis]);
        projection.linear = multiply_linear(step_linear, projection.linear);
        if projection
            .linear
            .iter()
            .flatten()
            .any(|value| !value.is_finite())
            || projection
                .translation
                .iter()
                .any(|value| !value.is_finite())
        {
            projection.visible = false;
            projection.omission_reason =
                Some("Projected geometry is outside finite view coordinates.".into());
            return projection;
        }
        projection.draw_order += 1;
        current = mapping.target;
    }

    // A realization can be attached to a non-root identity. The root chart
    // mapping applies equally to every participant in that scale-local chart.
    if projection
        .linear
        .iter()
        .flatten()
        .any(|value| !value.is_finite())
        || projection
            .translation
            .iter()
            .any(|value| !value.is_finite())
    {
        projection.visible = false;
        projection.omission_reason =
            Some("Projected geometry is outside finite view coordinates.".into());
    }
    projection
}

fn identity_basis() -> [[f64; 3]; 3] {
    [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]
}

fn apply_linear(linear: [[f64; 3]; 3], point: [f64; 3]) -> [f64; 3] {
    std::array::from_fn(|row| {
        (0..3)
            .map(|column| linear[row][column] * point[column])
            .sum()
    })
}

fn multiply_linear(a: [[f64; 3]; 3], b: [[f64; 3]; 3]) -> [[f64; 3]; 3] {
    std::array::from_fn(|row| {
        std::array::from_fn(|column| (0..3).map(|inner| a[row][inner] * b[inner][column]).sum())
    })
}

fn inverse_linear(linear: [[f64; 3]; 3]) -> Option<[[f64; 3]; 3]> {
    let [[a, b, c], [d, e, f], [g, h, i]] = linear;
    let determinant = a * (e * i - f * h) - b * (d * i - f * g) + c * (d * h - e * g);
    if !determinant.is_finite() || determinant.abs() <= f64::MIN_POSITIVE {
        return None;
    }
    let inverse = [
        [e * i - f * h, c * h - b * i, b * f - c * e],
        [f * g - d * i, a * i - c * g, c * d - a * f],
        [d * h - e * g, b * g - a * h, a * e - b * d],
    ]
    .map(|row| row.map(|value| value / determinant));
    inverse
        .iter()
        .flatten()
        .all(|value| value.is_finite())
        .then_some(inverse)
}

fn scale_region(snapshot: &UniverseSnapshot, scale: &str) -> Option<([f64; 3], f64)> {
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    let mut found = false;
    for phenomenon in snapshot
        .phenomenon_models
        .iter()
        .filter(|item| item.scale == scale)
    {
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
        for point in mesh.vertices.iter() {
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

pub fn scale_composite_extent(snapshot: &UniverseSnapshot) -> Option<SpatialExtent> {
    let anchor_scale = snapshot
        .selected_scale
        .as_deref()
        .or_else(|| snapshot.scales.first().map(String::as_str));
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    let mut found = false;
    for geometry in snapshot
        .spatial_geometry
        .iter()
        .filter(|geometry| anchor_scale.is_none_or(|anchor| geometry.scale == anchor))
    {
        let projection = geometry_projection_at_anchor(snapshot, geometry, true, anchor_scale);
        if !projection.visible {
            continue;
        }
        let mut projected_any = false;
        for point in geometry.vertices.iter() {
            let Some(point) = projection.point(*point) else {
                continue;
            };
            projected_any = true;
            for axis in 0..3 {
                min[axis] = min[axis].min(point[axis]);
                max[axis] = max[axis].max(point[axis]);
            }
        }
        found |= projected_any;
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
    let mut samples = Vec::new();
    for item in &snapshot.phenomena {
        let position = item
            .properties
            .iter()
            .find(|property| property.id == position_property_id);
        let value = item
            .properties
            .iter()
            .find(|property| property.id == value_property_id);
        let (Some(position), Some(value)) = (position, value) else {
            continue;
        };
        let (Ok(position), Ok(value)) = (vec3(&position.value), vec3(&value.value)) else {
            continue;
        };
        for model in snapshot
            .phenomenon_models
            .iter()
            .filter(|model| model.phenomenon_id == item.id)
        {
            samples.push(WorldSample {
                source: SourceIdentity::PhenomenonProperty {
                    phenomenon_id: item.id,
                    property_id: value_property_id.into(),
                },
                phenomenon_id: Some(item.id),
                realization_id: Some(model.realization_id),
                scale: Some(model.scale.clone()),
                position,
                value: Ok(value),
            });
        }
    }
    Ok(samples)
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
    provide_with_camera(snapshot, context, request, None, None, None, None, None)
}

pub fn provide_for_view(
    registry: &ProviderRegistry,
    snapshot: &UniverseSnapshot,
    context: &ObservationContext,
    request: &ProviderRequest,
    camera_position: [f64; 3],
    state: &dyn RuntimeAccess,
    focus_address: &ScalePathAddress,
) -> Result<VisualizationData, String> {
    registry.provide_in_addressed_view(
        snapshot,
        context,
        request,
        camera_position,
        state,
        focus_address,
    )
}

fn build_surface_topology(geometry: &SpatialGeometrySnapshot) -> Arc<[SurfaceEdge]> {
    #[derive(Default)]
    struct AdjacentTriangles {
        inline: [u32; 2],
        inline_len: usize,
        additional: Vec<u32>,
    }

    impl AdjacentTriangles {
        fn push(&mut self, triangle: u32) {
            if self.inline_len < self.inline.len() {
                self.inline[self.inline_len] = triangle;
                self.inline_len += 1;
            } else {
                self.additional.push(triangle);
            }
        }

        fn finish(self, vertices: [u32; 2]) -> SurfaceEdge {
            SurfaceEdge {
                vertices,
                adjacent: self.inline,
                adjacent_count: self.inline_len as u8,
                additional_adjacent: (!self.additional.is_empty())
                    .then(|| Arc::from(self.additional)),
            }
        }
    }

    let mut edges = HashMap::<(u32, u32), AdjacentTriangles>::with_capacity(
        geometry.triangles.len().saturating_mul(2),
    );
    for (triangle_index, [a, b, c]) in geometry.triangles.iter().copied().enumerate() {
        let triangle_index = u32::try_from(triangle_index).expect("triangle index fits u32");
        for (start, end) in [(a, b), (b, c), (c, a)] {
            let key = if start <= end {
                (start, end)
            } else {
                (end, start)
            };
            edges.entry(key).or_default().push(triangle_index);
        }
    }
    let mut edges = edges.into_iter().collect::<Vec<_>>();
    edges.sort_unstable_by_key(|((start, end), _)| (*start, *end));
    Arc::from(
        edges
            .into_iter()
            .map(|((start, end), adjacent)| adjacent.finish([start, end]))
            .collect::<Vec<_>>(),
    )
}

fn topology_for(
    cache: &std::sync::Mutex<HashMap<usize, (Arc<[[u32; 3]]>, Arc<[SurfaceEdge]>)>>,
    geometry: &SpatialGeometrySnapshot,
) -> Arc<[SurfaceEdge]> {
    let source_key = Arc::as_ptr(&geometry.triangles) as *const () as usize;
    let mut cache = cache.lock().expect("surface topology cache lock");
    if let Some((source, topology)) = cache.get(&source_key) {
        if Arc::ptr_eq(source, &geometry.triangles) {
            return Arc::clone(topology);
        }
    }
    let topology = build_surface_topology(geometry);
    if cache.len() >= MAX_SURFACE_TOPOLOGY_CACHE_ENTRIES {
        if let Some(key) = cache.keys().next().copied() {
            cache.remove(&key);
        }
    }
    cache.insert(
        source_key,
        (Arc::clone(&geometry.triangles), Arc::clone(&topology)),
    );
    topology
}

fn provide_with_camera(
    snapshot: &UniverseSnapshot,
    context: &ObservationContext,
    request: &ProviderRequest,
    camera_position: Option<[f64; 3]>,
    state: Option<&dyn RuntimeAccess>,
    composite_grid_cache: Option<&std::sync::Mutex<Option<(u64, Arc<[WorldGridLine]>)>>>,
    surface_topology_cache: Option<
        &std::sync::Mutex<HashMap<usize, (Arc<[[u32; 3]]>, Arc<[SurfaceEdge]>)>>,
    >,
    focus_address: Option<&ScalePathAddress>,
) -> Result<VisualizationData, String> {
    let mut label = request.label();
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
            if context.is_composite() {
                let anchor_scale =
                    focus_address.map(|address| address.scale().exponent().to_string());
                let anchor_scale = anchor_scale
                    .as_deref()
                    .or(context.scale.specific())
                    .or(snapshot.selected_scale.as_deref())
                    .unwrap_or("0");
                let anchor_exponent = anchor_scale
                    .parse::<i8>()
                    .ok()
                    .and_then(Scale::new)
                    .unwrap_or(Scale::ZERO);
                let focus_address = focus_address
                    .cloned()
                    .unwrap_or_else(|| ScalePathAddress::root(Scale::COARSEST));
                let observer = LocalPosition::new(boom_origin)
                    .ok()
                    .and_then(|local| AddressedPosition::new(focus_address.clone(), local).ok())
                    .and_then(|position| position.at_scale(anchor_exponent).ok())
                    .or_else(|| {
                        let local = LocalPosition::new([0.5; 3]).ok()?;
                        AddressedPosition::root(Scale::COARSEST, [0; 3], local)
                            .ok()?
                            .at_scale(anchor_exponent)
                            .ok()
                    })
                    .expect("fixed scale ladder always has a coarse-root observer address");
                let key = composite_grid_cache_key(
                    snapshot,
                    anchor_scale,
                    boom_origin,
                    camera,
                    observer.address(),
                );
                let lines = if let Some(cache) = composite_grid_cache {
                    let mut cache = cache.lock().expect("composite grid cache lock");
                    if let Some((cached_key, lines)) = cache.as_ref() {
                        if *cached_key == key {
                            Arc::clone(lines)
                        } else {
                            let lines = Arc::from(build_composite_grid(
                                snapshot,
                                anchor_scale,
                                boom_origin,
                                camera,
                                &observer,
                            ));
                            *cache = Some((key, Arc::clone(&lines)));
                            lines
                        }
                    } else {
                        let lines = Arc::from(build_composite_grid(
                            snapshot,
                            anchor_scale,
                            boom_origin,
                            camera,
                            &observer,
                        ));
                        *cache = Some((key, Arc::clone(&lines)));
                        lines
                    }
                } else {
                    Arc::from(build_composite_grid(
                        snapshot,
                        anchor_scale,
                        boom_origin,
                        camera,
                        &observer,
                    ))
                };
                Dataset::CoordinateFrame(lines)
            } else {
                Dataset::CoordinateFrame(Arc::from(crate::ui::viewport::world_grid_lines(
                    boom_origin,
                    camera,
                )))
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
            let composite = context.is_composite();
            let anchor_scale = focus_address.map(|address| address.scale().exponent().to_string());
            Dataset::WorldPoints(
                points(snapshot, property_id)?
                    .into_iter()
                    .filter(|point| phenomenon_id.is_none_or(|id| point.phenomenon_id == Some(id)))
                    .filter_map(|mut point| {
                        if composite {
                            let projection = point
                                .phenomenon_id
                                .map(|id| {
                                    phenomenon_projection(
                                        snapshot,
                                        id,
                                        point.realization_id,
                                        &point.scale,
                                        true,
                                        anchor_scale.as_deref(),
                                    )
                                })
                                .unwrap_or_else(|| {
                                    scale_projection_at_anchor(
                                        snapshot,
                                        &point.scale,
                                        true,
                                        anchor_scale.as_deref(),
                                    )
                                });
                            point.position = projection.point(point.position)?;
                            if let Some(radius) = point.radius {
                                let largest_axis = (0..3)
                                    .map(|column| {
                                        (0..3)
                                            .map(|row| projection.linear[row][column].powi(2))
                                            .sum::<f64>()
                                            .sqrt()
                                    })
                                    .fold(0.0_f64, f64::max);
                                point.radius = Some(radius * largest_axis);
                            }
                        }
                        Some(point)
                    })
                    .collect(),
            )
        }
        ProviderRequest::PhenomenonVectors {
            position_property_id,
            property_id,
            phenomenon_id,
        } => {
            let composite = context.is_composite();
            let anchor_scale = focus_address.map(|address| address.scale().exponent().to_string());
            let mut samples = vectors(snapshot, position_property_id, property_id)?;
            samples
                .retain(|sample| phenomenon_id.is_none_or(|id| sample.phenomenon_id == Some(id)));
            if composite {
                for sample in &mut samples {
                    let Some(scale) = sample.scale.as_deref() else {
                        continue;
                    };
                    let projection = sample
                        .phenomenon_id
                        .map(|id| {
                            phenomenon_projection(
                                snapshot,
                                id,
                                sample.realization_id,
                                scale,
                                true,
                                anchor_scale.as_deref(),
                            )
                        })
                        .unwrap_or_else(|| {
                            scale_projection_at_anchor(
                                snapshot,
                                scale,
                                true,
                                anchor_scale.as_deref(),
                            )
                        });
                    if let Some(position) = projection.point(sample.position) {
                        sample.position = position;
                    }
                    let value = std::mem::replace(&mut sample.value, Ok([0.0; 3]));
                    sample.value = value.and_then(|value| {
                        projection
                            .vector(value)
                            .ok_or_else(|| "Vector projection is not finite.".to_owned())
                    });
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
            let all_scales = selected_address.is_none() && context.is_composite();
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
                vec![
                    selected_address
                        .as_deref()
                        .or(context.scale.specific())
                        .or(snapshot.selected_scale.as_deref())
                        .or_else(|| snapshot.scales.first().map(String::as_str))
                        .unwrap_or_default(),
                ]
            };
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
                let anchor_scale =
                    focus_address.map(|address| address.scale().exponent().to_string());
                let projection = scale_projection_at_anchor(
                    snapshot,
                    scale,
                    all_scales,
                    anchor_scale.as_deref(),
                );
                for (location, sample) in locations.into_iter().zip(sampled) {
                    let Some(location) = projection.point(location) else {
                        continue;
                    };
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
                            realization_id: None,
                            scale: Some(scale.into()),
                            position: location,
                            value: result
                                .as_ref()
                                .map_err(Clone::clone)
                                .and_then(vec3)
                                .and_then(|vector| {
                                    projection
                                        .vector(vector)
                                        .ok_or_else(|| "Vector projection is not finite.".into())
                                }),
                        });
                    } else {
                        scalars.push(WorldSample {
                            source,
                            phenomenon_id: None,
                            realization_id: None,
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
            if context.is_composite() {
                let anchor_scale =
                    focus_address.map(|address| address.scale().exponent().to_string());
                for path in &mut paths {
                    let projection = phenomenon_projection(
                        snapshot,
                        path.snapshot.phenomenon_id,
                        None,
                        &path.snapshot.scale,
                        true,
                        anchor_scale.as_deref(),
                    );
                    for point in &mut path.snapshot.points {
                        if let Ok(position) = vector(&point.position) {
                            if let Some(projected) = projection.point(position) {
                                point.position = projected.to_vec();
                            }
                        }
                    }
                }
            }
            Dataset::Trajectories(paths)
        }
        ProviderRequest::SpatialGeometry => {
            let all_scales = context.is_composite();
            let anchor_scale = focus_address.map(|address| address.scale().exponent().to_string());
            if all_scales {
                description = snapshot.selected_scale.as_ref().map_or_else(
                    || "Composite realization view across authored scale mappings.".into(),
                    |scale| {
                        format!("Composite in S{scale} local coordinates, with coarser context.")
                    },
                );
            }
            let mut geometry = snapshot
                .spatial_geometry
                .iter()
                .cloned()
                .filter(|mesh| {
                    all_scales
                        || context
                            .scale
                            .specific()
                            .is_none_or(|scale| mesh.scale == scale)
                })
                .map(|geometry_snapshot| {
                    let child_region = if all_scales {
                        geometry_snapshot.realization_id.and_then(|parent| {
                            snapshot
                                .realization_relations
                                .iter()
                                .find(|relation| relation.target == parent)
                                .and_then(|relation| {
                                    Some(crate::ui::visualization::ChildRegion {
                                        realization_id: relation.source,
                                        center: relation.source_region_center?,
                                        half_extent: relation.source_region_half_extent?,
                                        basis: relation.source_basis_in_target?,
                                    })
                                })
                        })
                    } else {
                        None
                    };
                    let topology = surface_topology_cache
                        .map(|cache| topology_for(cache, &geometry_snapshot))
                        .unwrap_or_else(|| build_surface_topology(&geometry_snapshot));
                    SpatialGeometry {
                        projection: geometry_projection_at_anchor(
                            snapshot,
                            &geometry_snapshot,
                            all_scales,
                            anchor_scale.as_deref(),
                        ),
                        snapshot: geometry_snapshot,
                        topology,
                        child_region,
                        transition_strip: false,
                    }
                })
                .collect::<Vec<_>>();
            let transition_strips = geometry
                .iter()
                .filter_map(|parent| {
                    let morph = parent.snapshot.child_transition_strip.as_ref()?;
                    if morph.triangles.is_empty() || morph.target_vertices.is_empty() {
                        return None;
                    }
                    let child_id = parent.child_region.as_ref()?.realization_id;
                    let child_has_surface = geometry.iter().any(|child| {
                        child.snapshot.realization_id == Some(child_id)
                            && child.projection.visible
                            && !child.snapshot.triangles.is_empty()
                    });
                    if !child_has_surface {
                        return None;
                    }
                    let mut snapshot = parent.snapshot.clone();
                    snapshot.name.clear();
                    snapshot.local_bounds = morph.replacement_bounds;
                    snapshot.vertices = Arc::clone(&morph.target_vertices);
                    snapshot.triangles = Arc::clone(&morph.triangles);
                    snapshot.vertex_colors = Arc::from([]);
                    snapshot.parent_morph = Some(morph.clone());
                    snapshot.child_transition_strip = None;
                    let topology = surface_topology_cache
                        .map(|cache| topology_for(cache, &snapshot))
                        .unwrap_or_else(|| build_surface_topology(&snapshot));
                    Some(SpatialGeometry {
                        snapshot,
                        topology,
                        projection: parent.projection.clone(),
                        child_region: parent.child_region.clone(),
                        transition_strip: true,
                    })
                })
                .collect::<Vec<_>>();
            geometry.extend(transition_strips);
            geometry.sort_by_key(|item| item.projection.draw_order);
            if let Some(reason) = geometry
                .iter()
                .find(|item| !item.projection.visible)
                .and_then(|item| item.projection.omission_reason.as_deref())
            {
                description = format!("{description} Omitted geometry: {reason}");
            }
            Dataset::SpatialGeometry(geometry)
        }
        ProviderRequest::Custom { .. } => {
            return Err(
                "Custom visualization providers must be resolved through their registry.".into(),
            );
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

fn build_composite_grid(
    snapshot: &UniverseSnapshot,
    anchor_scale: &str,
    boom_origin: [f64; 3],
    camera: [f64; 3],
    observer: &AddressedPosition,
) -> Vec<WorldGridLine> {
    let Some(anchor) = anchor_scale
        .parse::<i8>()
        .ok()
        .filter(|exponent| (-35..=35).contains(exponent))
    else {
        return crate::ui::viewport::world_grid_lines(boom_origin, camera);
    };

    snapshot
        .scales
        .iter()
        .filter_map(|scale| scale.parse::<i8>().ok())
        .filter(|exponent| (-35..=35).contains(exponent))
        .flat_map(|exponent| {
            let offset = i32::from(exponent) - i32::from(anchor);
            let Some(scale) = Scale::new(exponent) else {
                return Vec::new();
            };
            let Ok(chart_observer) = observer.at_scale(scale) else {
                return Vec::new();
            };
            let focus = chart_observer.local().coordinates();
            let camera_factor = Scale::new(anchor)
                .expect("validated active scale")
                .coordinate_factor_to(scale);
            let local_camera = std::array::from_fn(|axis| {
                focus[axis] + (camera[axis] - boom_origin[axis]) * camera_factor
            });
            crate::ui::viewport::composite_world_grid_lines(focus, local_camera)
                .into_iter()
                .map(move |mut line| {
                    line.scale_offset = offset as i8;
                    line.chart_anchor = focus;
                    line
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

fn composite_grid_cache_key(
    snapshot: &UniverseSnapshot,
    anchor_scale: &str,
    boom_origin: [f64; 3],
    camera: [f64; 3],
    address: &ScalePathAddress,
) -> u64 {
    let mut key = DefaultHasher::new();
    anchor_scale.hash(&mut key);
    address.hash(&mut key);
    // Composite lines carry a chart anchor used during projection. Quantizing
    // the camera/focus here reuses that anchor after the camera has already
    // moved, making the grid lag behind geometry until another input (often
    // orbiting) happens to invalidate the cache. Key the rendered grid by the
    // exact local camera pose so each frame uses one consistent chart.
    boom_origin.map(f64::to_bits).hash(&mut key);
    camera.map(f64::to_bits).hash(&mut key);
    snapshot.scales.len().hash(&mut key);
    for scale in &snapshot.scales {
        scale.hash(&mut key);
    }
    key.finish()
}
