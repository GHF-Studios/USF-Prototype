//! Reusable geometry values and algorithms used by POC content and runtime.
//!
//! This module describes mathematical shapes and spatial regions. It does not
//! decide simulation meaning, residency, or how a workbench draws a result.

mod primitives;
pub use primitives::{Aabb3, Cuboid3, Mat3, OrientedBox3, Sphere3, TriangleMesh3};

pub mod hyperbolic3;
