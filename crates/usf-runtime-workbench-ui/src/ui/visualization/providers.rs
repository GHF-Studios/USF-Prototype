//! Snapshot decoding lives here, never in spatial representations.
use super::{DatasetKind, FieldSamplingLayout, VisualizationData};
use crate::runtime::{ObservationContext, RuntimeAccess, UniverseSnapshot};
use std::any::Any;
use std::fmt;
use std::sync::{Arc, OnceLock};
use usf_core::phenomenon::PhenomenonId;

#[path = "providers/resolve.rs"]
mod resolve;
#[path = "spatial_projection.rs"]
mod spatial_projection;
use resolve::resolve_builtin_with_camera;

pub use spatial_projection::{
    chart_projection_in_chart, geometry_projection, geometry_projection_in_chart,
    scale_chart_offsets, scale_composite_extent, scale_composite_extent_in_chart, scale_extent,
    scale_extent_in_chart, scale_projection,
};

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
    resolve: RegisteredProviderResolver,
    pub controls: Option<ProviderControls>,
}

pub type ProviderResolver = fn(
    &UniverseSnapshot,
    &ObservationContext,
    &ProviderRequest,
    Option<[f64; 3]>,
    Option<&dyn RuntimeAccess>,
) -> Result<VisualizationData, String>;

/// A provider descriptor always owns a resolution path. Built-in data types
/// share the workbench's typed request switchboard; custom providers supply
/// their own resolver through `register_custom`.
#[derive(Clone, Copy)]
enum RegisteredProviderResolver {
    Builtin,
    Custom(ProviderResolver),
}

impl RegisteredProviderResolver {
    fn resolve(
        self,
        snapshot: &UniverseSnapshot,
        context: &ObservationContext,
        request: &ProviderRequest,
        camera_position: Option<[f64; 3]>,
        state: Option<&dyn RuntimeAccess>,
        composite_scale_floor: Option<&str>,
        active_composite_scale: Option<&str>,
    ) -> Result<VisualizationData, String> {
        match self {
            Self::Builtin => resolve_builtin_with_camera(
                snapshot,
                context,
                request,
                camera_position,
                state,
                composite_scale_floor,
                active_composite_scale,
            ),
            Self::Custom(resolve) => resolve(snapshot, context, request, camera_position, state),
        }
    }
}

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
            id: ProviderId::StoredField,
            category: ProviderCategory::new("fields", "Fields"),
            // Stored samples are selected from the Field inspector rather
            // than offered as default viewport layers.
            choices: Arc::new(|_| Vec::new()),
            default_in: ProviderDefault::Universe,
            visible_by_default: false,
            requests_spatial_realization: false,
            resolve: RegisteredProviderResolver::Builtin,
            controls: Some(crate::ui::visualization::provider_config::stored_field_controls),
        });
        registry.register(ProviderDescriptor {
            id: ProviderId::CoordinateFrame,
            category: ProviderCategory::new("world", "World"),
            choices: Arc::new(crate::ui::visualization::provider_config::coordinate_frame_choices),
            default_in: ProviderDefault::AllViews,
            visible_by_default: true,
            requests_spatial_realization: false,
            resolve: RegisteredProviderResolver::Builtin,
            controls: None,
        });
        registry.register(ProviderDescriptor {
            id: ProviderId::PhenomenonPoints,
            category: ProviderCategory::new("phenomena", "Phenomena"),
            choices: Arc::new(crate::ui::visualization::provider_config::phenomenon_point_choices),
            default_in: ProviderDefault::AllViews,
            visible_by_default: true,
            requests_spatial_realization: true,
            resolve: RegisteredProviderResolver::Builtin,
            controls: Some(crate::ui::visualization::provider_config::phenomenon_point_controls),
        });
        registry.register(ProviderDescriptor {
            id: ProviderId::PhenomenonVectors,
            category: ProviderCategory::new("phenomena", "Phenomena"),
            choices: Arc::new(crate::ui::visualization::provider_config::phenomenon_vector_choices),
            default_in: ProviderDefault::AllViews,
            visible_by_default: false,
            requests_spatial_realization: false,
            resolve: RegisteredProviderResolver::Builtin,
            controls: Some(crate::ui::visualization::provider_config::phenomenon_vector_controls),
        });
        registry.register(ProviderDescriptor {
            id: ProviderId::ComputedVectors,
            category: ProviderCategory::new("fields", "Fields"),
            choices: Arc::new(crate::ui::visualization::provider_config::computed_vector_choices),
            default_in: ProviderDefault::Universe,
            visible_by_default: true,
            requests_spatial_realization: false,
            resolve: RegisteredProviderResolver::Builtin,
            controls: Some(crate::ui::visualization::provider_config::computed_vector_controls),
        });
        registry.register(ProviderDescriptor {
            id: ProviderId::ComputedScalars,
            category: ProviderCategory::new("fields", "Fields"),
            choices: Arc::new(crate::ui::visualization::provider_config::computed_scalar_choices),
            default_in: ProviderDefault::Universe,
            visible_by_default: true,
            requests_spatial_realization: false,
            resolve: RegisteredProviderResolver::Builtin,
            controls: Some(crate::ui::visualization::provider_config::computed_scalar_controls),
        });
        registry.register(ProviderDescriptor {
            id: ProviderId::Trajectories,
            category: ProviderCategory::new("paths", "Paths"),
            choices: Arc::new(crate::ui::visualization::provider_config::trajectory_choices),
            default_in: ProviderDefault::AllViews,
            visible_by_default: true,
            requests_spatial_realization: true,
            resolve: RegisteredProviderResolver::Builtin,
            controls: None,
        });
        registry.register(ProviderDescriptor {
            id: ProviderId::SpatialGeometry,
            category: ProviderCategory::new("geometry", "Geometry"),
            choices: Arc::new(crate::ui::visualization::provider_config::geometry_choices),
            default_in: ProviderDefault::AllViews,
            visible_by_default: true,
            requests_spatial_realization: true,
            resolve: RegisteredProviderResolver::Builtin,
            controls: None,
        });
        registry
    }

    fn register(&mut self, provider: ProviderDescriptor) {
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
            resolve: RegisteredProviderResolver::Custom(resolve),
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
        let provider_id = request.id();
        let descriptor = self.get(&provider_id).ok_or_else(|| match &provider_id {
            ProviderId::Custom(id) => format!("Visualization provider `{id}` is not registered."),
            _ => format!(
                "Visualization provider `{}` is not registered.",
                provider_id.label()
            ),
        })?;
        descriptor.resolve.resolve(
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
        if let Some(controls) = self
            .get(&request.id())
            .and_then(|provider| provider.controls)
        {
            controls(ui, snapshot, observation, request);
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
pub fn provide(
    snapshot: &UniverseSnapshot,
    context: &ObservationContext,
    request: &ProviderRequest,
) -> Result<VisualizationData, String> {
    static BUILTIN_PROVIDERS: OnceLock<ProviderRegistry> = OnceLock::new();
    BUILTIN_PROVIDERS
        .get_or_init(ProviderRegistry::builtins)
        .provide(snapshot, context, request)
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
