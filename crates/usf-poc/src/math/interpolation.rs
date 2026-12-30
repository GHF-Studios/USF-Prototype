use super::{Point3, Vec2, Vec3};

/// Linear interpolation, with fractions outside `[0, 1]` representing
/// extrapolation.
pub fn lerp_scalar(start: f64, end: f64, fraction: f64) -> f64 {
    start + (end - start) * fraction
}

pub fn lerp_vec2(start: Vec2, end: Vec2, fraction: f64) -> Vec2 {
    start + (end - start) * fraction
}

pub fn lerp_vec3(start: Vec3, end: Vec3, fraction: f64) -> Vec3 {
    start + (end - start) * fraction
}

pub fn lerp_point3(start: Point3, end: Point3, fraction: f64) -> Point3 {
    start + (end - start) * fraction
}
