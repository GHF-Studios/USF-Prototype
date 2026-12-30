use super::super::Vec3;

/// A half-space boundary in one coordinate chart.
///
/// `normal · point + offset >= 0` is the accepted side. The normal need not
/// be normalized; intersection tests use the same scale on distance and
/// support radius.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plane3 {
    pub normal: Vec3,
    pub offset: f64,
}

impl Plane3 {
    pub fn from_coefficients(coefficients: [f64; 4]) -> Option<Self> {
        let plane = Self {
            normal: Vec3([coefficients[0], coefficients[1], coefficients[2]]),
            offset: coefficients[3],
        };
        plane.is_valid().then_some(plane)
    }

    pub fn is_valid(self) -> bool {
        self.normal.is_finite()
            && self.normal.squared_length().is_finite()
            && self.normal.squared_length() > 0.0
            && self.offset.is_finite()
    }

    pub fn evaluate(self, point: Vec3) -> f64 {
        self.normal.dot(point) + self.offset
    }
}

/// Convex view volume described by its inward-facing boundary planes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Frustum3 {
    planes: Vec<Plane3>,
}

impl Frustum3 {
    pub fn new(planes: impl IntoIterator<Item = Plane3>) -> Option<Self> {
        let planes: Vec<_> = planes.into_iter().collect();
        planes
            .iter()
            .all(|plane| plane.is_valid())
            .then_some(Self { planes })
    }

    pub fn from_coefficients(planes: impl IntoIterator<Item = [f64; 4]>) -> Option<Self> {
        Self::new(
            planes
                .into_iter()
                .map(Plane3::from_coefficients)
                .collect::<Option<Vec<_>>>()?,
        )
    }

    pub fn is_valid(&self) -> bool {
        self.planes.iter().all(|plane| plane.is_valid())
    }

    pub fn planes(&self) -> &[Plane3] {
        &self.planes
    }
}
