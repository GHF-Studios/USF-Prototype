use std::num::NonZeroU8;

use super::{Frustum3, OrientedBox3, OrientedRectangle3};
use crate::math::{Basis3, Point3, Vec2, Vec3};

/// Stable address of a quad region on one cube face. This is geometric
/// identity only; it is not a chart, entity, Field, or Phenomenon ID.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct CubeSurfaceAddress {
    pub face: CubeFace,
    pub tiles: Vec<CubeSurfaceTile>,
}

/// One subdivision coordinate in a surface address. Including the grid size
/// prevents a tile address from changing meaning when a caller changes its
/// refinement policy.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct CubeSurfaceTile {
    tiles_per_axis: NonZeroU8,
    column: u8,
    row: u8,
}

impl CubeSurfaceTile {
    pub const fn tiles_per_axis(self) -> u8 {
        self.tiles_per_axis.get()
    }

    pub const fn column(self) -> u8 {
        self.column
    }

    pub const fn row(self) -> u8 {
        self.row
    }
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

#[derive(Clone, Debug, PartialEq)]
pub struct CubeSurfaceGridInput {
    /// `None` partitions the canonical cube; `Some` subdivides one resident
    /// face patch in that patch's own local chart.
    pub parent: Option<CubeSurfaceAddress>,
    pub center: Point3,
    pub half_extent: Vec3,
    pub child_units_in_parent: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CubeSurfacePatch {
    pub address: CubeSurfaceAddress,
    pub source_units_in_target: f64,
    pub surface_in_parent: OrientedRectangle3,
}

/// One geometric surface patch and the finite chart-mapping region around it.
#[derive(Clone, Debug, PartialEq)]
pub struct VisibleCubeSurfacePatch {
    pub patch: CubeSurfacePatch,
    pub mapping_region: OrientedBox3,
    pub source_half_extent: Vec3,
}

/// Equal quad subdivision of cube faces. The authored Cube capability supplies
/// the tile count; this type performs only the geometric partition operation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CubeSurfaceGrid {
    tiles_per_axis: NonZeroU8,
}

impl CubeSurfaceGrid {
    pub fn new(tiles_per_axis: u8) -> Option<Self> {
        NonZeroU8::new(tiles_per_axis).map(|tiles_per_axis| Self { tiles_per_axis })
    }

    pub const fn tiles_per_axis(self) -> u8 {
        self.tiles_per_axis.get()
    }

    pub fn patches(
        self,
        input: &CubeSurfaceGridInput,
    ) -> Result<Vec<CubeSurfacePatch>, &'static str> {
        if !input.child_units_in_parent.is_finite()
            || input.child_units_in_parent <= 0.0
            || !input.center.is_finite()
            || !input.half_extent.is_finite()
            || input.half_extent.0.iter().any(|value| *value <= 0.0)
        {
            return Err("invalid cube surface partition input");
        }
        let faces = input
            .parent
            .as_ref()
            .map(|parent| vec![parent.face])
            .unwrap_or_else(|| CubeFace::ALL.to_vec());
        let tiles = usize::from(self.tiles_per_axis());
        let mut patches = Vec::with_capacity(faces.len() * tiles * tiles);
        for face in faces {
            for row in 0..tiles {
                for column in 0..tiles {
                    let (normal_axis, normal_sign, u_axis, u_sign, v_axis, v_sign) =
                        if input.parent.is_some() {
                            (2, 1.0, 0, 1.0, 1, 1.0)
                        } else {
                            face.axes()
                        };
                    let (u_center, u_half_extent) =
                        tile_bounds(column, input.half_extent.0[u_axis], tiles);
                    let (v_center, v_half_extent) =
                        tile_bounds(row, input.half_extent.0[v_axis], tiles);
                    let center = if input.parent.is_some() {
                        Point3([u_center, v_center, 0.0])
                    } else {
                        let mut center = input.center;
                        center.0[normal_axis] += normal_sign * input.half_extent.0[normal_axis];
                        center.0[u_axis] += u_sign * u_center;
                        center.0[v_axis] += v_sign * v_center;
                        center
                    };
                    let basis = if input.parent.is_some() {
                        Basis3::IDENTITY
                    } else {
                        face_basis(normal_axis, normal_sign, u_axis, u_sign, v_axis, v_sign)
                    };
                    let mut path = input
                        .parent
                        .as_ref()
                        .map_or_else(Vec::new, |parent| parent.tiles.clone());
                    path.push(CubeSurfaceTile {
                        tiles_per_axis: self.tiles_per_axis,
                        column: column as u8,
                        row: row as u8,
                    });
                    patches.push(CubeSurfacePatch {
                        address: CubeSurfaceAddress { face, tiles: path },
                        source_units_in_target: input.child_units_in_parent,
                        surface_in_parent: OrientedRectangle3 {
                            center,
                            half_extent: Vec2([u_half_extent, v_half_extent]),
                            basis_in_target: basis,
                        },
                    });
                }
            }
        }
        if patches
            .iter()
            .any(|patch| !patch.surface_in_parent.is_valid())
        {
            return Err("invalid cube surface mapping");
        }
        Ok(patches)
    }

    /// Partition the cube and retain patches whose finite mapping region
    /// intersects the requested view. The frustum and aperture are geometric
    /// inputs; this method does not decide residency or assign runtime IDs.
    pub fn visible_patches(
        self,
        input: &CubeSurfaceGridInput,
        frustum: &Frustum3,
        aperture_half_depth_in_child_units: f64,
    ) -> Result<Vec<VisibleCubeSurfacePatch>, &'static str> {
        if !frustum.is_valid()
            || !aperture_half_depth_in_child_units.is_finite()
            || aperture_half_depth_in_child_units <= 0.0
        {
            return Err("invalid cube surface view query");
        }
        let mut visible = Vec::new();
        for patch in self.patches(input)? {
            let half_depth = aperture_half_depth_in_child_units * patch.source_units_in_target;
            let mapping_region = patch
                .surface_in_parent
                .with_depth(half_depth)
                .ok_or("cube surface mapping envelope is invalid")?;
            if mapping_region.intersects_frustum(frustum) {
                let source_half_extent = Vec3([
                    patch.surface_in_parent.half_extent.0[0] / patch.source_units_in_target,
                    patch.surface_in_parent.half_extent.0[1] / patch.source_units_in_target,
                    aperture_half_depth_in_child_units,
                ]);
                if !source_half_extent.is_finite()
                    || source_half_extent.0.iter().any(|extent| *extent <= 0.0)
                {
                    return Err("cube surface source extent is invalid");
                }
                visible.push(VisibleCubeSurfacePatch {
                    patch,
                    mapping_region,
                    source_half_extent,
                });
            }
        }
        Ok(visible)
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

fn tile_bounds(index: usize, half_extent: f64, tiles: usize) -> (f64, f64) {
    let tile_width = 2.0 * half_extent / tiles as f64;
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
) -> Basis3 {
    let mut x = [0.0; 3];
    let mut y = [0.0; 3];
    let mut z = [0.0; 3];
    x[u_axis] = u_sign;
    y[v_axis] = v_sign;
    z[normal_axis] = normal_sign;
    Basis3([Vec3(x), Vec3(y), Vec3(z)])
}
