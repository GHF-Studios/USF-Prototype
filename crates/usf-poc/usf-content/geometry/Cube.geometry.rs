use crate::math::{
    Point3, Vec3,
    geometry::{
        CubeSurfaceAddress, CubeSurfaceGrid, CubeSurfaceGridInput, Cuboid3, Frustum3,
        TriangleMesh3, VisibleCubeSurfacePatch,
    },
};
use crate::usf_content::capabilities::mesh_partition::{MeshPartition, MeshPartitionCapability};

/// Cube-authored controls for turning a face into visible finer-scale regions.
/// The grid algorithm is reusable math; these values are this content's policy.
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

/// Local box geometry used by this POC's Cube content. Position and extent are
/// chart data; mass and other physical meaning live in their own domains.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CubeGeometry {
    pub center: Point3,
    pub half_extent: Vec3,
}

impl CubeGeometry {
    pub fn primitive(self) -> Cuboid3 {
        Cuboid3 {
            center: self.center,
            half_extent: self.half_extent,
        }
    }

    pub fn mesh(self) -> Option<TriangleMesh3> {
        self.primitive().mesh()
    }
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
                &CubeSurfaceGridInput {
                    parent,
                    center: self.center,
                    half_extent: self.half_extent,
                    child_units_in_parent,
                },
                frustum,
                refinement.aperture_half_depth_in_child_units,
            )
            .map(|patches: Vec<VisibleCubeSurfacePatch>| {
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
