//! A small, standalone H³ gravity experiment for the POC.
//!
//! This module uses the hyperboloid model of three-dimensional hyperbolic
//! space with constant sectional curvature `-1 / curvature_radius²`. A point
//! is stored as four ambient coordinates with Minkowski signature `(-,+,+,+)`;
//! it is still a point in a three-dimensional manifold, not a fourth physical
//! spatial dimension. A velocity or acceleration is an ambient four-vector
//! constrained to the tangent space at its corresponding point.
//!
//! The gravity law is the rotationally symmetric harmonic point-mass law in
//! H³. At geodesic distance `r`, its acceleration magnitude is
//! `G * source_mass / (L² * sinh(r/L)²)` and points along the shortest
//! geodesic toward the source. It approaches the Euclidean inverse-square law
//! as `r` approaches zero. This is a Newtonian-style force law on a static
//! hyperbolic spatial manifold. It is not General Relativity, does not make
//! the metric respond to mass, and does not model relativistic time.
//!
//! The POC's `HyperbolicGravityKernel` performs one velocity-Verlet-like step:
//! half force kick in the current tangent spaces, exponential-map drift,
//! parallel transport of velocity along each drift geodesic, then the second
//! half kick. This module owns only the geometry operations; the content
//! Kernel obtains acceleration through the H³ Gravity Field. It intentionally
//! does not interoperate with the POC's Euclidean `Vec3`, orbit classifier, or
//! cross-scale transport.

use std::fmt;

/// Errors from invalid geometry, states, parameters, or numerical overflow.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum H3Error {
    InvalidCurvatureRadius,
    InvalidPoint,
    InvalidTangent,
    InvalidMass,
    InvalidGravitationalConstant,
    InvalidTimeStep,
    CoincidentBodies,
    NumericalOverflow,
}

impl fmt::Display for H3Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::InvalidCurvatureRadius => "H³ curvature radius must be finite and positive",
            Self::InvalidPoint => "point is not a finite point on the upper H³ hyperboloid",
            Self::InvalidTangent => "vector is not a finite tangent at the supplied H³ point",
            Self::InvalidMass => "mass must be finite and nonnegative",
            Self::InvalidGravitationalConstant => {
                "gravitational constant must be finite and nonnegative"
            }
            Self::InvalidTimeStep => "time step must be finite and positive",
            Self::CoincidentBodies => "pair force is undefined for coincident point sources",
            Self::NumericalOverflow => "H³ operation produced a non-finite or invalid result",
        })
    }
}

impl std::error::Error for H3Error {}

/// Three-dimensional hyperbolic space represented as a hyperboloid in
/// four-dimensional Minkowski space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hyperbolic3 {
    curvature_radius: f64,
}

impl Hyperbolic3 {
    /// Constructs H³ with curvature `-1 / curvature_radius²`.
    pub fn new(curvature_radius: f64) -> Result<Self, H3Error> {
        if !curvature_radius.is_finite() || curvature_radius <= 0.0 {
            return Err(H3Error::InvalidCurvatureRadius);
        }
        Ok(Self { curvature_radius })
    }

    /// The curvature radius `L`; sectional curvature is `-1 / L²`.
    pub const fn curvature_radius(self) -> f64 {
        self.curvature_radius
    }

    /// Builds a point from ambient coordinates and verifies the upper-sheet
    /// hyperboloid constraint `-t² + x² + y² + z² = -L²`, with `t > 0`.
    pub fn point(self, coordinates: [f64; 4]) -> Result<H3Point, H3Error> {
        let point = H3Point { coordinates };
        if !self.valid_point(point) {
            return Err(H3Error::InvalidPoint);
        }
        Ok(point)
    }

    /// Builds a point from the spatial coordinates of its ambient embedding.
    /// The time-like coordinate is computed on the upper sheet. These three
    /// values are embedding coordinates, not global Euclidean coordinates or
    /// geodesic distances.
    pub fn point_from_embedding_xyz(self, xyz: [f64; 3]) -> Result<H3Point, H3Error> {
        if !xyz.iter().all(|coordinate| coordinate.is_finite()) {
            return Err(H3Error::InvalidPoint);
        }
        let radius_squared = xyz.iter().map(|value| value * value).sum::<f64>();
        let time = (self.curvature_radius * self.curvature_radius + radius_squared).sqrt();
        self.point([time, xyz[0], xyz[1], xyz[2]])
    }

    /// Builds an ambient vector and verifies it is tangent at `at`, i.e.
    /// `<at, vector>_M = 0`.
    pub fn tangent(self, at: H3Point, components: [f64; 4]) -> Result<H3Tangent, H3Error> {
        if !self.valid_point(at) {
            return Err(H3Error::InvalidPoint);
        }
        let tangent = H3Tangent { components };
        if !components.iter().all(|value| value.is_finite())
            || !approximately_zero(
                minkowski_dot(at.coordinates, components),
                dot_scale(at.coordinates, components),
            )
        {
            return Err(H3Error::InvalidTangent);
        }
        Ok(tangent)
    }

    /// Builds a tangent vector from its three spatial ambient components,
    /// solving the tangency constraint for the time-like component.
    pub fn tangent_from_embedding_xyz(
        self,
        at: H3Point,
        xyz: [f64; 3],
    ) -> Result<H3Tangent, H3Error> {
        if !self.valid_point(at) || !xyz.iter().all(|value| value.is_finite()) {
            return Err(H3Error::InvalidTangent);
        }
        let coordinates = at.coordinates;
        let time_component =
            (coordinates[1] * xyz[0] + coordinates[2] * xyz[1] + coordinates[3] * xyz[2])
                / coordinates[0];
        self.tangent(at, [time_component, xyz[0], xyz[1], xyz[2]])
    }

    /// Geodesic distance between two H³ points.
    pub fn distance(self, from: H3Point, to: H3Point) -> Result<f64, H3Error> {
        self.validate_pair(from, to)?;
        let l2 = self.curvature_radius * self.curvature_radius;
        let cosh_distance = (-minkowski_dot(from.coordinates, to.coordinates) / l2).max(1.0);
        let distance = self.curvature_radius * cosh_distance.acosh();
        distance
            .is_finite()
            .then_some(distance)
            .ok_or(H3Error::NumericalOverflow)
    }

    /// Unit tangent at `from` pointing along the shortest geodesic toward
    /// `to`. Coincident points have no unique direction and return an error.
    pub fn direction_to(self, from: H3Point, to: H3Point) -> Result<H3Tangent, H3Error> {
        let distance = self.distance(from, to)?;
        if distance <= self.curvature_radius * f64::EPSILON {
            return Err(H3Error::CoincidentBodies);
        }
        let ratio = distance / self.curvature_radius;
        let denominator = self.curvature_radius * ratio.sinh();
        if !denominator.is_finite() || denominator <= 0.0 {
            return Err(H3Error::NumericalOverflow);
        }
        let cosh = ratio.cosh();
        let toward = add4(to.coordinates, scale4(from.coordinates, -cosh));
        let direction = scale4(toward, 1.0 / denominator);
        self.project_tangent(from, direction)
    }

    /// The point reached after moving with tangent velocity for `duration`
    /// along the corresponding H³ geodesic (the Riemannian exponential map).
    pub fn exp_map(
        self,
        at: H3Point,
        tangent: H3Tangent,
        duration: f64,
    ) -> Result<H3Point, H3Error> {
        self.validate_tangent(at, tangent)?;
        if !duration.is_finite() {
            return Err(H3Error::InvalidTimeStep);
        }
        let speed_squared = minkowski_dot(tangent.components, tangent.components);
        if !speed_squared.is_finite() || speed_squared < -tolerance(speed_squared.abs()) {
            return Err(H3Error::InvalidTangent);
        }
        let speed = speed_squared.max(0.0).sqrt();
        if speed == 0.0 || duration == 0.0 {
            return Ok(at);
        }
        let distance_ratio = speed * duration / self.curvature_radius;
        let moved = add4(
            scale4(at.coordinates, distance_ratio.cosh()),
            scale4(
                tangent.components,
                self.curvature_radius * distance_ratio.sinh() / speed,
            ),
        );
        // The exact exponential remains on the hyperboloid. Reconstruct the
        // time-like coordinate from the spatial embedding coordinates so the
        // represented point satisfies that constraint after rounding too.
        self.point_from_embedding_xyz([moved[1], moved[2], moved[3]])
            .map_err(|_| H3Error::NumericalOverflow)
    }

    /// Parallel-transports a tangent vector from `from` to `to` along their
    /// unique shortest geodesic. This is required when comparing or updating
    /// velocity vectors at different H³ points.
    pub fn parallel_transport(
        self,
        from: H3Point,
        to: H3Point,
        tangent: H3Tangent,
    ) -> Result<H3Tangent, H3Error> {
        self.validate_tangent(from, tangent)?;
        self.validate_pair(from, to)?;
        let denominator = self.curvature_radius * self.curvature_radius
            - minkowski_dot(from.coordinates, to.coordinates);
        if !denominator.is_finite() || denominator <= 0.0 {
            return Err(H3Error::NumericalOverflow);
        }
        let coefficient = minkowski_dot(tangent.components, to.coordinates) / denominator;
        let transported = add4(
            tangent.components,
            scale4(add4(from.coordinates, to.coordinates), coefficient),
        );
        self.project_tangent(to, transported)
            .map_err(|_| H3Error::NumericalOverflow)
    }

    /// Acceleration of `target` due to a point source at `source` using the
    /// 3D hyperbolic inverse-`sinh²` law. The returned acceleration is tangent
    /// at `target`; `source_mass` is the source mass only.
    pub fn point_mass_acceleration(
        self,
        target: H3Point,
        source: H3Point,
        source_mass: f64,
        gravitational_constant: f64,
    ) -> Result<H3Tangent, H3Error> {
        if !source_mass.is_finite() || source_mass < 0.0 {
            return Err(H3Error::InvalidMass);
        }
        if !gravitational_constant.is_finite() || gravitational_constant < 0.0 {
            return Err(H3Error::InvalidGravitationalConstant);
        }
        let distance = self.distance(target, source)?;
        if distance <= self.curvature_radius * f64::EPSILON {
            return Err(H3Error::CoincidentBodies);
        }
        let ratio = distance / self.curvature_radius;
        let sinh = ratio.sinh();
        if !sinh.is_finite() || sinh <= 0.0 {
            return Err(H3Error::NumericalOverflow);
        }
        let magnitude = gravitational_constant * source_mass
            / (self.curvature_radius * self.curvature_radius * sinh * sinh);
        if !magnitude.is_finite() {
            return Err(H3Error::NumericalOverflow);
        }
        let direction = self.direction_to(target, source)?;
        self.tangent(target, scale4(direction.components, magnitude))
            .map_err(|_| H3Error::NumericalOverflow)
    }

    fn valid_point(self, point: H3Point) -> bool {
        if !point.coordinates.iter().all(|value| value.is_finite()) || point.coordinates[0] <= 0.0 {
            return false;
        }
        let l2 = self.curvature_radius * self.curvature_radius;
        let norm = minkowski_dot(point.coordinates, point.coordinates);
        approximately_zero(
            norm + l2,
            dot_scale(point.coordinates, point.coordinates) + l2,
        )
    }

    fn validate_pair(self, first: H3Point, second: H3Point) -> Result<(), H3Error> {
        if self.valid_point(first) && self.valid_point(second) {
            Ok(())
        } else {
            Err(H3Error::InvalidPoint)
        }
    }

    fn validate_tangent(self, at: H3Point, tangent: H3Tangent) -> Result<(), H3Error> {
        if !self.valid_point(at) {
            return Err(H3Error::InvalidPoint);
        }
        if !tangent.components.iter().all(|value| value.is_finite())
            || !approximately_zero(
                minkowski_dot(at.coordinates, tangent.components),
                dot_scale(at.coordinates, tangent.components),
            )
        {
            return Err(H3Error::InvalidTangent);
        }
        Ok(())
    }

    fn project_tangent(self, at: H3Point, vector: [f64; 4]) -> Result<H3Tangent, H3Error> {
        if !self.valid_point(at) {
            return Err(H3Error::InvalidPoint);
        }
        if !vector.iter().all(|value| value.is_finite()) {
            return Err(H3Error::InvalidTangent);
        }
        let l2 = self.curvature_radius * self.curvature_radius;
        let normal_component = minkowski_dot(at.coordinates, vector) / l2;
        let projected = add4(vector, scale4(at.coordinates, normal_component));
        let tangent = H3Tangent {
            components: projected,
        };
        self.validate_tangent(at, tangent)
            .map_err(|_| H3Error::NumericalOverflow)?;
        Ok(tangent)
    }

    fn validate_body(self, body: H3Body) -> Result<(), H3Error> {
        if !body.mass.is_finite() || body.mass < 0.0 {
            return Err(H3Error::InvalidMass);
        }
        self.validate_tangent(body.position, body.velocity)
    }

    /// Add a scaled tangent acceleration to a velocity at the same point.
    pub fn add_tangent(
        self,
        at: H3Point,
        first: H3Tangent,
        second: H3Tangent,
        scale: f64,
    ) -> Result<H3Tangent, H3Error> {
        self.validate_tangent(at, first)?;
        self.validate_tangent(at, second)?;
        self.project_tangent(at, add4(first.components, scale4(second.components, scale)))
    }
}

/// A validated point on the upper sheet of an H³ hyperboloid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct H3Point {
    coordinates: [f64; 4],
}

impl H3Point {
    /// Ambient Minkowski coordinates in `(-,+,+,+)` order.
    pub const fn ambient_coordinates(self) -> [f64; 4] {
        self.coordinates
    }
}

/// A validated tangent vector at an H³ point. Values are ambient Minkowski
/// components; their physical norm is computed with the induced H³ metric.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct H3Tangent {
    components: [f64; 4],
}

impl H3Tangent {
    /// Ambient components in `(-,+,+,+)` order.
    pub const fn ambient_components(self) -> [f64; 4] {
        self.components
    }

    /// Riemannian magnitude, requiring a valid tangent (validated on creation
    /// and rechecked by operations that consume it).
    pub fn magnitude(self) -> Result<f64, H3Error> {
        let squared = minkowski_dot(self.components, self.components);
        if !squared.is_finite() || squared < -tolerance(squared.abs()) {
            return Err(H3Error::InvalidTangent);
        }
        Ok(squared.max(0.0).sqrt())
    }
}

/// A point mass in the standalone H³ experiment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct H3Body {
    mass: f64,
    position: H3Point,
    velocity: H3Tangent,
}

impl H3Body {
    /// Constructs a body after checking finite nonnegative mass and that its
    /// velocity is tangent at its position for the provided geometry.
    pub fn new(
        geometry: Hyperbolic3,
        mass: f64,
        position: H3Point,
        velocity: H3Tangent,
    ) -> Result<Self, H3Error> {
        let body = Self {
            mass,
            position,
            velocity,
        };
        geometry.validate_body(body)?;
        Ok(body)
    }

    pub const fn mass(self) -> f64 {
        self.mass
    }

    pub const fn position(self) -> H3Point {
        self.position
    }

    pub const fn velocity(self) -> H3Tangent {
        self.velocity
    }
}

fn minkowski_dot(first: [f64; 4], second: [f64; 4]) -> f64 {
    -first[0] * second[0] + first[1] * second[1] + first[2] * second[2] + first[3] * second[3]
}

fn dot_scale(first: [f64; 4], second: [f64; 4]) -> f64 {
    first[0].abs() * second[0].abs()
        + first[1].abs() * second[1].abs()
        + first[2].abs() * second[2].abs()
        + first[3].abs() * second[3].abs()
}

fn approximately_zero(value: f64, scale: f64) -> bool {
    value.is_finite() && scale.is_finite() && value.abs() <= tolerance(scale)
}

fn tolerance(scale: f64) -> f64 {
    128.0 * f64::EPSILON * scale.max(1.0)
}

fn add4(first: [f64; 4], second: [f64; 4]) -> [f64; 4] {
    [
        first[0] + second[0],
        first[1] + second[1],
        first[2] + second[2],
        first[3] + second[3],
    ]
}

fn scale4(value: [f64; 4], scale: f64) -> [f64; 4] {
    [
        value[0] * scale,
        value[1] * scale,
        value[2] * scale,
        value[3] * scale,
    ]
}
