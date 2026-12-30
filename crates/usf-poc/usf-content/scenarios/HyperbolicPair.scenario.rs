//! A standalone typed H³ pair experiment. It is not yet a `PocScenario` in
//! the Euclidean ECS runtime: doing that honestly needs an H³-aware Field,
//! accepted state, observation, and integrator path instead of projecting the
//! manifold into the existing `Vec3` model.

use crate::{
    math::geometry::hyperbolic3::{H3Error, Hyperbolic3},
    usf_content::{
        fields::hyperbolic_gravity::{
            HyperbolicGravityError, HyperbolicGravityField, HyperbolicMassProcedure,
        },
        kernels::hyperbolic_gravity::{HyperbolicGravityInputs, HyperbolicGravityKernel},
        phenomena::hyperbolic_point_mass::HyperbolicPointMass,
    },
};
use usf_core::{kernel::Kernel, phenomenon::PhenomenonId};

/// Equal point masses initialized on a symmetric hyperbolic circular solution.
///
/// This demonstrates a complete static-H³ metric, gravity law, and trajectory
/// step. It carries an authored semantic-time rate separately from canonical
/// and local clock units. It does not claim an H³ orbital classification.
/// Circular solutions are linearly stable only when `orbit_radius /
/// curvature_radius < atanh(1 / sqrt(3))` for this equal-mass force law. A
/// circular initializer outside that range is still an exact solution in
/// continuous time, but finite-step perturbations grow instead of remaining
/// near the circle.
#[derive(Clone, Debug, PartialEq)]
pub struct HyperbolicPairExperiment {
    geometry: Hyperbolic3,
    first: HyperbolicPointMass,
    second: HyperbolicPointMass,
    identities: [PhenomenonId; 2],
    gravity_field: HyperbolicGravityField,
    gravitational_constant: f64,
    local_step: f64,
    canonical_time: f64,
    local_time: f64,
    clock_unit_scale: f64,
    semantic_time_rate: f64,
}

impl HyperbolicPairExperiment {
    /// Builds a symmetric equal-mass pair at geodesic distance `orbit_radius`
    /// from the symmetry center, with tangent velocities for a circular
    /// solution. This does not imply the solution is dynamically stable; see
    /// the documented curvature-radius bound.
    /// `clock_unit_scale` is local clock units per canonical unit; semantic
    /// progression is an independent dimensionless multiplier.
    #[allow(clippy::too_many_arguments)]
    pub fn circular_pair(
        curvature_radius: f64,
        orbit_radius: f64,
        mass: f64,
        gravitational_constant: f64,
        samples_per_orbit: u32,
        clock_unit_scale: f64,
        semantic_time_rate: f64,
    ) -> Result<Self, HyperbolicGravityError> {
        if !orbit_radius.is_finite() || orbit_radius <= 0.0 {
            return Err(HyperbolicGravityError::Geometry(H3Error::InvalidPoint));
        }
        if !clock_unit_scale.is_finite()
            || clock_unit_scale <= 0.0
            || !semantic_time_rate.is_finite()
            || semantic_time_rate <= 0.0
            || !(clock_unit_scale * semantic_time_rate).is_finite()
        {
            return Err(HyperbolicGravityError::InvalidTimeStep);
        }
        if samples_per_orbit < 8 {
            return Err(HyperbolicGravityError::InvalidTimeStep);
        }

        let geometry = Hyperbolic3::new(curvature_radius)?;
        let embedding_radius = curvature_radius * (orbit_radius / curvature_radius).sinh();
        if !embedding_radius.is_finite() {
            return Err(HyperbolicGravityError::Geometry(H3Error::NumericalOverflow));
        }
        let first_position = geometry.point_from_embedding_xyz([embedding_radius, 0.0, 0.0])?;
        let second_position = geometry.point_from_embedding_xyz([-embedding_radius, 0.0, 0.0])?;
        let identities = [PhenomenonId::new(1), PhenomenonId::new(2)];
        let initial_field = HyperbolicGravityField::new(
            geometry,
            gravitational_constant,
            [
                HyperbolicMassProcedure {
                    identity: identities[0],
                    center: first_position,
                    mass,
                },
                HyperbolicMassProcedure {
                    identity: identities[1],
                    center: second_position,
                    mass,
                },
            ],
        )?;
        let attraction = initial_field.sample_at(identities[0], first_position)?;
        let speed_squared =
            attraction.magnitude()? * curvature_radius * (orbit_radius / curvature_radius).tanh();
        if !speed_squared.is_finite() || speed_squared <= 0.0 {
            return Err(HyperbolicGravityError::InvalidTimeStep);
        }
        let speed = speed_squared.sqrt();
        let first_velocity =
            geometry.tangent_from_embedding_xyz(first_position, [0.0, speed, 0.0])?;
        let second_velocity =
            geometry.tangent_from_embedding_xyz(second_position, [0.0, -speed, 0.0])?;
        let first = HyperbolicPointMass::new(geometry, mass, first_position, first_velocity)?;
        let second = HyperbolicPointMass::new(geometry, mass, second_position, second_velocity)?;
        let gravity_field = HyperbolicGravityField::new(
            geometry,
            gravitational_constant,
            [
                (identities[0], first).into(),
                (identities[1], second).into(),
            ],
        )?;
        let circumference = std::f64::consts::TAU * embedding_radius;
        let local_step = circumference / speed / f64::from(samples_per_orbit);
        if !local_step.is_finite() || local_step <= 0.0 {
            return Err(HyperbolicGravityError::InvalidTimeStep);
        }

        Ok(Self {
            geometry,
            first,
            second,
            identities,
            gravity_field,
            gravitational_constant,
            local_step,
            canonical_time: 0.0,
            local_time: 0.0,
            clock_unit_scale,
            semantic_time_rate,
        })
    }

    /// Advances one equal local-time step and its corresponding canonical time.
    pub fn step(&mut self) -> Result<(), HyperbolicGravityError> {
        let mut kernel = HyperbolicGravityKernel;
        let candidate = kernel.evaluate(&HyperbolicGravityInputs {
            geometry: self.geometry,
            bodies: &[
                (self.identities[0], self.first),
                (self.identities[1], self.second),
            ],
            gravitational_constant: self.gravitational_constant,
            dt: self.local_step,
        })?;
        let first = candidate.bodies[0].1;
        let second = candidate.bodies[1].1;
        let next_local_time = self.local_time + self.local_step;
        let next_canonical_time =
            next_local_time / (self.clock_unit_scale * self.semantic_time_rate);
        if !next_local_time.is_finite() || !next_canonical_time.is_finite() {
            return Err(HyperbolicGravityError::Geometry(H3Error::NumericalOverflow));
        }
        self.first = first;
        self.second = second;
        self.gravity_field = candidate.gravity_field;
        self.local_time = next_local_time;
        self.canonical_time = next_canonical_time;
        Ok(())
    }

    pub const fn bodies(&self) -> [HyperbolicPointMass; 2] {
        [self.first, self.second]
    }

    pub const fn canonical_time(&self) -> f64 {
        self.canonical_time
    }

    pub const fn local_time(&self) -> f64 {
        self.local_time
    }

    pub const fn semantic_time_rate(&self) -> f64 {
        self.semantic_time_rate
    }

    pub const fn local_step(&self) -> f64 {
        self.local_step
    }

    pub fn gravity_field(&self) -> &HyperbolicGravityField {
        &self.gravity_field
    }
}
