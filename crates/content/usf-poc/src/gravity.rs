use crate::gravity_field_integration::point_mass_gravity_field;
use crate::phenomena::{MASS_A_ID, MASS_B_ID, PointMassState, UNIVERSE_ID};
use std::collections::BTreeSet;
use usf_core::field::FieldRead;

pub use crate::phenomena::{
    AnchoredMassPhenomenon as AnchoredMass, PhenomenonId, PointMassPhenomenon as PointMass,
};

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

pub(crate) struct DriftedTarget {
    body: PointMass,
    initial_acceleration: Vec3,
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
        PointMass::new(
            MASS_A_ID,
            PointMassState {
                mass: 1.0,
                position: Vec3([-1.0, 0.0, 0.0]),
                velocity: Vec3([0.0, -0.5, 0.0]),
            },
        ),
        PointMass::new(
            MASS_B_ID,
            PointMassState {
                mass: 1.0,
                position: Vec3([1.0, 0.0, 0.0]),
                velocity: Vec3([0.0, 0.5, 0.0]),
            },
        ),
    ]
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
    validate_point_masses(masses)?;
    validate_point_masses(sources)?;
    let initial_field = point_mass_gravity_field(sources, settings)?;
    let drifted = drift_targets(masses, &initial_field, settings.dt)?;
    let moved_by_id = drifted
        .iter()
        .map(|target| (target.body.id(), &target.body))
        .collect::<std::collections::BTreeMap<_, _>>();
    let moved_sources = sources
        .iter()
        .map(|source| {
            moved_by_id
                .get(&source.id())
                .map_or_else(|| source.clone(), |moved| (*moved).clone())
        })
        .collect::<Vec<_>>();
    let next_field = point_mass_gravity_field(&moved_sources, settings)?;
    kick_targets(drifted, &next_field, settings.dt)
}

/// Advance target Phenomena through one fixed, already-computed vector Field.
/// This is useful when the Field's sources are persistent or externally
/// controlled and are not themselves part of the target collection.
pub fn step_targets_from_field<F>(
    targets: &[PointMass],
    field: &F,
    dt: f64,
) -> Result<Vec<PointMass>, GravityError>
where
    F: FieldRead<Address = Vec3, Value = Vec3, Error = GravityError>,
{
    let drifted = drift_targets(targets, field, dt)?;
    kick_targets(drifted, field, dt)
}

/// Apply the position half of velocity-Verlet using one computed gravity Field.
pub(crate) fn drift_targets<F>(
    targets: &[PointMass],
    field: &F,
    dt: f64,
) -> Result<Vec<DriftedTarget>, GravityError>
where
    F: FieldRead<Address = Vec3, Value = Vec3, Error = GravityError>,
{
    if !dt.is_finite() || dt <= 0.0 {
        return Err(GravityError::InvalidSettings);
    }
    validate_point_masses(targets)?;
    let acceleration = targets
        .iter()
        .map(|body| {
            field
                .sample(&body.state().position)?
                .ok_or(GravityError::MissingMassSample)
        })
        .collect::<Result<Vec<_>, _>>()?;
    let half_dt_squared = 0.5 * dt * dt;
    let drifted = targets
        .iter()
        .zip(&acceleration)
        .map(|(body, initial_acceleration)| {
            let mut body = body.clone();
            body.state_mut().position = body
                .state()
                .position
                .add(body.state().velocity.scale(dt))
                .add(initial_acceleration.scale(half_dt_squared));
            DriftedTarget {
                body,
                initial_acceleration: *initial_acceleration,
            }
        })
        .collect::<Vec<_>>();
    if drifted
        .iter()
        .any(|target| !target.body.state().position.is_finite())
    {
        return Err(GravityError::NumericalOverflow);
    }
    Ok(drifted)
}

/// Apply the velocity half of velocity-Verlet using the final gravity Field.
pub(crate) fn kick_targets<F>(
    drifted: Vec<DriftedTarget>,
    field: &F,
    dt: f64,
) -> Result<Vec<PointMass>, GravityError>
where
    F: FieldRead<Address = Vec3, Value = Vec3, Error = GravityError>,
{
    if !dt.is_finite() || dt <= 0.0 {
        return Err(GravityError::InvalidSettings);
    }
    let next_acceleration = drifted
        .iter()
        .map(|target| {
            field
                .sample(&target.body.state().position)?
                .ok_or(GravityError::MissingMassSample)
        })
        .collect::<Result<Vec<_>, _>>()?;
    drifted
        .into_iter()
        .zip(next_acceleration)
        .map(|(target, after)| {
            let mut updated = target.body;
            updated.state_mut().velocity = updated
                .state()
                .velocity
                .add(target.initial_acceleration.add(after).scale(0.5 * dt));
            updated
                .state()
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

/// Validate identity and finite physical state without advancing the Phenomena.
pub fn validate_point_masses(bodies: &[PointMass]) -> Result<(), GravityError> {
    let mut ids = BTreeSet::new();
    for body in bodies {
        if body.id() == UNIVERSE_ID
            || !body.state().mass.is_finite()
            || body.state().mass < 0.0
            || !body.state().position.is_finite()
            || !body.state().velocity.is_finite()
        {
            return Err(GravityError::InvalidBody(body.id()));
        }
        if !ids.insert(body.id()) {
            return Err(GravityError::DuplicatePhenomenonId(body.id()));
        }
    }
    Ok(())
}

/// Validate fixed mass Phenomena independently from moving evolution targets.
pub fn validate_anchored_masses(masses: &[AnchoredMass]) -> Result<(), GravityError> {
    let mut ids = BTreeSet::new();
    for mass in masses {
        if mass.id() == UNIVERSE_ID
            || !mass.state().mass.is_finite()
            || mass.state().mass < 0.0
            || !mass.state().position.is_finite()
        {
            return Err(GravityError::InvalidBody(mass.id()));
        }
        if !ids.insert(mass.id()) {
            return Err(GravityError::DuplicatePhenomenonId(mass.id()));
        }
    }
    Ok(())
}
