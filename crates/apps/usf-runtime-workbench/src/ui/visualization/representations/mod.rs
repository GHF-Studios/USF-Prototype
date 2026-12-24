//! Typed, workbench-owned spatial representation methods.
pub mod canvas;
pub mod controls;
pub mod grid;
pub mod magnitudes;
pub mod paths;
pub mod points;
pub mod scalars;
pub mod vectors;

use super::{DatasetKind, VisualizationData, providers::ProviderRequest};
use crate::runtime_api::{InspectableValue, UniverseSnapshot};
use crate::ui::viewport::ViewState;
use eframe::egui::{self, Painter, Rect};
use usf_core::phenomenon::PhenomenonId;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MethodId {
    Grid,
    Points,
    Vectors,
    Scalars,
    Magnitudes,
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
    Magnitudes(ScalarSettings),
    Paths(PathSettings),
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
    magnitudes::DESCRIPTOR,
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
    pub field_sampling: FieldSamplingLayout,
}

/// A representation's optional strategy for choosing addresses in a Field.
/// It is presentation configuration, not part of Universe observation state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SamplingPlane {
    Volume,
    Xy,
    Xz,
    Yz,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FieldSamplingLayout {
    pub plane: SamplingPlane,
    pub half_extent: [f64; 3],
    pub counts: [usize; 3],
}

impl Default for FieldSamplingLayout {
    fn default() -> Self {
        Self {
            plane: SamplingPlane::Volume,
            half_extent: [8.0; 3],
            counts: [5; 3],
        }
    }
}

impl FieldSamplingLayout {
    pub fn locations(self, origin: [f64; 3]) -> Vec<[f64; 3]> {
        let counts = self.counts.map(|count| count.clamp(1, 15));
        let half_extent = self.half_extent.map(|extent| {
            if extent.is_finite() {
                extent.abs().min(1.0e9)
            } else {
                0.0
            }
        });
        let spacing = std::array::from_fn::<_, 3, _>(|axis| {
            if counts[axis] > 1 && half_extent[axis] > 0.0 {
                2.0 * half_extent[axis] / (counts[axis] - 1) as f64
            } else {
                1.0
            }
        });
        let center = std::array::from_fn::<_, 3, _>(|axis| {
            let coordinate = if origin[axis].is_finite() {
                origin[axis]
            } else {
                0.0
            };
            (coordinate / spacing[axis]).round() * spacing[axis]
        });
        let fixed_axis = match self.plane {
            SamplingPlane::Xy => Some(2),
            SamplingPlane::Xz => Some(1),
            SamplingPlane::Yz => Some(0),
            SamplingPlane::Volume => None,
        };
        let ranges = std::array::from_fn::<_, 3, _>(|axis| {
            if fixed_axis == Some(axis) {
                1
            } else {
                counts[axis]
            }
        });
        let mut locations = Vec::with_capacity(ranges.into_iter().product());
        for z in 0..ranges[2] {
            for y in 0..ranges[1] {
                for x in 0..ranges[0] {
                    let indices = [x, y, z];
                    locations.push(std::array::from_fn(|axis| {
                        if fixed_axis == Some(axis) || counts[axis] == 1 {
                            center[axis]
                        } else {
                            let fraction =
                                indices[axis] as f64 / (counts[axis] - 1) as f64 * 2.0 - 1.0;
                            center[axis] + fraction * half_extent[axis]
                        }
                    }));
                }
            }
        }
        locations
    }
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
            field_sampling: FieldSamplingLayout::default(),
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

pub(super) fn observed_vector_properties(snapshot: &UniverseSnapshot) -> Vec<String> {
    let mut properties = Vec::new();
    for property in snapshot
        .phenomena
        .iter()
        .flat_map(|phenomenon| &phenomenon.properties)
    {
        if matches!(&property.value, InspectableValue::Vector(values) if values.len() == 3 && values.iter().all(|value| value.is_finite()))
            && !properties.contains(&property.id)
        {
            properties.push(property.id.clone());
        }
    }
    properties
}

/// Defaults are workbench presentation choices, separate from provider data.
pub fn default_world_instances(snapshot: &UniverseSnapshot) -> Vec<ViewInstance> {
    build_world_instances(snapshot, false)
}

/// Universe starts with one layer for each computed Field value kind it can
/// render. Other world views show Phenomena and trajectories by default.
pub fn default_universe_instances(snapshot: &UniverseSnapshot) -> Vec<ViewInstance> {
    build_world_instances(snapshot, true)
}

fn build_world_instances(
    snapshot: &UniverseSnapshot,
    include_computed_fields: bool,
) -> Vec<ViewInstance> {
    use super::providers::ProviderId;
    let mut defaults = vec![(
        ProviderRequest::new(ProviderId::CoordinateFrame),
        MethodId::Grid,
        true,
    )];

    // Core snapshots expose value types, not spatial roles. The first observed
    // 3D vector is a display default, not an asserted position contract.
    let vector_properties = observed_vector_properties(snapshot);
    if let Some(position_property) = vector_properties.first() {
        defaults.push((
            ProviderRequest {
                id: ProviderId::PhenomenonPoints,
                property_id: Some(position_property.clone()),
                ..ProviderRequest::new(ProviderId::PhenomenonPoints)
            },
            MethodId::Points,
            true,
        ));
        if let Some(vector_property) = vector_properties.get(1) {
            defaults.push((
                ProviderRequest {
                    id: ProviderId::PhenomenonVectors,
                    property_id: Some(vector_property.clone()),
                    position_property_id: Some(position_property.clone()),
                    ..ProviderRequest::new(ProviderId::PhenomenonVectors)
                },
                MethodId::Vectors,
                false,
            ));
        }
    }

    if include_computed_fields {
        let vector_field = snapshot
            .fields
            .iter()
            .find(|field| field.value_type.ends_with("Vec3"));
        if let Some(field) = vector_field {
            let provider = ProviderRequest {
                id: ProviderId::ComputedVectors,
                field_id: Some(field.id.clone()),
                address: None,
                property_id: None,
                position_property_id: None,
                phenomenon_id: None,
            };
            defaults.push((provider.clone(), MethodId::Vectors, true));
            defaults.push((provider, MethodId::Magnitudes, false));
        }
        if let Some(field) = snapshot
            .fields
            .iter()
            .find(|field| field.value_type == std::any::type_name::<f64>())
        {
            defaults.push((
                ProviderRequest {
                    id: ProviderId::ComputedScalars,
                    field_id: Some(field.id.clone()),
                    address: None,
                    property_id: None,
                    position_property_id: None,
                    phenomenon_id: None,
                },
                MethodId::Scalars,
                true,
            ));
        }
    }
    defaults.push((
        ProviderRequest::new(ProviderId::Trajectories),
        MethodId::Paths,
        true,
    ));

    defaults
        .into_iter()
        .map(|(provider, method, visible)| {
            let mut instance = ViewInstance::new(provider, method)
                .expect("default layer pairs a compatible provider and representation");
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
