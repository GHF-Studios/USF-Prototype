//! Static method catalog and typed per-view configuration.
pub mod canvas;
pub mod controls;
pub mod paths;
pub mod vectors;
use super::{DatasetKind, VisualizationData, providers::ProviderRequest};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MethodId {
    Grid,
    Values,
    Points,
    Vectors,
    Scalars,
    Paths,
    Orbit,
    Hierarchy,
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
impl Default for VectorSettings {
    fn default() -> Self {
        Self {
            length_mode: VectorLengthMode::Magnitude,
            scale: 1.0,
            max_world_length: 0.75,
            direction_world_length: 0.75,
        }
    }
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
pub struct OrbitSettings {
    pub show_elements: bool,
    pub show_barycenter: bool,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HierarchySettings {
    pub show_kind: bool,
    pub selected_only: bool,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MethodSettings {
    Grid(GridSettings),
    Values { editable: bool },
    Points(PointSettings),
    Vectors(VectorSettings),
    Scalars(ScalarSettings),
    Paths(PathSettings),
    Orbit(OrbitSettings),
    Hierarchy(HierarchySettings),
}
impl MethodSettings {
    pub fn method(&self) -> MethodId {
        match self {
            Self::Grid(_) => MethodId::Grid,
            Self::Values { .. } => MethodId::Values,
            Self::Points(_) => MethodId::Points,
            Self::Vectors(_) => MethodId::Vectors,
            Self::Scalars(_) => MethodId::Scalars,
            Self::Paths(_) => MethodId::Paths,
            Self::Orbit(_) => MethodId::Orbit,
            Self::Hierarchy(_) => MethodId::Hierarchy,
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub struct MethodDescriptor {
    pub id: MethodId,
    pub label: &'static str,
    pub accepts: &'static [DatasetKind],
}
pub const METHODS: &[MethodDescriptor] = &[
    MethodDescriptor {
        id: MethodId::Grid,
        label: "World grid",
        accepts: &[DatasetKind::CoordinateFrame],
    },
    MethodDescriptor {
        id: MethodId::Values,
        label: "Stored values",
        accepts: &[DatasetKind::StoredValues],
    },
    MethodDescriptor {
        id: MethodId::Points,
        label: "World points",
        accepts: &[DatasetKind::WorldPoints],
    },
    MethodDescriptor {
        id: MethodId::Vectors,
        label: "World vectors",
        accepts: &[DatasetKind::WorldVectors],
    },
    MethodDescriptor {
        id: MethodId::Scalars,
        label: "World scalars",
        accepts: &[DatasetKind::WorldScalars],
    },
    MethodDescriptor {
        id: MethodId::Paths,
        label: "Trajectories",
        accepts: &[DatasetKind::Trajectories],
    },
    MethodDescriptor {
        id: MethodId::Orbit,
        label: "Orbital semantics",
        accepts: &[DatasetKind::OrbitalSemantics],
    },
    MethodDescriptor {
        id: MethodId::Hierarchy,
        label: "Phenomenon hierarchy/details",
        accepts: &[DatasetKind::Phenomena],
    },
];
pub fn compatible_methods(kind: DatasetKind) -> impl Iterator<Item = &'static MethodDescriptor> {
    METHODS
        .iter()
        .filter(move |method| method.accepts.contains(&kind))
}
impl MethodId {
    pub fn default_settings(self) -> MethodSettings {
        match self {
            Self::Grid => MethodSettings::Grid(GridSettings {
                axes: true,
                opacity: 0.7,
            }),
            Self::Values => MethodSettings::Values { editable: true },
            Self::Points => MethodSettings::Points(PointSettings {
                radius_pixels: 8.0,
                labels: true,
            }),
            Self::Vectors => MethodSettings::Vectors(VectorSettings::default()),
            Self::Scalars => MethodSettings::Scalars(ScalarSettings {
                radius_pixels: 4.0,
                range: [0.0, 1.0],
            }),
            Self::Paths => MethodSettings::Paths(PathSettings {
                width_pixels: 1.0,
                history: true,
                prediction: true,
                geometry: true,
            }),
            Self::Orbit => MethodSettings::Orbit(OrbitSettings {
                show_elements: true,
                show_barycenter: true,
            }),
            Self::Hierarchy => MethodSettings::Hierarchy(HierarchySettings {
                show_kind: true,
                selected_only: false,
            }),
        }
    }
    pub fn accepts(self, kind: DatasetKind) -> bool {
        compatible_methods(kind).any(|method| method.id == self)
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
        if self.provider != data.provider || !self.settings.method().accepts(data.data.kind()) {
            return Err("Dataset source or kind does not match this view".into());
        }
        Ok(())
    }
}

/// Defaults are content adapters local to this workbench, never Core policy.
pub fn default_world_instances() -> Vec<ViewInstance> {
    use super::providers::ProviderId;
    [
        (
            ProviderRequest::new(ProviderId::CoordinateFrame),
            MethodId::Grid,
            true,
        ),
        (
            ProviderRequest::new(ProviderId::PointMasses),
            MethodId::Points,
            true,
        ),
        (
            ProviderRequest {
                id: ProviderId::ComputedVectors,
                field_id: Some("gravity-acceleration".into()),
                address: None,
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
                phenomenon_id: None,
            },
            MethodId::Scalars,
            false,
        ),
        (
            ProviderRequest::new(ProviderId::Velocities),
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
