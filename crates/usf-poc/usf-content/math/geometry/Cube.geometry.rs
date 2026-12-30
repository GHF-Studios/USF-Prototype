use std::num::NonZeroU8;

use crate::math::{
    Basis3, Point3, Vec2, Vec3,
    geometry::{Aabb3, Frustum3, OrientedBox3, OrientedRectangle3, TriangleMesh3},
};
use crate::usf_content::capabilities::mesh_partition::{MeshPartition, MeshPartitionCapability};

/// Stable address of a quad region on one face of this Cube.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct CubeSurfaceAddress {
    pub face: CubeFace,
    pub tiles: Vec<CubeSurfaceTile>,
}

impl CubeSurfaceAddress {
    /// Whether this address contains `other` as a finer region on the same
    /// Cube face.
    pub fn contains_region(&self, other: &Self) -> bool {
        self.face == other.face
            && self.tiles.len() <= other.tiles.len()
            && other.tiles.starts_with(&self.tiles)
    }
}

/// One subdivision coordinate in a surface address. Including the grid size
/// prevents a tile address from changing meaning when its refinement policy changes.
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

#[derive(Clone, Debug, PartialEq)]
struct CubeSurfacePatch {
    address: CubeSurfaceAddress,
    source_units_in_target: f64,
    surface_in_parent: OrientedRectangle3,
}

struct VisibleCubeSurfacePatch {
    patch: CubeSurfacePatch,
    mapping_region: OrientedBox3,
    source_half_extent: Vec3,
}

/// Equal quad subdivision of Cube faces. Face topology and address meaning are
/// Cube-specific, so this implementation lives with the authored Cube unit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct CubeSurfaceGrid {
    tiles_per_axis: NonZeroU8,
}

impl CubeSurfaceGrid {
    fn new(tiles_per_axis: u8) -> Option<Self> {
        NonZeroU8::new(tiles_per_axis).map(|tiles_per_axis| Self { tiles_per_axis })
    }

    const fn tiles_per_axis(self) -> u8 {
        self.tiles_per_axis.get()
    }

    fn visible_patches(
        self,
        bounds: Aabb3,
        parent: Option<CubeSurfaceAddress>,
        child_units_in_parent: f64,
        frustum: &Frustum3,
        aperture_half_depth_in_child_units: f64,
    ) -> Result<Vec<VisibleCubeSurfacePatch>, &'static str> {
        if !bounds.is_valid()
            || (0..3).any(|axis| bounds.min.0[axis] >= bounds.max.0[axis])
            || !child_units_in_parent.is_finite()
            || child_units_in_parent <= 0.0
            || !frustum.is_valid()
            || !aperture_half_depth_in_child_units.is_finite()
            || aperture_half_depth_in_child_units <= 0.0
        {
            return Err("invalid cube surface view query");
        }

        let center = bounds.center().ok_or("cube bounds are invalid")?;
        let half_extent = bounds.half_extent().ok_or("cube bounds are invalid")?;
        let faces = parent
            .as_ref()
            .map(|parent| vec![parent.face])
            .unwrap_or_else(|| CubeFace::ALL.to_vec());
        let tiles = usize::from(self.tiles_per_axis());
        let mut visible = Vec::new();
        for face in faces {
            for row in 0..tiles {
                for column in 0..tiles {
                    let (normal_axis, normal_sign, u_axis, u_sign, v_axis, v_sign) =
                        if parent.is_some() {
                            (2, 1.0, 0, 1.0, 1, 1.0)
                        } else {
                            face.axes()
                        };
                    let (u_center, u_half_extent) =
                        tile_bounds(column, half_extent.0[u_axis], tiles);
                    let (v_center, v_half_extent) = tile_bounds(row, half_extent.0[v_axis], tiles);
                    let patch_center = if parent.is_some() {
                        Point3([u_center, v_center, 0.0])
                    } else {
                        let mut patch_center = center;
                        patch_center.0[normal_axis] += normal_sign * half_extent.0[normal_axis];
                        patch_center.0[u_axis] += u_sign * u_center;
                        patch_center.0[v_axis] += v_sign * v_center;
                        patch_center
                    };
                    let basis = if parent.is_some() {
                        Basis3::IDENTITY
                    } else {
                        face_basis(normal_axis, normal_sign, u_axis, u_sign, v_axis, v_sign)
                    };
                    let mut path = parent
                        .as_ref()
                        .map_or_else(Vec::new, |parent| parent.tiles.clone());
                    path.push(CubeSurfaceTile {
                        tiles_per_axis: self.tiles_per_axis,
                        column: column as u8,
                        row: row as u8,
                    });
                    let patch = CubeSurfacePatch {
                        address: CubeSurfaceAddress { face, tiles: path },
                        source_units_in_target: child_units_in_parent,
                        surface_in_parent: OrientedRectangle3 {
                            center: patch_center,
                            half_extent: Vec2([u_half_extent, v_half_extent]),
                            basis_in_target: basis,
                        },
                    };
                    if !patch.surface_in_parent.is_valid() {
                        return Err("invalid cube surface mapping");
                    }
                    let half_depth =
                        aperture_half_depth_in_child_units * patch.source_units_in_target;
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
            }
        }
        Ok(visible)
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

/// Cube-specific controls for face-to-region refinement.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CubeSurfaceRefinement {
    grid: CubeSurfaceGrid,
    aperture_half_depth_in_child_units: f64,
}

impl CubeSurfaceRefinement {
    pub fn new(tiles_per_axis: u8, aperture_half_depth_in_child_units: f64) -> Option<Self> {
        if !aperture_half_depth_in_child_units.is_finite()
            || aperture_half_depth_in_child_units <= 0.0
        {
            return None;
        }
        Some(Self {
            grid: CubeSurfaceGrid::new(tiles_per_axis)?,
            aperture_half_depth_in_child_units,
        })
    }

    pub const fn tiles_per_axis(self) -> u8 {
        self.grid.tiles_per_axis()
    }

    pub const fn aperture_half_depth_in_child_units(self) -> f64 {
        self.aperture_half_depth_in_child_units
    }
}

/// Local box geometry authored by this POC's Cube content.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CubeGeometry {
    pub bounds: Aabb3,
}

impl CubeGeometry {
    pub const fn from_bounds(bounds: Aabb3) -> Self {
        Self { bounds }
    }

    pub fn from_center_half_extent(center: Point3, half_extent: Vec3) -> Option<Self> {
        Aabb3::from_center_half_extent(center, half_extent).map(|bounds| Self { bounds })
    }

    pub fn mesh(self) -> Option<TriangleMesh3> {
        cube_mesh(self.bounds)
    }
}

fn cube_mesh(bounds: Aabb3) -> Option<TriangleMesh3> {
    if !bounds.is_valid() || (0..3).any(|axis| bounds.min.0[axis] >= bounds.max.0[axis]) {
        return None;
    }
    let [x0, y0, z0] = bounds.min.0;
    let [x1, y1, z1] = bounds.max.0;
    Some(TriangleMesh3 {
        vertices: vec![
            Point3([x0, y0, z0]),
            Point3([x1, y0, z0]),
            Point3([x1, y1, z0]),
            Point3([x0, y1, z0]),
            Point3([x0, y0, z1]),
            Point3([x1, y0, z1]),
            Point3([x1, y1, z1]),
            Point3([x0, y1, z1]),
        ],
        triangles: vec![
            [0, 2, 1],
            [0, 3, 2],
            [4, 5, 6],
            [4, 6, 7],
            [0, 1, 5],
            [0, 5, 4],
            [1, 2, 6],
            [1, 6, 5],
            [2, 3, 7],
            [2, 7, 6],
            [3, 0, 4],
            [3, 4, 7],
        ],
    })
}

impl MeshPartitionCapability for CubeGeometry {
    type Address = CubeSurfaceAddress;
    type Policy = CubeSurfaceRefinement;

    fn visible_partitions(
        &self,
        refinement: Self::Policy,
        parent: Option<Self::Address>,
        child_units_in_parent: f64,
        frustum: &Frustum3,
    ) -> Result<Vec<MeshPartition<Self::Address>>, &'static str> {
        refinement
            .grid
            .visible_patches(
                self.bounds,
                parent,
                child_units_in_parent,
                frustum,
                refinement.aperture_half_depth_in_child_units,
            )
            .map(|patches| {
                patches
                    .into_iter()
                    .map(|visible| MeshPartition {
                        address: visible.patch.address,
                        source_units_in_target: visible.patch.source_units_in_target,
                        mapping_region: visible.mapping_region,
                        source_half_extent: visible.source_half_extent,
                    })
                    .collect()
            })
    }
}
