use super::Vec3;

/// A row-major 3×3 real matrix.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Matrix3(pub [[f64; 3]; 3]);

impl Matrix3 {
    pub const IDENTITY: Self = Self([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]);

    pub const fn uniform_scale(scale: f64) -> Self {
        Self([[scale, 0.0, 0.0], [0.0, scale, 0.0], [0.0, 0.0, scale]])
    }

    pub fn from_columns(columns: [Vec3; 3]) -> Self {
        Self(std::array::from_fn(|row| {
            std::array::from_fn(|column| columns[column].0[row])
        }))
    }

    pub fn columns(self) -> [Vec3; 3] {
        std::array::from_fn(|column| Vec3(std::array::from_fn(|row| self.0[row][column])))
    }

    pub fn transform(self, vector: Vec3) -> Vec3 {
        Vec3(std::array::from_fn(|row| {
            (0..3)
                .map(|column| self.0[row][column] * vector.0[column])
                .sum()
        }))
    }

    pub fn multiply(self, other: Self) -> Self {
        Self(std::array::from_fn(|row| {
            std::array::from_fn(|column| {
                (0..3)
                    .map(|inner| self.0[row][inner] * other.0[inner][column])
                    .sum()
            })
        }))
    }

    pub fn scale(self, factor: f64) -> Self {
        Self(self.0.map(|row| row.map(|value| value * factor)))
    }

    pub fn transpose(self) -> Self {
        Self(std::array::from_fn(|row| {
            std::array::from_fn(|column| self.0[column][row])
        }))
    }

    pub fn determinant(self) -> f64 {
        let m = self.0;
        m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
            - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
            + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
    }

    pub fn inverse(self) -> Option<Self> {
        if !self.is_finite() {
            return None;
        }
        let scale = self
            .0
            .iter()
            .flatten()
            .map(|value| value.abs())
            .fold(0.0, f64::max);
        if scale == 0.0 {
            return None;
        }

        // Normalize first so elimination stays in a bounded numeric range.
        // The inverse of the original matrix is the normalized inverse / scale.
        let mut augmented = [[0.0; 6]; 3];
        for row in 0..3 {
            for column in 0..3 {
                augmented[row][column] = self.0[row][column] / scale;
            }
            augmented[row][row + 3] = 1.0;
        }

        for pivot in 0..3 {
            let best_row = (pivot..3).max_by(|left, right| {
                augmented[*left][pivot]
                    .abs()
                    .total_cmp(&augmented[*right][pivot].abs())
            })?;
            if augmented[best_row][pivot] == 0.0 {
                return None;
            }
            augmented.swap(pivot, best_row);

            let divisor = augmented[pivot][pivot];
            for value in &mut augmented[pivot] {
                *value /= divisor;
            }
            for row in 0..3 {
                if row == pivot {
                    continue;
                }
                let factor = augmented[row][pivot];
                for column in 0..6 {
                    augmented[row][column] -= factor * augmented[pivot][column];
                }
            }
        }

        let inverse = Self(std::array::from_fn(|row| {
            std::array::from_fn(|column| augmented[row][column + 3] / scale)
        }));
        inverse.is_finite().then_some(inverse)
    }

    pub fn is_finite(self) -> bool {
        self.0.iter().flatten().all(|value| value.is_finite())
    }
}

/// Orthonormal local axes expressed in a target coordinate system.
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

    pub fn matrix(self) -> Matrix3 {
        Matrix3::from_columns(self.0)
    }

    pub fn rows(self) -> [[f64; 3]; 3] {
        self.matrix().0
    }

    pub fn is_orthonormal(self, tolerance: f64) -> bool {
        tolerance.is_finite()
            && tolerance >= 0.0
            && self.0.iter().all(|axis| axis.is_finite())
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
        tolerance.is_finite()
            && tolerance >= 0.0
            && determinant.is_finite()
            && (determinant - 1.0).abs() <= tolerance
    }

    pub fn is_rotation(self, tolerance: f64) -> bool {
        self.is_orthonormal(tolerance) && self.is_right_handed(tolerance)
    }
}
