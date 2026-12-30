use usf_core::{Kernel, definition::KernelDefinition, runtime::ViewDemand};

use crate::usf_content::geometry::cube_partition::ScaleRegion;

/// A face plus base-ten tile digits identifies one surface region. It is a
/// presentation address, never a Phenomenon or Field identity.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct CubeSurfaceAddress {
    pub face: CubeFace,
    pub tiles: Vec<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CubeFace {
    NegativeX,
    PositiveX,
    NegativeY,
    PositiveY,
    NegativeZ,
    PositiveZ,
}

#[derive(Clone, Debug)]
pub struct CubeSurfacePartitionInput {
    /// `None` partitions the canonical cube; `Some` subdivides one resident
    /// face patch in that patch's own local chart.
    pub parent: Option<CubeSurfaceAddress>,
    pub center: [f64; 3],
    pub half_extent: [f64; 3],
    pub child_units_in_parent: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CubeSurfacePatch {
    pub address: CubeSurfaceAddress,
    pub source_units_in_target: f64,
    pub region_in_parent: ScaleRegion,
}

/// One adjacent-scale subdivision of a box surface. Each face becomes 100
/// stable quad patches; no child is another cube.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CubeSurfacePartitionKernel;

impl CubeSurfacePartitionKernel {
    pub const DEFINITION_ID: &'static str = "geometry.cube-surface-partition";
    const TILES: usize = 10;

    pub fn definition() -> KernelDefinition {
        KernelDefinition {
            id: Self::DEFINITION_ID.into(),
            name: "Cube surface partition".into(),
            rust_type: std::any::type_name::<Self>().into(),
            description: "Divides a cube surface into stable adjacent-scale patches.".into(),
            input_field_ids: Vec::new(),
            input_phenomenon_type_ids: Vec::new(),
            output_field_ids: Vec::new(),
        }
    }

    pub fn patch_mesh(half_extent: [f64; 3]) -> (Vec<[f64; 3]>, Vec<[u32; 3]>) {
        (
            vec![
                [-half_extent[0], -half_extent[1], 0.0],
                [half_extent[0], -half_extent[1], 0.0],
                [half_extent[0], half_extent[1], 0.0],
                [-half_extent[0], half_extent[1], 0.0],
            ],
            vec![[0, 1, 2], [0, 2, 3]],
        )
    }

    /// Evaluate full deterministic candidates; frustum selection is a query
    /// against those candidates, not part of their identity or partition.
    pub fn intersects(&self, demand: &ViewDemand, region: ScaleRegion) -> bool {
        demand.planes.iter().all(|plane| {
            let normal = [plane[0], plane[1], plane[2]];
            let distance = dot(normal, region.center_in_target) + plane[3];
            let support = (0..3)
                .map(|column| {
                    (0..3)
                        .map(|row| normal[row] * region.basis_in_target[row][column])
                        .sum::<f64>()
                        .abs()
                        * region.half_extent_in_target[column]
                })
                .sum::<f64>();
            distance + support >= 0.0
        })
    }

    fn patches(&self, input: &CubeSurfacePartitionInput) -> Vec<CubeSurfacePatch> {
        let faces = input
            .parent
            .as_ref()
            .map(|parent| vec![parent.face])
            .unwrap_or_else(|| CubeFace::ALL.to_vec());
        let thin = input.child_units_in_parent * 0.005;
        let mut patches = Vec::with_capacity(faces.len() * Self::TILES * Self::TILES);
        for face in faces {
            for row in 0..Self::TILES {
                for column in 0..Self::TILES {
                    // A resident patch's local geometry is always in its XY
                    // plane. Its address retains the canonical cube face, but
                    // recursive chart subdivision must use that local plane.
                    let (normal_axis, normal_sign, u_axis, u_sign, v_axis, v_sign) =
                        if input.parent.is_some() {
                            (2, 1.0, 0, 1.0, 1, 1.0)
                        } else {
                            face.axes()
                        };
                    let (u_center, u_half_extent) = tile_bounds(column, input.half_extent[u_axis]);
                    let (v_center, v_half_extent) = tile_bounds(row, input.half_extent[v_axis]);
                    let mut center = if input.parent.is_some() {
                        [u_center, v_center, 0.0]
                    } else {
                        input.center
                    };
                    if input.parent.is_none() {
                        center[normal_axis] += normal_sign * input.half_extent[normal_axis];
                        center[u_axis] += u_sign * u_center;
                        center[v_axis] += v_sign * v_center;
                    }
                    let basis = if input.parent.is_some() {
                        identity_basis()
                    } else {
                        face_basis(normal_axis, normal_sign, u_axis, u_sign, v_axis, v_sign)
                    };
                    let mut tiles = input
                        .parent
                        .as_ref()
                        .map_or_else(Vec::new, |p| p.tiles.clone());
                    tiles.push((row * Self::TILES + column) as u8);
                    patches.push(CubeSurfacePatch {
                        address: CubeSurfaceAddress { face, tiles },
                        source_units_in_target: input.child_units_in_parent,
                        region_in_parent: ScaleRegion {
                            center_in_target: center,
                            half_extent_in_target: [u_half_extent, v_half_extent, thin],
                            basis_in_target: basis,
                        },
                    });
                }
            }
        }
        patches
    }
}

impl Kernel<CubeSurfacePartitionInput> for CubeSurfacePartitionKernel {
    type Output = Vec<CubeSurfacePatch>;
    type Error = &'static str;

    fn evaluate(&mut self, input: &CubeSurfacePartitionInput) -> Result<Self::Output, Self::Error> {
        if !input.child_units_in_parent.is_finite()
            || input.child_units_in_parent <= 0.0
            || input.center.iter().any(|value| !value.is_finite())
            || input
                .half_extent
                .iter()
                .any(|value| !value.is_finite() || *value <= 0.0)
        {
            return Err("invalid cube surface partition input");
        }
        let patches = self.patches(input);
        if patches
            .iter()
            .any(|patch| !patch.region_in_parent.is_valid())
        {
            return Err("invalid cube surface mapping");
        }
        Ok(patches)
    }
}

impl CubeFace {
    const ALL: [Self; 6] = [
        Self::NegativeX,
        Self::PositiveX,
        Self::NegativeY,
        Self::PositiveY,
        Self::NegativeZ,
        Self::PositiveZ,
    ];

    fn axes(self) -> (usize, f64, usize, f64, usize, f64) {
        // The local chart is right-handed: u × v points out of the face.
        match self {
            Self::NegativeX => (0, -1.0, 1, -1.0, 2, 1.0),
            Self::PositiveX => (0, 1.0, 1, 1.0, 2, 1.0),
            Self::NegativeY => (1, -1.0, 2, -1.0, 0, 1.0),
            Self::PositiveY => (1, 1.0, 2, 1.0, 0, 1.0),
            Self::NegativeZ => (2, -1.0, 0, -1.0, 1, 1.0),
            Self::PositiveZ => (2, 1.0, 0, 1.0, 1, 1.0),
        }
    }
}

fn tile_bounds(index: usize, half_extent: f64) -> (f64, f64) {
    let tile_width = 2.0 * half_extent / CubeSurfacePartitionKernel::TILES as f64;
    let lower = -half_extent + index as f64 * tile_width;
    let upper = -half_extent + (index + 1) as f64 * tile_width;
    ((lower + upper) * 0.5, (upper - lower) * 0.5)
}

fn face_basis(
    normal_axis: usize,
    normal_sign: f64,
    u_axis: usize,
    u_sign: f64,
    v_axis: usize,
    v_sign: f64,
) -> [[f64; 3]; 3] {
    let mut basis = [[0.0; 3]; 3];
    basis[normal_axis][2] = normal_sign;
    basis[u_axis][0] = u_sign;
    basis[v_axis][1] = v_sign;
    basis
}

fn identity_basis() -> [[f64; 3]; 3] {
    [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]
}

fn dot(left: [f64; 3], right: [f64; 3]) -> f64 {
    left[0] * right[0] + left[1] * right[1] + left[2] * right[2]
}
