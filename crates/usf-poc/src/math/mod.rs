//! POC mathematical values and algorithms shared by authored content.

pub mod geometry;
mod interpolation;
mod linear;
mod point;
mod root_finding;
mod transform;
pub mod vector;

pub use interpolation::{lerp_point3, lerp_scalar, lerp_vec2, lerp_vec3};
pub use linear::{Basis3, Matrix3};
pub use point::Point3;
pub use root_finding::{bisect_root, BisectionError};
pub use transform::AffineTransform3;
pub use vector::{Vec2, Vec3};
