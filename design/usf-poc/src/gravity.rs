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
