use super::{
    super::{Point3, Vec3},
    Aabb3,
};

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

    pub fn evaluate(self, point: Point3) -> f64 {
        self.normal.dot(point.from_origin()) + self.offset
    }

    pub fn intersects_sphere(self, center: Point3, radius: f64) -> bool {
        if !self.is_valid() || !center.is_finite() || !radius.is_finite() || radius < 0.0 {
            return false;
        }
        let support = radius * self.normal.magnitude();
        let distance = self.evaluate(center);
        support.is_finite() && distance.is_finite() && distance + support >= 0.0
    }

    pub fn intersects_aabb(self, bounds: Aabb3) -> bool {
        if !self.is_valid() || !bounds.is_valid() {
            return false;
        }
        let positive_vertex = Point3(std::array::from_fn(|axis| {
            if self.normal.0[axis] >= 0.0 {
                bounds.max.0[axis]
            } else {
                bounds.min.0[axis]
            }
        }));
        let distance = self.evaluate(positive_vertex);
        distance.is_finite() && distance >= 0.0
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

    pub fn intersects_aabb(&self, bounds: Aabb3) -> bool {
        bounds.is_valid()
            && self
                .planes
                .iter()
                .all(|plane| plane.intersects_aabb(bounds))
    }
}
