//! Typed, workbench-owned spatial representation methods.
pub mod canvas;
pub mod controls;
pub(crate) mod depth_surface;
pub mod grid;
pub mod magnitudes;
pub mod paths;
pub mod points;
pub mod scalars;
pub mod surfaces;
pub mod vectors;

use super::{
    providers::{ProviderDefault, ProviderRegistry, ProviderRequest},
    DatasetKind, VisualizationData,
};
use crate::runtime::{ObservationContext, UniverseSnapshot};
use crate::ui::viewport::ViewState;
use egui::{self, Painter, Rect};
use usf_core::phenomenon::{PhenomenonId, RealizationId};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MethodId {
    Grid,
    Points,
    Vectors,
    Scalars,
    Magnitudes,
    Paths,
    Surfaces,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum VectorLengthMode {
    Magnitude,
    DirectionOnly,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VectorSettings {
    pub length_mode: VectorLengthMode,
    pub scale: f64,
    pub max_world_length: f64,
    pub direction_world_length: f64,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GridSettings {
    pub axes: bool,
    pub opacity: f32,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PointSettings {
    pub radius_pixels: f32,
    pub labels: bool,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScalarSettings {
    pub radius_pixels: f32,
    pub range: [f64; 2],
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PathSettings {
    pub width_pixels: f32,
    pub history: bool,
    pub prediction: bool,
    pub geometry: bool,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MethodSettings {
    Grid(GridSettings),
    Points(PointSettings),
    Vectors(VectorSettings),
    Scalars(ScalarSettings),
    Magnitudes(ScalarSettings),
    Paths(PathSettings),
    Surfaces,
}
impl MethodSettings {
    pub fn method(self) -> MethodId {
        match self {
            Self::Grid(_) => MethodId::Grid,
            Self::Points(_) => MethodId::Points,
            Self::Vectors(_) => MethodId::Vectors,
            Self::Scalars(_) => MethodId::Scalars,
            Self::Magnitudes(_) => MethodId::Magnitudes,
            Self::Paths(_) => MethodId::Paths,
            Self::Surfaces => MethodId::Surfaces,
        }
    }
}

#[derive(Clone, Debug)]
pub struct InteractivePoint {
    pub point: super::WorldPoint,
    pub radius_pixels: f32,
}

pub struct DrawContext<'a> {
    pub painter: &'a Painter,
    pub rect: Rect,
    pub view: &'a ViewState,
    /// Smooth position between adjacent scale charts, independent of the
    /// camera's configured boom length.
    pub scale_transition: ScaleTransition,
    pub observation: &'a ObservationContext,
    pub data: &'a VisualizationData,
    pub selected: Option<PhenomenonId>,
    pub selected_realization: Option<RealizationId>,
    pub points: &'a mut Vec<InteractivePoint>,
    pub(super) surfaces: &'a mut depth_surface::SurfaceBatch,
}

/// A continuous camera location along the scale ladder, used only to blend
/// adjacent geometry representations during presentation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScaleTransition {
    position: f64,
}

impl ScaleTransition {
    fn from_view(view: &ViewState) -> Self {
        Self {
            position: view.continuous_scale_position(),
        }
    }

    pub fn progress_from_parent(self, parent_scale: usf_core::Scale) -> f64 {
        let linear = (f64::from(parent_scale.exponent()) - self.position).clamp(0.0, 1.0);
        linear * linear * (3.0 - 2.0 * linear)
    }
}

#[derive(Clone, Copy)]
pub struct MethodDescriptor {
    pub id: MethodId,
    pub label: &'static str,
    pub accepts: DatasetKind,
    pub defaults: fn() -> MethodSettings,
    pub draw: for<'a> fn(&mut DrawContext<'a>, MethodSettings) -> Result<(), String>,
    pub show_settings: fn(&mut egui::Ui, &mut MethodSettings),
}

pub const METHODS: &[MethodDescriptor] = &[
    grid::DESCRIPTOR,
    points::DESCRIPTOR,
    vectors::DESCRIPTOR,
    scalars::DESCRIPTOR,
    magnitudes::DESCRIPTOR,
    paths::DESCRIPTOR,
    surfaces::DESCRIPTOR,
];

pub fn method(id: MethodId) -> &'static MethodDescriptor {
    METHODS
        .iter()
        .find(|method| method.id == id)
        .expect("every spatial method has one descriptor")
}

pub fn compatible_methods(kind: DatasetKind) -> impl Iterator<Item = &'static MethodDescriptor> {
    METHODS.iter().filter(move |method| method.accepts == kind)
}

impl MethodId {
    pub fn default_settings(self) -> MethodSettings {
        (method(self).defaults)()
    }
    pub fn accepts(self, kind: DatasetKind) -> bool {
        method(self).accepts == kind
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ViewportLayerId(u64);

#[derive(Clone, Debug, PartialEq)]
pub struct ViewportLayer {
    pub id: ViewportLayerId,
    pub source: ProviderRequest,
    pub visible: bool,
    pub representation: MethodSettings,
}

impl ViewportLayer {
    pub fn new(source: ProviderRequest, method: MethodId) -> Result<Self, String> {
        if !method.accepts(source.kind()) {
            return Err("Provider and representation are incompatible".into());
        }
        static NEXT_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        Ok(Self {
            id: ViewportLayerId(NEXT_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed)),
            source,
            visible: true,
            representation: method.default_settings(),
        })
    }

    pub fn validate(&self, data: &VisualizationData) -> Result<(), String> {
        if self.source != data.source
            || method(self.representation.method()).accepts != data.data.kind()
        {
            return Err("Source or dataset kind does not match this representation".into());
        }
        Ok(())
    }

    pub fn id(&self) -> ViewportLayerId {
        self.id
    }
}

/// A viewport's ordered set of presentation layers. Each layer binds a data
/// request to a representation and controls whether that result participates
/// in drawing and hit-testing. Layer order is therefore part of presentation
/// behavior, not an ordering of simulation sources or execution.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ViewportComposition {
    pub layers: Vec<ViewportLayer>,
}

impl ViewportComposition {
    pub fn move_layer(&mut self, id: ViewportLayerId, offset: isize) {
        let Some(index) = self.layers.iter().position(|item| item.id == id) else {
            return;
        };
        let target = (index as isize + offset)
            .clamp(0, self.layers.len().saturating_sub(1) as isize) as usize;
        if target != index {
            let layer = self.layers.remove(index);
            self.layers.insert(target, layer);
        }
    }

    pub fn remove_layer(&mut self, id: ViewportLayerId) {
        self.layers.retain(|layer| layer.id != id);
    }
}

/// Defaults are workbench presentation choices, separate from provider data.
pub fn default_world_composition(
    snapshot: &UniverseSnapshot,
    providers: &ProviderRegistry,
) -> ViewportComposition {
    build_world_composition(snapshot, providers, false)
}

/// Universe starts with renderable computed Field sources as well as the
/// Phenomena and trajectory layers used by other world views.
pub fn default_universe_composition(
    snapshot: &UniverseSnapshot,
    providers: &ProviderRegistry,
) -> ViewportComposition {
    build_world_composition(snapshot, providers, true)
}

fn build_world_composition(
    snapshot: &UniverseSnapshot,
    providers: &ProviderRegistry,
    include_computed_fields: bool,
) -> ViewportComposition {
    let layers = providers
        .iter()
        .filter(|provider| match provider.default_in {
            ProviderDefault::Universe => include_computed_fields,
            ProviderDefault::AllViews => true,
        })
        .flat_map(|provider| {
            (provider.choices)(snapshot)
                .into_iter()
                .map(move |(_, source)| (provider, source))
        })
        .filter_map(|(provider, source)| {
            let method = compatible_methods(source.kind()).next()?;
            let mut layer = ViewportLayer::new(source, method.id).ok()?;
            layer.visible = provider.visible_by_default;
            Some(layer)
        })
        .collect();
    ViewportComposition { layers }
}

pub(super) fn draw_single(
    painter: &Painter,
    rect: Rect,
    view: &ViewState,
    observation: &ObservationContext,
    data: &VisualizationData,
    settings: MethodSettings,
    selected: Option<PhenomenonId>,
    selected_realization: Option<RealizationId>,
    points: &mut Vec<InteractivePoint>,
    surfaces: &mut depth_surface::SurfaceBatch,
) -> Result<(), String> {
    let descriptor = method(settings.method());
    if descriptor.accepts != data.data.kind() {
        return Err(format!(
            "{} cannot represent {:?}",
            descriptor.label,
            data.data.kind()
        ));
    }
    let mut context = DrawContext {
        painter,
        rect,
        view,
        scale_transition: ScaleTransition::from_view(view),
        observation,
        data,
        selected,
        selected_realization,
        points,
        surfaces,
    };
    (descriptor.draw)(&mut context, settings)
}

/// Diagnostic state for the custom Glow surface callback, shown in inspectors.
pub(crate) fn surface_renderer_diagnostic(ctx: &egui::Context) -> String {
    depth_surface::diagnostic(ctx)
}
