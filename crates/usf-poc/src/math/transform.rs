use super::{Matrix3, Point3, Vec3};

/// An affine map between two Euclidean coordinate charts.
///
/// The linear part acts on vectors. Translation affects points only. This
/// type records no chart identity, unit, or physical interpretation; those
/// belong to the content that composes the map.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AffineTransform3 {
    pub linear: Matrix3,
    pub translation: Vec3,
}

impl AffineTransform3 {
    pub const IDENTITY: Self = Self {
        linear: Matrix3::IDENTITY,
        translation: Vec3::ZERO,
    };

    pub const fn uniform_scale(scale: f64) -> Self {
        Self {
            linear: Matrix3::uniform_scale(scale),
            translation: Vec3::ZERO,
        }
    }

    pub fn map_point(self, point: Point3) -> Point3 {
        Point3(
            self.linear
                .transform(point.from_origin())
                .add(self.translation)
                .0,
        )
    }

    pub fn map_vector(self, vector: Vec3) -> Vec3 {
        self.linear.transform(vector)
    }

    /// Compose maps in application order: `self.compose(before)` applies
    /// `before` first and `self` second.
    pub fn compose(self, before: Self) -> Self {
        Self {
            linear: self.linear.multiply(before.linear),
            translation: self
                .linear
                .transform(before.translation)
                .add(self.translation),
        }
    }

    pub fn inverse(self) -> Option<Self> {
        let inverse_linear = self.linear.inverse()?;
        let inverse_translation = inverse_linear.transform(self.translation.scale(-1.0));
        inverse_translation.is_finite().then_some(Self {
            linear: inverse_linear,
            translation: inverse_translation,
        })
    }

    pub fn is_finite(self) -> bool {
        self.linear.is_finite() && self.translation.is_finite()
    }
}
