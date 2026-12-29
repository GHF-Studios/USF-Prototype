//! Snapshot decoding lives here, never in spatial representations.
use super::*;
use crate::runtime::{
    InspectableValue, ObservationContext, RuntimeAccess, SpatialExtent, UniverseSnapshot,
};
use crate::ui::chart_transform::{apply_linear, geometry_bounds, multiply_linear, ChartTransform};
use std::any::Any;
use std::fmt;
use std::sync::Arc;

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
    /// Whether a visible request for this source needs the POC to realize
    /// content from the current spatial view before it can be observed.
    pub requests_spatial_realization: bool,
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
    fn(&mut eframe::egui::Ui, &UniverseSnapshot, &ObservationContext, &mut ProviderRequest);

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
            requests_spatial_realization: false,
            resolve: None,
            controls: None,
        });
        registry.register(ProviderDescriptor {
            id: ProviderId::PhenomenonPoints,
            category: ProviderCategory::new("phenomena", "Phenomena"),
            choices: Arc::new(crate::ui::visualization::provider_config::phenomenon_point_choices),
            default_in: ProviderDefault::AllViews,
            visible_by_default: true,
            requests_spatial_realization: true,
            resolve: None,
            controls: None,
        });
        registry.register(ProviderDescriptor {
            id: ProviderId::PhenomenonVectors,
            category: ProviderCategory::new("phenomena", "Phenomena"),
            choices: Arc::new(crate::ui::visualization::provider_config::phenomenon_vector_choices),
            default_in: ProviderDefault::AllViews,
            visible_by_default: false,
            requests_spatial_realization: false,
            resolve: None,
            controls: None,
        });
        registry.register(ProviderDescriptor {
            id: ProviderId::ComputedVectors,
            category: ProviderCategory::new("fields", "Fields"),
            choices: Arc::new(crate::ui::visualization::provider_config::computed_vector_choices),
            default_in: ProviderDefault::Universe,
            visible_by_default: true,
            requests_spatial_realization: false,
            resolve: None,
            controls: None,
        });
        registry.register(ProviderDescriptor {
            id: ProviderId::ComputedScalars,
            category: ProviderCategory::new("fields", "Fields"),
            choices: Arc::new(crate::ui::visualization::provider_config::computed_scalar_choices),
            default_in: ProviderDefault::Universe,
            visible_by_default: true,
            requests_spatial_realization: false,
            resolve: None,
            controls: None,
        });
        registry.register(ProviderDescriptor {
            id: ProviderId::Trajectories,
            category: ProviderCategory::new("paths", "Paths"),
            choices: Arc::new(crate::ui::visualization::provider_config::trajectory_choices),
            default_in: ProviderDefault::AllViews,
            visible_by_default: true,
            requests_spatial_realization: true,
            resolve: None,
            controls: None,
        });
        registry.register(ProviderDescriptor {
            id: ProviderId::SpatialGeometry,
            category: ProviderCategory::new("geometry", "Geometry"),
            choices: Arc::new(crate::ui::visualization::provider_config::geometry_choices),
            default_in: ProviderDefault::AllViews,
            visible_by_default: true,
            requests_spatial_realization: true,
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
        requests_spatial_realization: bool,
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
            requests_spatial_realization,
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

    pub fn composition_requests_spatial_realization(
        &self,
        composition: &super::representations::ViewportComposition,
    ) -> bool {
        composition.layers.iter().any(|layer| {
            layer.visible
                && self
                    .get(&layer.source.id())
                    .is_some_and(|provider| provider.requests_spatial_realization)
        })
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
        self.provide_with_camera_and_floor(
            snapshot,
            context,
            request,
            camera_position,
            state,
            None,
            None,
        )
    }

    fn provide_with_camera_and_floor(
        &self,
        snapshot: &UniverseSnapshot,
        context: &ObservationContext,
        request: &ProviderRequest,
        camera_position: Option<[f64; 3]>,
        state: Option<&dyn RuntimeAccess>,
        composite_scale_floor: Option<&str>,
        active_composite_scale: Option<&str>,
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
            composite_scale_floor,
            active_composite_scale,
        )
    }

    pub fn draw_source_controls(
        &self,
        ui: &mut eframe::egui::Ui,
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
                realization_id: item.realization_id,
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

/// Build a view-only projection for one scale-local geometry snapshot. In a
/// composite observation, authored realization mappings are followed toward
/// their coarser target charts. Unmapped chart groups retain an inspection
/// offset rather than being presented as physically connected.
pub fn geometry_projection(
    snapshot: &UniverseSnapshot,
    geometry: &SpatialGeometrySnapshot,
    composite: bool,
) -> GeometryViewProjection {
    let root_realization = geometry
        .realization_id
        .and_then(|id| root_realization(snapshot, id, &geometry.scale));
    scale_projection_from_root(snapshot, &geometry.scale, composite, root_realization)
}

/// Index the small set of stable relationships once per observation. Composite
/// views otherwise search the full mapping and geometry arrays for every mesh
/// at every step up its scale ancestry.
struct SpatialChartIndex<'a> {
    mappings_by_source: std::collections::BTreeMap<
        usf_core::phenomenon::RealizationId,
        &'a usf_core::runtime::SpatialChartMappingSnapshot,
    >,
    geometry_by_realization: std::collections::BTreeMap<
        usf_core::phenomenon::RealizationId,
        &'a SpatialGeometrySnapshot,
    >,
}

impl<'a> SpatialChartIndex<'a> {
    fn new(snapshot: &'a UniverseSnapshot) -> Self {
        Self {
            mappings_by_source: snapshot
                .spatial_chart_mappings
                .iter()
                .map(|mapping| (mapping.source, mapping))
                .collect(),
            geometry_by_realization: snapshot
                .spatial_geometry
                .iter()
                .filter_map(|geometry| geometry.realization_id.map(|id| (id, geometry)))
                .collect(),
        }
    }

    /// Preserve every authored adjacent-scale mapping as a render-time path.
    /// Vertices remain in their realization chart; the surface renderer applies
    /// these steps one at a time for projection and stencil nesting.
    fn realization_path(&self, geometry: &SpatialGeometrySnapshot) -> Vec<GeometryRenderMapping> {
        let Some(mut current) = geometry.realization_id else {
            return Vec::new();
        };
        let mut path = Vec::new();
        let mut visited = std::collections::BTreeSet::new();
        while visited.insert(current) {
            let Some(relation) = self.mappings_by_source.get(&current) else {
                break;
            };
            let Some(source_geometry) = self.geometry_by_realization.get(&current) else {
                break;
            };
            let Some((source_center, source_half_extent)) = geometry_bounds(source_geometry) else {
                break;
            };
            let (Some(target_center), Some(target_half_extent), Some(source_basis_in_target)) = (
                relation.source_region_center,
                relation.source_region_half_extent,
                relation.source_basis_in_target,
            ) else {
                break;
            };
            if target_half_extent
                .iter()
                .any(|value| !value.is_finite() || *value <= 0.0)
                || source_basis_in_target
                    .iter()
                    .flatten()
                    .any(|value| !value.is_finite())
            {
                break;
            }
            path.push(GeometryRenderMapping {
                source: relation.source,
                target: relation.target,
                source_center,
                source_half_extent,
                target_center,
                target_half_extent,
                source_basis_in_target,
            });
            current = relation.target;
        }
        path
    }
}

fn phenomenon_projection(
    snapshot: &UniverseSnapshot,
    phenomenon_id: PhenomenonId,
    realization_id: Option<usf_core::phenomenon::RealizationId>,
    scale: &str,
    composite: bool,
) -> GeometryViewProjection {
    let realization_id = realization_id.or_else(|| {
        snapshot
            .phenomena
            .iter()
            .find(|item| item.id == phenomenon_id && item.scale == scale)
            .and_then(|item| item.realization_id)
    });
    let root = realization_id.and_then(|id| root_realization(snapshot, id, scale));
    scale_projection_from_root(snapshot, scale, composite, root)
}

pub fn scale_projection(
    snapshot: &UniverseSnapshot,
    scale: &str,
    composite: bool,
) -> GeometryViewProjection {
    let root = snapshot
        .phenomena
        .iter()
        .find(|item| item.scale == scale && item.parent_id.is_none())
        .and_then(|item| item.realization_id);
    scale_projection_from_root(snapshot, scale, composite, root)
}

fn root_realization(
    snapshot: &UniverseSnapshot,
    realization_id: usf_core::phenomenon::RealizationId,
    scale: &str,
) -> Option<usf_core::phenomenon::RealizationId> {
    let mut current = snapshot
        .phenomena
        .iter()
        .find(|item| item.scale == scale && item.realization_id == Some(realization_id))?;
    let mut visited = std::collections::BTreeSet::new();
    loop {
        if !visited.insert(current.realization_id?) {
            return None;
        }
        let Some(parent_id) = current.parent_id else {
            return current.realization_id;
        };
        current = snapshot
            .phenomena
            .iter()
            .find(|item| item.scale == scale && item.id == parent_id)?;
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
        .spatial_chart_mappings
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
        .spatial_chart_mappings
        .iter()
        .find(|mapping| mapping.source == current)
    {
        if !visited.insert(current) {
            projection.visible = false;
            projection.omission_reason = Some("Realization mapping contains a cycle.".into());
            return projection;
        }
        let Some(source_root) = snapshot
            .phenomena
            .iter()
            .find(|item| item.realization_id == Some(mapping.source))
        else {
            projection.visible = false;
            projection.omission_reason =
                Some("Mapped source realization is absent from the observation.".into());
            return projection;
        };
        let Some(source_geometry) = snapshot.spatial_geometry.iter().find(|item| {
            item.realization_id == Some(mapping.source) && item.phenomenon_id == source_root.id
        }) else {
            projection.visible = false;
            projection.omission_reason =
                Some("Mapped source geometry is absent from the observation.".into());
            return projection;
        };
        let Some(step) = ChartTransform::from_mapping(source_geometry, mapping) else {
            projection.visible = false;
            projection.omission_reason =
                Some("Realization mapping cannot be represented finitely.".into());
            return projection;
        };
        let transformed_translation = apply_linear(step.linear, projection.translation);
        projection.translation =
            std::array::from_fn(|axis| transformed_translation[axis] + step.translation[axis]);
        projection.linear = multiply_linear(step.linear, projection.linear);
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

pub fn scale_composite_extent(snapshot: &UniverseSnapshot) -> Option<SpatialExtent> {
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    let mut found = false;
    for geometry in &snapshot.spatial_geometry {
        let projection = geometry_projection(snapshot, geometry, true);
        if !projection.visible {
            continue;
        }
        let mut projected_any = false;
        for point in &geometry.vertices {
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
                realization_id: item.realization_id,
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
    provide_with_camera(snapshot, context, request, None, None, None, None)
}

pub fn provide_for_view(
    registry: &ProviderRegistry,
    snapshot: &UniverseSnapshot,
    context: &ObservationContext,
    request: &ProviderRequest,
    camera_position: [f64; 3],
    state: &dyn RuntimeAccess,
    composite_scale_floor: Option<&str>,
    active_composite_scale: Option<&str>,
) -> Result<VisualizationData, String> {
    registry.provide_with_camera_and_floor(
        snapshot,
        context,
        request,
        Some(camera_position),
        Some(state),
        composite_scale_floor,
        active_composite_scale,
    )
}

fn provide_with_camera(
    snapshot: &UniverseSnapshot,
    context: &ObservationContext,
    request: &ProviderRequest,
    camera_position: Option<[f64; 3]>,
    state: Option<&dyn RuntimeAccess>,
    composite_scale_floor: Option<&str>,
    active_composite_scale: Option<&str>,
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
            if context.scale.is_all() {
                // A composite has one active local observer. Drawing a full
                // 3D grid for every scale produced tens of thousands of lines
                // per repaint and made the view unusable; the active chart's
                // grid is the useful one while nested geometry supplies context.
                Dataset::CoordinateFrame(crate::ui::viewport::world_grid_lines(boom_origin, camera))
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
            let composite = context.scale.is_all();
            Dataset::WorldPoints(
                points(snapshot, property_id)?
                    .into_iter()
                    .filter(|point| {
                        !composite
                            || active_composite_scale.is_none_or(|scale| point.scale == scale)
                    })
                    .filter(|point| phenomenon_id.is_none_or(|id| point.phenomenon_id == Some(id)))
                    .filter_map(|mut point| {
                        if composite && active_composite_scale.is_none() {
                            let projection = point
                                .phenomenon_id
                                .map(|id| {
                                    phenomenon_projection(
                                        snapshot,
                                        id,
                                        point.realization_id,
                                        &point.scale,
                                        true,
                                    )
                                })
                                .unwrap_or_else(|| scale_projection(snapshot, &point.scale, true));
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
            let composite = context.scale.is_all();
            let mut samples = vectors(snapshot, position_property_id, property_id)?;
            if composite {
                samples.retain(|sample| {
                    active_composite_scale
                        .is_none_or(|scale| sample.scale.as_deref() == Some(scale))
                });
            }
            samples
                .retain(|sample| phenomenon_id.is_none_or(|id| sample.phenomenon_id == Some(id)));
            if composite && active_composite_scale.is_none() {
                for sample in &mut samples {
                    let Some(scale) = sample.scale.as_deref() else {
                        continue;
                    };
                    let projection = sample
                        .phenomenon_id
                        .map(|id| {
                            phenomenon_projection(snapshot, id, sample.realization_id, scale, true)
                        })
                        .unwrap_or_else(|| scale_projection(snapshot, scale, true));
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
            let all_scales = selected_address.is_none() && context.scale.is_all();
            let scales = if all_scales {
                active_composite_scale
                    .map(|scale| vec![scale])
                    .unwrap_or_else(|| {
                        snapshot
                            .scale_contexts
                            .iter()
                            .filter(|scale| {
                                snapshot.fields.iter().any(|field| {
                                    field.id == *field_id && field.scale == scale.scale
                                })
                            })
                            .map(|scale| scale.scale.as_str())
                            .collect::<Vec<_>>()
                    })
            } else {
                vec![selected_address
                    .as_deref()
                    .or(context.scale.specific())
                    .unwrap_or("0")]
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
                let projection = scale_projection(
                    snapshot,
                    scale,
                    all_scales && active_composite_scale.is_none(),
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
            if context.scale.is_all() {
                paths.retain(|path| {
                    active_composite_scale.is_none_or(|scale| path.snapshot.scale == scale)
                });
            }
            if context.scale.is_all() && active_composite_scale.is_none() {
                for path in &mut paths {
                    let projection = phenomenon_projection(
                        snapshot,
                        path.snapshot.phenomenon_id,
                        None,
                        &path.snapshot.scale,
                        true,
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
            let all_scales = context.scale.is_all();
            let floor = all_scales
                .then(|| composite_scale_floor.and_then(parse_scale_label))
                .flatten();
            let chart_index = all_scales.then(|| SpatialChartIndex::new(snapshot));
            if all_scales {
                description = "Nested realization view. Direct authored regions open apertures into child-local geometry charts.".into();
            }
            let mut geometry = snapshot
                .spatial_geometry
                .iter()
                .filter(|mesh| {
                    context
                        .scale
                        .specific()
                        .is_none_or(|scale| mesh.scale == scale)
                })
                .filter(|mesh| {
                    floor.is_none_or(|floor| {
                        parse_scale_label(&mesh.scale).is_none_or(|scale| scale >= floor)
                    })
                })
                .map(|geometry_snapshot| {
                    let render_path = chart_index
                        .as_ref()
                        .map(|index| index.realization_path(geometry_snapshot))
                        .unwrap_or_default();
                    let projection = if all_scales && !render_path.is_empty() {
                        GeometryViewProjection {
                            linear: identity_basis(),
                            translation: [0.0; 3],
                            draw_order: render_path.len() as i32,
                            visible: true,
                            omission_reason: None,
                        }
                    } else {
                        geometry_projection(snapshot, geometry_snapshot, all_scales)
                    };
                    SpatialGeometry {
                        projection,
                        render_path,
                        snapshot: geometry_snapshot.clone(),
                    }
                })
                .collect::<Vec<_>>();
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

fn parse_scale_label(label: &str) -> Option<i32> {
    label.strip_prefix('S').unwrap_or(label).parse().ok()
}
