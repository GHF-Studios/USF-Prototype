use super::super::Vec3;

/// Orthonormal local x, y, and z axes expressed in a target coordinate system.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Basis3(pub [Vec3; 3]);

impl Basis3 {
    pub const IDENTITY: Self = Self([
        Vec3([1.0, 0.0, 0.0]),
        Vec3([0.0, 1.0, 0.0]),
        Vec3([0.0, 0.0, 1.0]),
    ]);

    pub fn transform(self, local: Vec3) -> Vec3 {
        self.0[0]
            .scale(local.0[0])
            .add(self.0[1].scale(local.0[1]))
            .add(self.0[2].scale(local.0[2]))
    }

    /// Resolve a vector in the target frame back onto these local axes.
    /// This is the inverse when the basis is orthonormal.
    pub fn inverse_transform(self, target: Vec3) -> Vec3 {
        Vec3(self.0.map(|axis| target.dot(axis)))
    }

    pub fn rows(self) -> [[f64; 3]; 3] {
        std::array::from_fn(|row| std::array::from_fn(|column| self.0[column].0[row]))
    }

    pub fn is_orthonormal(self, tolerance: f64) -> bool {
        self.0.iter().all(|axis| axis.is_finite())
            && (0..3).all(|left| {
                (0..3).all(|right| {
                    let dot = self.0[left].dot(self.0[right]);
                    let expected = if left == right { 1.0 } else { 0.0 };
                    dot.is_finite() && (dot - expected).abs() <= tolerance
                })
            })
    }

    pub fn is_right_handed(self, tolerance: f64) -> bool {
        let determinant = self.0[0].cross(self.0[1]).dot(self.0[2]);
        determinant.is_finite() && (determinant - 1.0).abs() <= tolerance
    }

    pub fn is_rotation(self, tolerance: f64) -> bool {
        self.is_orthonormal(tolerance) && self.is_right_handed(tolerance)
    }
}
