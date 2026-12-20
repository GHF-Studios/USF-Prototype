use usf::{domain::PerScale, field::FieldKey};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vec3(pub [f64; 3]);

impl Vec3 {
    fn add(self, other: Self) -> Self {
        Self(std::array::from_fn(|axis| self.0[axis] + other.0[axis]))
    }

    fn subtract(self, other: Self) -> Self {
        Self(std::array::from_fn(|axis| self.0[axis] - other.0[axis]))
    }

    fn scale(self, factor: f64) -> Self {
        Self(self.0.map(|axis| axis * factor))
    }

    fn squared_length(self) -> f64 {
        self.0.iter().map(|axis| axis * axis).sum()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PointMass {
    pub mass: f64,
    pub position: Vec3,
    pub velocity: Vec3,
}

pub struct PointMasses;

impl FieldKey for PointMasses {
    type Value = [PointMass; 2];
    type Domain = PerScale;
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GravitySettings {
    pub dt: f64,
    pub gravitational_constant: f64,
    pub softening: f64,
}

impl Default for GravitySettings {
    fn default() -> Self {
        Self {
            dt: 0.01,
            gravitational_constant: 1.0,
            softening: 0.1,
        }
    }
}

impl GravitySettings {
    pub fn is_valid(self) -> bool {
        self.dt.is_finite()
            && self.dt > 0.0
            && self.gravitational_constant.is_finite()
            && self.gravitational_constant >= 0.0
            && self.softening.is_finite()
            && self.softening >= 0.0
    }
}

pub fn initial_masses() -> [PointMass; 2] {
    [
        PointMass {
            mass: 1.0,
            position: Vec3([-1.0, 0.0, 0.0]),
            velocity: Vec3([0.0; 3]),
        },
        PointMass {
            mass: 1.0,
            position: Vec3([1.0, 0.0, 0.0]),
            velocity: Vec3([0.0; 3]),
        },
    ]
}

pub fn step_masses(
    masses: &[PointMass; 2],
    dt: f64,
    gravitational_constant: f64,
    softening: f64,
) -> [PointMass; 2] {
    let soften = softening.abs().max(f64::EPSILON);
    let acceleration = |bodies: &[PointMass; 2], index: usize| {
        let other = &bodies[1 - index];
        let displacement = other.position.subtract(bodies[index].position);
        let distance_squared = displacement.squared_length() + soften * soften;
        let scale = gravitational_constant * other.mass / distance_squared.powf(1.5);
        displacement.scale(scale)
    };

    let initial_acceleration: [Vec3; 2] = std::array::from_fn(|index| acceleration(masses, index));
    let half_dt_squared = 0.5 * dt * dt;
    let moved = std::array::from_fn(|index| {
        let body = masses[index];
        PointMass {
            mass: body.mass,
            position: body
                .position
                .add(body.velocity.scale(dt))
                .add(initial_acceleration[index].scale(half_dt_squared)),
            velocity: body.velocity,
        }
    });
    let next_acceleration: [Vec3; 2] = std::array::from_fn(|index| acceleration(&moved, index));

    std::array::from_fn(|index| PointMass {
        velocity: moved[index].velocity.add(
            initial_acceleration[index]
                .add(next_acceleration[index])
                .scale(0.5 * dt),
        ),
        ..moved[index]
    })
}
