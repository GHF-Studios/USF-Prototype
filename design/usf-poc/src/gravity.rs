use crate::{
    phenomena::{MASS_A_ID, MASS_B_ID, UNIVERSE_ID, PhenomenonId},
    runtime::SpatialScale,
};
use std::collections::BTreeSet;
use usf::field::FieldKey;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vec3(pub [f64; 3]);

impl Vec3 {
    pub(crate) fn add(self, other: Self) -> Self {
        Self(std::array::from_fn(|axis| self.0[axis] + other.0[axis]))
    }

    pub(crate) fn subtract(self, other: Self) -> Self {
        Self(std::array::from_fn(|axis| self.0[axis] - other.0[axis]))
    }

    pub(crate) fn scale(self, factor: f64) -> Self {
        Self(self.0.map(|axis| axis * factor))
    }

    pub(crate) fn squared_length(self) -> f64 {
        self.0.iter().map(|axis| axis * axis).sum()
    }

    pub(crate) fn is_finite(self) -> bool {
        self.0.iter().all(|axis| axis.is_finite())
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
    type Value = Vec<PointMass>;
    type Address = SpatialScale;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GravityError {
    InvalidSettings,
    InvalidBody(PhenomenonId),
    DuplicatePhenomenonId(PhenomenonId),
    InvalidSamplePosition,
    InvalidGravitationalConstant,
    SingularUnsoftenedSample,
    NumericalOverflow,
    IdSpaceExhausted,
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
        let softening_squared = self.softening * self.softening;
        let minimum_denominator = softening_squared.powf(1.5);
        self.dt.is_finite()
            && self.dt > 0.0
            && self.gravitational_constant.is_finite()
            && self.gravitational_constant >= 0.0
            && self.softening.is_finite()
            && self.softening > 0.0
            && softening_squared.is_finite()
            && softening_squared > 0.0
            && minimum_denominator.is_finite()
            && minimum_denominator > 0.0
    }
}

/// A continuous gravitational-acceleration field computed from the current masses.
/// Samples are evaluated at a requested 3D position; the field is not a stored grid.
pub struct GravitationalField<'a> {
    sources: &'a [PointMass],
    settings: GravitySettings,
}

impl<'a> GravitationalField<'a> {
    pub fn new(sources: &'a [PointMass], settings: GravitySettings) -> Result<Self, GravityError> {
        validate_settings(settings)?;
        validate_bodies(sources)?;
        Ok(Self { sources, settings })
    }

    pub fn sample(&self, position: Vec3) -> Result<Vec3, GravityError> {
        if !position.is_finite() {
            return Err(GravityError::InvalidSamplePosition);
        }
        let soften = self.settings.softening;
        let sampled = self
            .sources
            .iter()
            .try_fold(Vec3([0.0; 3]), |total, source| {
                let displacement = source.position.subtract(position);
                let distance_squared = displacement.squared_length() + soften * soften;
                let scale =
                    self.settings.gravitational_constant * source.mass / distance_squared.powf(1.5);
                let next = total.add(displacement.scale(scale));
                if distance_squared.is_finite() && next.is_finite() {
                    Ok(next)
                } else {
                    Err(GravityError::NumericalOverflow)
                }
            })?;
        sampled
            .is_finite()
            .then_some(sampled)
            .ok_or(GravityError::NumericalOverflow)
    }
}

/// Sample the unsoftened inverse-square field used by the exact pair model.
/// A point-source singularity is an explicit sample error.
pub fn sample_unsoftened_field(sources: &[PointMass], gravitational_constant: f64, position: Vec3) -> Result<Vec3, GravityError> {
    if !gravitational_constant.is_finite() || gravitational_constant < 0.0 { return Err(GravityError::InvalidGravitationalConstant); }
    if !position.is_finite() { return Err(GravityError::InvalidSamplePosition); }
    validate_bodies(sources)?;
    sources.iter().try_fold(Vec3([0.0; 3]), |total, source| {
        let displacement = source.position.subtract(position);
        let distance_squared = displacement.squared_length();
        if !distance_squared.is_finite() { return Err(GravityError::NumericalOverflow); }
        if distance_squared <= 1.0e-24 { return Err(GravityError::SingularUnsoftenedSample); }
        let scale = gravitational_constant * source.mass / distance_squared.powf(1.5);
        let sampled = total.add(displacement.scale(scale));
        sampled.is_finite().then_some(sampled).ok_or(GravityError::NumericalOverflow)
    })
}

pub fn initial_masses() -> Vec<PointMass> {
    vec![
        PointMass {
            phenomenon: MASS_A_ID,
            mass: 1.0,
            position: Vec3([-1.0, 0.0, 0.0]),
            velocity: Vec3([0.0, -0.5, 0.0]),
        },
        PointMass {
            phenomenon: MASS_B_ID,
            mass: 1.0,
            position: Vec3([1.0, 0.0, 0.0]),
            velocity: Vec3([0.0, 0.5, 0.0]),
        },
    ]
}

/// Former radial-fall start retained for classification and fallback tests.
pub fn radial_fall_masses() -> Vec<PointMass> {
    let mut masses = initial_masses();
    for mass in &mut masses { mass.velocity = Vec3([0.0; 3]); }
    masses
}

pub fn step_masses(
    masses: &[PointMass],
    settings: GravitySettings,
) -> Result<Vec<PointMass>, GravityError> {
    validate_settings(settings)?;
    validate_bodies(masses)?;
    let initial_field = GravitationalField::new(masses, settings)?;
    let initial_acceleration = masses
        .iter()
        .map(|body| initial_field.sample(body.position))
        .collect::<Result<Vec<_>, _>>()?;
    let half_dt_squared = 0.5 * settings.dt * settings.dt;
    let moved: Vec<_> = masses
        .iter()
        .zip(&initial_acceleration)
        .map(|(body, acceleration)| PointMass {
            phenomenon: body.phenomenon,
            mass: body.mass,
            position: body
                .position
                .add(body.velocity.scale(settings.dt))
                .add(acceleration.scale(half_dt_squared)),
            velocity: body.velocity,
        })
        .collect();
    if moved.iter().any(|body| !body.position.is_finite()) {
        return Err(GravityError::NumericalOverflow);
    }
    let next_field = GravitationalField::new(&moved, settings)?;
    let next_acceleration = moved
        .iter()
        .map(|body| next_field.sample(body.position))
        .collect::<Result<Vec<_>, _>>()?;

    moved
        .into_iter()
        .zip(initial_acceleration.into_iter().zip(next_acceleration))
        .map(|(body, (before, after))| {
            let updated = PointMass {
                velocity: body
                    .velocity
                    .add(before.add(after).scale(0.5 * settings.dt)),
                ..body
            };
            updated
                .velocity
                .is_finite()
                .then_some(updated)
                .ok_or(GravityError::NumericalOverflow)
        })
        .collect()
}

fn validate_settings(settings: GravitySettings) -> Result<(), GravityError> {
    settings
        .is_valid()
        .then_some(())
        .ok_or(GravityError::InvalidSettings)
}

fn validate_bodies(bodies: &[PointMass]) -> Result<(), GravityError> {
    let mut ids = BTreeSet::new();
    for body in bodies {
        if body.phenomenon == UNIVERSE_ID
            || !body.mass.is_finite()
            || body.mass <= 0.0
            || !body.position.is_finite()
            || !body.velocity.is_finite()
        {
            return Err(GravityError::InvalidBody(body.phenomenon));
        }
        if !ids.insert(body.phenomenon) {
            return Err(GravityError::DuplicatePhenomenonId(body.phenomenon));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{
        GravitationalField, GravityError, GravitySettings, PointMass, Vec3, initial_masses,
        step_masses,
    };
    use crate::phenomena::PhenomenonId;

    fn body(id: u64, mass: f64, position: [f64; 3], velocity: [f64; 3]) -> PointMass {
        PointMass {
            phenomenon: PhenomenonId::new(id),
            mass,
            position: Vec3(position),
            velocity: Vec3(velocity),
        }
    }

    #[test]
    fn sampled_acceleration_points_toward_masses_and_is_symmetric() {
        let masses = initial_masses();
        let settings = GravitySettings::default();
        let field = GravitationalField::new(&masses, settings).unwrap();
        let left = field.sample(Vec3([-2.0, 0.0, 0.0])).unwrap();
        let right = field.sample(Vec3([2.0, 0.0, 0.0])).unwrap();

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
            GravitationalField::new(&masses, zero_gravity)
                .unwrap()
                .sample(Vec3([0.0; 3]))
                .unwrap(),
            Vec3([0.0; 3])
        );

        let at_source = GravitationalField::new(&masses, GravitySettings::default())
            .unwrap()
            .sample(masses[0].position)
            .unwrap();
        assert!(at_source.0.iter().all(|component| component.is_finite()));
    }

    #[test]
    fn field_superposes_three_non_collinear_sources_in_all_dimensions() {
        let sources = [
            body(1, 2.0, [-1.0, 0.0, 0.5], [0.0; 3]),
            body(2, 3.0, [0.0, 2.0, -0.5], [0.0; 3]),
            body(3, 5.0, [1.5, -1.0, 2.0], [0.0; 3]),
        ];
        let query = Vec3([0.25, -0.5, 0.75]);
        let settings = GravitySettings::default();
        let sample = GravitationalField::new(&sources, settings)
            .unwrap()
            .sample(query)
            .unwrap();
        let expected = [0.0; 3];
        let expected = sources.iter().fold(expected, |mut total, source| {
            let displacement: [f64; 3] =
                std::array::from_fn(|axis| source.position.0[axis] - query.0[axis]);
            let distance_squared = displacement.iter().map(|axis| axis * axis).sum::<f64>()
                + settings.softening * settings.softening;
            for axis in 0..3 {
                total[axis] += settings.gravitational_constant * source.mass * displacement[axis]
                    / distance_squared.powf(1.5);
            }
            total
        });

        for axis in 0..3 {
            assert!((sample.0[axis] - expected[axis]).abs() < 1e-12);
            assert_ne!(sample.0[axis], 0.0);
        }
    }

    #[test]
    fn empty_and_single_body_collections_have_defined_behavior() {
        let settings = GravitySettings::default();
        let empty = GravitationalField::new(&[], settings)
            .unwrap()
            .sample(Vec3([2.0, -3.0, 4.0]))
            .unwrap();
        assert_eq!(empty, Vec3([0.0; 3]));

        let single = [body(7, 2.0, [0.0; 3], [1.0, -2.0, 0.5])];
        let stepped = step_masses(&single, settings).unwrap();
        assert_eq!(stepped[0].phenomenon, single[0].phenomenon);
        assert_eq!(stepped[0].mass, single[0].mass);
        assert_eq!(stepped[0].position, Vec3([0.01, -0.02, 0.005]));
        assert_eq!(stepped[0].velocity, single[0].velocity);
    }

    #[test]
    fn non_collinear_three_body_step_preserves_identity_and_mass() {
        let sources = [
            body(11, 1.0, [-1.0, 0.0, 0.0], [0.0; 3]),
            body(12, 2.0, [0.0, 1.0, 0.5], [0.0; 3]),
            body(13, 3.0, [1.0, 0.0, -0.5], [0.0; 3]),
        ];
        let stepped = step_masses(&sources, GravitySettings::default()).unwrap();

        assert_eq!(
            stepped
                .iter()
                .map(|body| body.phenomenon)
                .collect::<Vec<_>>(),
            [PhenomenonId::new(11), PhenomenonId::new(12), PhenomenonId::new(13)]
        );
        for (before, after) in sources.iter().zip(&stepped) {
            assert_eq!(after.mass, before.mass);
            assert_ne!(after.position, before.position);
            assert!(after.position.0.iter().all(|axis| axis.is_finite()));
            assert!(after.velocity.0.iter().all(|axis| axis.is_finite()));
        }
    }

    #[test]
    fn update_order_does_not_assign_identity_or_change_the_pairwise_solution() {
        let sources = [
            body(21, 1.0, [-1.0, 0.0, 0.5], [0.0, 0.1, 0.0]),
            body(22, 2.0, [0.0, 1.5, -0.5], [0.0; 3]),
            body(23, 3.0, [1.0, -0.5, 1.0], [0.0, -0.1, 0.0]),
        ];
        let forward = step_masses(&sources, GravitySettings::default()).unwrap();
        let reversed_sources = [sources[2], sources[1], sources[0]];
        let reversed = step_masses(&reversed_sources, GravitySettings::default()).unwrap();

        for expected in &forward {
            let actual = reversed
                .iter()
                .find(|body| body.phenomenon == expected.phenomenon)
                .unwrap();
            for axis in 0..3 {
                assert!((actual.position.0[axis] - expected.position.0[axis]).abs() < 1e-12);
                assert!((actual.velocity.0[axis] - expected.velocity.0[axis]).abs() < 1e-12);
            }
        }
    }

    #[test]
    fn zero_gravity_is_ballistic_and_pairwise_forces_preserve_momentum() {
        let ballistic = [body(31, 2.0, [1.0, 2.0, 3.0], [0.5, -1.0, 2.0])];
        let coast = step_masses(
            &ballistic,
            GravitySettings {
                gravitational_constant: 0.0,
                ..GravitySettings::default()
            },
        )
        .unwrap();
        assert_eq!(coast[0].velocity, ballistic[0].velocity);
        assert_eq!(coast[0].position, Vec3([1.005, 1.99, 3.02]));

        let unequal = [
            body(32, 2.0, [-1.0, 0.0, 0.0], [0.0, 0.3, 0.0]),
            body(33, 5.0, [1.0, 0.0, 0.0], [0.0, -0.12, 0.0]),
        ];
        let before: [f64; 3] = std::array::from_fn(|axis| {
            unequal
                .iter()
                .map(|body| body.mass * body.velocity.0[axis])
                .sum()
        });
        let after = step_masses(&unequal, GravitySettings::default()).unwrap();
        let after_momentum: [f64; 3] = std::array::from_fn(|axis| {
            after
                .iter()
                .map(|body| body.mass * body.velocity.0[axis])
                .sum()
        });
        for axis in 0..3 {
            assert!((after_momentum[axis] - before[axis]).abs() < 1e-12);
        }
    }

    #[test]
    fn invalid_settings_bodies_and_duplicate_ids_are_rejected() {
        let settings = GravitySettings::default();
        assert_eq!(
            step_masses(
                &initial_masses(),
                GravitySettings {
                    dt: 0.0,
                    ..settings
                }
            ),
            Err(GravityError::InvalidSettings)
        );
        let invalid = [body(9, 0.0, [0.0; 3], [0.0; 3])];
        assert_eq!(
            step_masses(&invalid, settings),
            Err(GravityError::InvalidBody(PhenomenonId::new(9)))
        );
        let duplicate = [
            body(9, 1.0, [0.0; 3], [0.0; 3]),
            body(9, 1.0, [1.0, 0.0, 0.0], [0.0; 3]),
        ];
        assert_eq!(
            step_masses(&duplicate, settings),
            Err(GravityError::DuplicatePhenomenonId(PhenomenonId::new(9)))
        );
        assert_eq!(
            GravitationalField::new(
                &[],
                GravitySettings {
                    softening: 0.0,
                    ..settings
                }
            )
            .err(),
            Some(GravityError::InvalidSettings)
        );
        assert_eq!(
            GravitationalField::new(&[], settings)
                .unwrap()
                .sample(Vec3([f64::NAN, 0.0, 0.0])),
            Err(GravityError::InvalidSamplePosition)
        );
        let underflowing_softening = GravitySettings {
            softening: 1.0e-200,
            ..settings
        };
        assert_eq!(
            GravitationalField::new(&initial_masses(), underflowing_softening).err(),
            Some(GravityError::InvalidSettings)
        );
        assert_eq!(
            step_masses(&initial_masses(), underflowing_softening),
            Err(GravityError::InvalidSettings)
        );
        let denominator_underflowing_softening = GravitySettings {
            softening: 1.0e-110,
            ..settings
        };
        assert_eq!(
            GravitationalField::new(&initial_masses(), denominator_underflowing_softening).err(),
            Some(GravityError::InvalidSettings)
        );
        assert_eq!(
            step_masses(&initial_masses(), denominator_underflowing_softening),
            Err(GravityError::InvalidSettings)
        );
    }

    #[test]
    fn overflow_is_reported_instead_of_returning_non_finite_physics() {
        let sources = [body(9, f64::MAX, [f64::MAX, 0.0, 0.0], [0.0; 3])];
        let error = GravitationalField::new(&sources, GravitySettings::default())
            .unwrap()
            .sample(Vec3([-f64::MAX, 0.0, 0.0]))
            .unwrap_err();

        assert_eq!(error, GravityError::NumericalOverflow);
    }
}
