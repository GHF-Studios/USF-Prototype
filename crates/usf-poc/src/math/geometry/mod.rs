//! Reusable geometry values and algorithms used by POC content and runtime.
//!
//! This module describes mathematical shapes and spatial regions. It does not
//! decide simulation meaning, residency, or how a workbench draws a result.

mod basis;
mod bounds;
mod mesh;
mod plane;
mod shapes;

pub use basis::Basis3;
pub use bounds::Aabb3;
pub use mesh::TriangleMesh3;
pub use plane::{Frustum3, Plane3};
pub use shapes::{Cuboid3, OrientedBox3, OrientedRectangle3, Sphere3};

pub mod cube_surface;
pub use cube_surface::{
    CubeFace, CubeSurfaceAddress, CubeSurfaceGrid, CubeSurfaceGridInput, CubeSurfacePatch,
    CubeSurfaceTile,
};
pub mod hyperbolic3;
