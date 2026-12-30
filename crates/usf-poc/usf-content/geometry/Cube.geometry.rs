use crate::math::{
    geometry::{
        CubeSurfaceAddress, CubeSurfaceGrid, CubeSurfaceGridInput, CubeSurfacePatch, Cuboid3,
        TriangleMesh3,
    },
    Point3, Vec3,
};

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

    pub fn surface_patches(
        self,
        grid: CubeSurfaceGrid,
        parent: Option<CubeSurfaceAddress>,
        child_units_in_parent: f64,
    ) -> Result<Vec<CubeSurfacePatch>, &'static str> {
        grid.patches(&CubeSurfaceGridInput {
            parent,
            center: self.center,
            half_extent: self.half_extent,
            child_units_in_parent,
        })
    }
}
