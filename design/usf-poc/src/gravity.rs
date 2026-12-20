use crate::phenomena::PhenomenonId;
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

    pub fn magnitude(self) -> f64 {
        self.squared_length().sqrt()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PointMass {
    pub phenomenon: PhenomenonId,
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

/// A continuous gravitational-acceleration field computed from the current masses.
/// Samples are evaluated at a requested 3D position; the field is not a stored grid.
pub struct GravitationalField<'a> {
    sources: &'a [PointMass; 2],
    settings: GravitySettings,
}

impl<'a> GravitationalField<'a> {
    pub fn new(sources: &'a [PointMass; 2], settings: GravitySettings) -> Self {
        Self { sources, settings }
    }

    pub fn sample(&self, position: Vec3) -> Vec3 {
        let soften = self.settings.softening.abs().max(f64::EPSILON);
        self.sources.iter().fold(Vec3([0.0; 3]), |total, source| {
            let displacement = source.position.subtract(position);
            let distance_squared = displacement.squared_length() + soften * soften;
            let scale =
                self.settings.gravitational_constant * source.mass / distance_squared.powf(1.5);
            total.add(displacement.scale(scale))
        })
    }
}

pub fn initial_masses() -> [PointMass; 2] {
    [
        PointMass {
            phenomenon: PhenomenonId::MASS_A,
            mass: 1.0,
            position: Vec3([-1.0, 0.0, 0.0]),
            velocity: Vec3([0.0; 3]),
        },
        PointMass {
            phenomenon: PhenomenonId::MASS_B,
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
    let settings = GravitySettings {
        dt,
        gravitational_constant,
        softening,
    };
    let initial_field = GravitationalField::new(masses, settings);
    let initial_acceleration: [Vec3; 2] =
        std::array::from_fn(|index| initial_field.sample(masses[index].position));
    let half_dt_squared = 0.5 * dt * dt;
    let moved = std::array::from_fn(|index| {
        let body = masses[index];
        PointMass {
            phenomenon: body.phenomenon,
            mass: body.mass,
            position: body
                .position
                .add(body.velocity.scale(dt))
                .add(initial_acceleration[index].scale(half_dt_squared)),
            velocity: body.velocity,
        }
    });
    let next_field = GravitationalField::new(&moved, settings);
    let next_acceleration: [Vec3; 2] =
        std::array::from_fn(|index| next_field.sample(moved[index].position));

    std::array::from_fn(|index| PointMass {
        velocity: moved[index].velocity.add(
            initial_acceleration[index]
                .add(next_acceleration[index])
                .scale(0.5 * dt),
        ),
        ..moved[index]
    })
}

#[cfg(test)]
mod tests {
    use super::{GravitationalField, GravitySettings, Vec3, initial_masses};

    #[test]
    fn sampled_acceleration_points_toward_masses_and_is_symmetric() {
        let masses = initial_masses();
        let settings = GravitySettings::default();
        let field = GravitationalField::new(&masses, settings);
        let left = field.sample(Vec3([-2.0, 0.0, 0.0]));
        let right = field.sample(Vec3([2.0, 0.0, 0.0]));

        assert!(left.0[0] > 0.0);
        assert!(right.0[0] < 0.0);
        assert!((left.0[0] + right.0[0]).abs() < 1e-12);
        assert_eq!(left.0[1..], [0.0, 0.0]);
        assert_eq!(left.0[2], 0.0);
    }

    #[test]
    fn sampled_acceleration_is_zero_when_gravity_is_disabled_and_finite_at_sources() {
        let masses = initial_masses();
        let zero_gravity = GravitySettings {
            gravitational_constant: 0.0,
            ..GravitySettings::default()
        };
        assert_eq!(
            GravitationalField::new(&masses, zero_gravity).sample(Vec3([0.0; 3])),
            Vec3([0.0; 3])
        );

        let at_source =
            GravitationalField::new(&masses, GravitySettings::default()).sample(masses[0].position);
        assert!(at_source.0.iter().all(|component| component.is_finite()));
    }
}
