use crate::gravity_field_integration::point_mass_gravity_field;
use crate::phenomena::{MASS_A_ID, MASS_B_ID, PhenomenonId, UNIVERSE_ID};
use std::collections::BTreeSet;
use usf::field::FieldRead;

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

pub use crate::fields::gravity::GravitationalField;

/// Solver snapshot joining a Phenomenon identity to the physical values needed
/// by the gravity and orbit algorithms.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PointMass {
    pub phenomenon: PhenomenonId,
    pub mass: f64,
    pub position: Vec3,
    pub velocity: Vec3,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GravityError {
    InvalidSettings,
    InvalidBody(PhenomenonId),
    DuplicatePhenomenonId(PhenomenonId),
    InvalidMassSource,
    InvalidMassSample,
    UnexpectedMassFieldId,
    InvalidSamplePosition,
    InvalidGravitationalConstant,
    SingularUnsoftenedSample,
    NumericalOverflow,
    IdSpaceExhausted,
    MissingMassSample,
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
    for mass in &mut masses {
        mass.velocity = Vec3([0.0; 3]);
    }
    masses
}

pub fn step_masses(
    masses: &[PointMass],
    settings: GravitySettings,
) -> Result<Vec<PointMass>, GravityError> {
    step_masses_from_sources(masses, masses, settings)
}

/// Advance every target Phenomenon under the mass Field assembled from the
/// selected source Phenomena. A body can be evolved without contributing to
/// this Field, and source membership is independent of target ownership.
pub fn step_masses_from_sources(
    masses: &[PointMass],
    sources: &[PointMass],
    settings: GravitySettings,
) -> Result<Vec<PointMass>, GravityError> {
    validate_settings(settings)?;
    validate_bodies(masses)?;
    validate_bodies(sources)?;
    let initial_field = point_mass_gravity_field(sources, settings)?;
    let (moved, initial_acceleration) = drift_targets(masses, &initial_field, settings.dt)?;
    let moved_by_id = moved
        .iter()
        .map(|body| (body.phenomenon, body))
        .collect::<std::collections::BTreeMap<_, _>>();
    let moved_sources = sources
        .iter()
        .map(|source| {
            moved_by_id
                .get(&source.phenomenon)
                .copied()
                .ok_or(GravityError::InvalidBody(source.phenomenon))
        })
        .map(|source| source.copied())
        .collect::<Result<Vec<_>, _>>()?;
    let next_field = point_mass_gravity_field(&moved_sources, settings)?;
    kick_targets(moved, initial_acceleration, &next_field, settings.dt)
}

/// Apply the position half of velocity-Verlet using one computed gravity Field.
pub(crate) fn drift_targets<F>(
    targets: &[PointMass],
    field: &F,
    dt: f64,
) -> Result<(Vec<PointMass>, Vec<Vec3>), GravityError>
where
    F: FieldRead<Address = Vec3, Value = Vec3, Error = GravityError>,
{
    if !dt.is_finite() || dt <= 0.0 {
        return Err(GravityError::InvalidSettings);
    }
    validate_bodies(targets)?;
    let acceleration = targets
        .iter()
        .map(|body| {
            field
                .sample(&body.position)?
                .ok_or(GravityError::MissingMassSample)
        })
        .collect::<Result<Vec<_>, _>>()?;
    let half_dt_squared = 0.5 * dt * dt;
    let moved = targets
        .iter()
        .zip(&acceleration)
        .map(|(body, acceleration)| PointMass {
            position: body
                .position
                .add(body.velocity.scale(dt))
                .add(acceleration.scale(half_dt_squared)),
            ..*body
        })
        .collect::<Vec<_>>();
    if moved.iter().any(|body| !body.position.is_finite()) {
        return Err(GravityError::NumericalOverflow);
    }
    Ok((moved, acceleration))
}

/// Apply the velocity half of velocity-Verlet using the final gravity Field.
pub(crate) fn kick_targets<F>(
    moved: Vec<PointMass>,
    initial_acceleration: Vec<Vec3>,
    field: &F,
    dt: f64,
) -> Result<Vec<PointMass>, GravityError>
where
    F: FieldRead<Address = Vec3, Value = Vec3, Error = GravityError>,
{
    if moved.len() != initial_acceleration.len() || !dt.is_finite() || dt <= 0.0 {
        return Err(GravityError::InvalidSettings);
    }
    let next_acceleration = moved
        .iter()
        .map(|body| {
            field
                .sample(&body.position)?
                .ok_or(GravityError::MissingMassSample)
        })
        .collect::<Result<Vec<_>, _>>()?;
    moved
        .into_iter()
        .zip(initial_acceleration.into_iter().zip(next_acceleration))
        .map(|(body, (before, after))| {
            let updated = PointMass {
                velocity: body.velocity.add(before.add(after).scale(0.5 * dt)),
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

pub(crate) fn validate_settings(settings: GravitySettings) -> Result<(), GravityError> {
    settings
        .is_valid()
        .then_some(())
        .ok_or(GravityError::InvalidSettings)
}

pub(crate) fn validate_bodies(bodies: &[PointMass]) -> Result<(), GravityError> {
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
