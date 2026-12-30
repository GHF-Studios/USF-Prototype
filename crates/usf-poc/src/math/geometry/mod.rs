//! Reusable geometry values and algorithms used by POC content and runtime.
//!
//! This module describes mathematical shapes and spatial regions. It does not
//! decide simulation meaning, residency, or how a workbench draws a result.

mod primitives;
pub use primitives::{
    Aabb3, Basis3, Cuboid3, Frustum3, OrientedBox3, OrientedRectangle3, Plane3, Sphere3,
    TriangleMesh3,
};

pub mod cube_surface;
pub use cube_surface::{
    CubeFace, CubeSurfaceAddress, CubeSurfaceGrid, CubeSurfaceGridInput, CubeSurfacePatch,
    CubeSurfaceTile,
};
pub mod hyperbolic3;
