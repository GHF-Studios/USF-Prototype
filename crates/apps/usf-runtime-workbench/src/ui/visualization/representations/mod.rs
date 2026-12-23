//! Typed, workbench-owned spatial representation methods.
pub mod canvas;
pub mod controls;
pub mod grid;
pub mod paths;
pub mod points;
pub mod scalars;
pub mod vectors;

use super::{DatasetKind, VisualizationData, providers::ProviderRequest};
use crate::ui::viewport::ViewState;
use eframe::egui::{self, Painter, Rect};
use usf_core::phenomenon::PhenomenonId;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MethodId {
    Grid,
    Points,
    Vectors,
    Scalars,
    Paths,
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
    Paths(PathSettings),
}
impl MethodSettings {
    pub fn method(self) -> MethodId {
        match self {
            Self::Grid(_) => MethodId::Grid,
            Self::Points(_) => MethodId::Points,
            Self::Vectors(_) => MethodId::Vectors,
            Self::Scalars(_) => MethodId::Scalars,
            Self::Paths(_) => MethodId::Paths,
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
    pub data: &'a VisualizationData,
    pub selected: Option<PhenomenonId>,
    pub points: &'a mut Vec<InteractivePoint>,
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
    paths::DESCRIPTOR,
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

#[derive(Clone, Debug, PartialEq)]
pub struct ViewInstance {
    pub provider: ProviderRequest,
    pub visible: bool,
    pub settings: MethodSettings,
}
impl ViewInstance {
    pub fn new(provider: ProviderRequest, method: MethodId) -> Result<Self, String> {
        if !method.accepts(provider.id.kind()) {
            return Err("Provider and method are incompatible".into());
        }
        Ok(Self {
            provider,
            visible: true,
            settings: method.default_settings(),
        })
    }
    pub fn validate(&self, data: &VisualizationData) -> Result<(), String> {
        if self.provider != data.provider
            || method(self.settings.method()).accepts != data.data.kind()
        {
            return Err("Dataset source or kind does not match this view".into());
        }
        Ok(())
    }
}

/// Defaults are workbench presentation choices, separate from provider data.
pub fn default_world_instances() -> Vec<ViewInstance> {
    use super::providers::ProviderId;
    [
        (
            ProviderRequest::new(ProviderId::CoordinateFrame),
            MethodId::Grid,
            true,
        ),
        (
            ProviderRequest {
                id: ProviderId::PhenomenonPoints,
                property_id: Some("position".into()),
                ..ProviderRequest::new(ProviderId::PhenomenonPoints)
            },
            MethodId::Points,
            true,
        ),
        (
            ProviderRequest {
                id: ProviderId::ComputedVectors,
                field_id: Some("gravity-acceleration".into()),
                address: None,
                property_id: None,
                position_property_id: None,
                phenomenon_id: None,
            },
            MethodId::Vectors,
            true,
        ),
        (
            ProviderRequest {
                id: ProviderId::ComputedMagnitude,
                field_id: Some("gravity-acceleration".into()),
                address: None,
                property_id: None,
                position_property_id: None,
                phenomenon_id: None,
            },
            MethodId::Scalars,
            false,
        ),
        (
            ProviderRequest {
                id: ProviderId::PhenomenonVectors,
                property_id: Some("velocity".into()),
                position_property_id: Some("position".into()),
                ..ProviderRequest::new(ProviderId::PhenomenonVectors)
            },
            MethodId::Vectors,
            false,
        ),
        (
            ProviderRequest::new(ProviderId::Trajectories),
            MethodId::Paths,
            true,
        ),
    ]
    .into_iter()
    .map(|(provider, method, visible)| {
        let mut instance = ViewInstance::new(provider, method).expect("compatible static defaults");
        instance.visible = visible;
        instance
    })
    .collect()
}

pub(crate) fn draw_single(
    painter: &Painter,
    rect: Rect,
    view: &ViewState,
    data: &VisualizationData,
    settings: MethodSettings,
    selected: Option<PhenomenonId>,
    points: &mut Vec<InteractivePoint>,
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
        data,
        selected,
        points,
    };
    (descriptor.draw)(&mut context, settings)
}
