//! Candidate evolution for an accepted isolated elliptic pair.

use crate::{
    Vec3,
    usf_content::fields::mass::MassContribution,
    usf_content::kernels::gravity::GravityKernel,
    usf_content::semantic_states::orbit::{OrbitError, OrbitPair, OrbitalElements},
    usf_content::{gravity_model::GravityError, phenomena::point_mass::PointMassBody},
};
use usf_core::{definition::KernelDefinition, kernel::Kernel};

pub const DEFINITION_ID: &str = "kepler-pair-evolution";

/// Persistent orbital parameters consumed and advanced by this Kernel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KeplerPairState {
    pub pair: OrbitPair,
    pub elements: OrbitalElements,
    pub barycenter: Vec3,
    pub barycenter_velocity: Vec3,
}

pub struct KeplerPairEvolutionInput<'a> {
    pub state: KeplerPairState,
    pub masses: &'a [PointMassBody],
    pub source_procedures: &'a [MassContribution],
    pub settings: KeplerPairEvolutionSettings,
    pub baseline_acceleration: Vec3,
    /// Composed Field law used to advance non-pair target spectators.
    pub gravity_field_kernel: GravityKernel,
}

/// Numerical controls this exact-pair regime actually consumes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KeplerPairEvolutionSettings {
    pub dt: f64,
    pub gravitational_constant: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct KeplerPairEvolutionOutput {
    pub masses: Vec<PointMassBody>,
    pub state: KeplerPairState,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeplerPairEvolutionError {
    InvalidSettings,
    InvalidBaselineAcceleration,
    Orbit(OrbitError),
    Gravity(GravityError),
}

impl From<OrbitError> for KeplerPairEvolutionError {
    fn from(error: OrbitError) -> Self {
        Self::Orbit(error)
    }
}

impl From<GravityError> for KeplerPairEvolutionError {
    fn from(error: GravityError) -> Self {
        Self::Gravity(error)
    }
}

/// Propagates an isolated elliptic pair analytically, with any target
/// spectators advanced under the pair's endpoint gravity Field.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct KeplerPairEvolutionKernel;

pub fn definition() -> KernelDefinition {
    KernelDefinition {
        id: DEFINITION_ID.into(),
        name: "Kepler pair evolution".into(),
        rust_type: std::any::type_name::<KeplerPairEvolutionKernel>().into(),
        description: "Prepares candidate PointMass states for an accepted elliptic pair and advances target spectators under the pair's endpoint gravity Field. It does not select the orbital regime or publish accepted state.".into(),
        input_field_ids: Vec::new(),
        input_phenomenon_type_ids: vec![
            crate::usf_content::phenomena::point_mass::POINT_MASS_TYPE_ID.into(),
        ],
        output_field_ids: Vec::new(),
    }
}

impl KeplerPairEvolutionKernel {
    /// Re-materialize pair members from edited orbital elements without
    /// advancing time. Non-pair target state is preserved unchanged.
    pub fn apply_elements(
        &self,
        state: KeplerPairState,
        masses: &[PointMassBody],
        gravitational_constant: f64,
        elements: OrbitalElements,
    ) -> Result<Vec<PointMassBody>, KeplerPairEvolutionError> {
        if !elements.is_valid() {
            return Err(OrbitError::InvalidInput.into());
        }
        let pair_masses = pair_members(state.pair, masses)?;
        let propagated = self.pair_state_at(
            state.pair,
            &pair_masses,
            elements,
            state.barycenter,
            state.barycenter_velocity,
            gravitational_constant,
            0.0,
        )?;
        let mut updates = propagated
            .into_iter()
            .map(|body| (body.id(), body))
            .collect::<std::collections::BTreeMap<_, _>>();
        Ok(masses
            .iter()
            .map(|body| updates.remove(&body.id()).unwrap_or_else(|| body.clone()))
            .collect())
    }

    /// Propagate an elliptic pair by elapsed simulation time and return its
    /// barycentric body states. Pair order is canonical by Phenomenon ID.
    pub fn pair_state_at(
        &self,
        pair: OrbitPair,
        masses: &[PointMassBody],
        elements: OrbitalElements,
        barycenter: Vec3,
        barycenter_velocity: Vec3,
        gravitational_constant: f64,
        elapsed_seconds: f64,
    ) -> Result<[PointMassBody; 2], OrbitError> {
        if !elements.is_valid()
            || !barycenter.is_finite()
            || !barycenter_velocity.is_finite()
            || !gravitational_constant.is_finite()
            || gravitational_constant <= 0.0
            || !elapsed_seconds.is_finite()
        {
            return Err(OrbitError::InvalidInput);
        }
        let first = unique_member(masses, pair.first)?;
        let second = unique_member(masses, pair.second)?;
        let first_mass = first.state().mass().ok_or(OrbitError::InvalidInput)?;
        let second_mass = second.state().mass().ok_or(OrbitError::InvalidInput)?;
        if !first_mass.is_finite()
            || !second_mass.is_finite()
            || first_mass <= 0.0
            || second_mass <= 0.0
        {
            return Err(OrbitError::InvalidInput);
        }
        let total = first_mass + second_mass;
        let mu = gravitational_constant * total;
        let mean_motion = (mu / elements.semi_major_axis.powi(3)).sqrt();
        let mean = wrap(elements.mean_anomaly + mean_motion * elapsed_seconds);
        let eccentric_anomaly = solve_kepler(mean, elements.eccentricity)?;
        let eccentricity = elements.eccentricity;
        let root = (1.0 - eccentricity * eccentricity).sqrt();
        let x = elements.semi_major_axis * (eccentric_anomaly.cos() - eccentricity);
        let y = elements.semi_major_axis * root * eccentric_anomaly.sin();
        let scale =
            mean_motion * elements.semi_major_axis / (1.0 - eccentricity * eccentric_anomaly.cos());
        let vx = -scale * eccentric_anomaly.sin();
        let vy = scale * root * eccentric_anomaly.cos();
        let (r, v) = rotate_perifocal(
            Vec3([x, y, 0.0]),
            Vec3([vx, vy, 0.0]),
            elements.longitude_ascending_node,
            elements.inclination,
            elements.argument_periapsis,
        );
        let current_barycenter = barycenter.add(barycenter_velocity.scale(elapsed_seconds));
        let first_mass_fraction = first_mass / total;
        let second_mass_fraction = second_mass / total;
        let first_state = PointMassBody::new(
            pair.first,
            crate::usf_content::semantic_states::spherical_mass::SphericalMass {
                radius: first.state().radius,
                average_density: first.state().average_density,
                position: current_barycenter.subtract(r.scale(second_mass_fraction)),
                velocity: barycenter_velocity.subtract(v.scale(second_mass_fraction)),
                total_mass: first_mass,
            },
        );
        let second_state = PointMassBody::new(
            pair.second,
            crate::usf_content::semantic_states::spherical_mass::SphericalMass {
                radius: second.state().radius,
                average_density: second.state().average_density,
                position: current_barycenter.add(r.scale(first_mass_fraction)),
                velocity: barycenter_velocity.add(v.scale(first_mass_fraction)),
                total_mass: second_mass,
            },
        );
        if !first_state.state().position.is_finite()
            || !first_state.state().velocity.is_finite()
            || !second_state.state().position.is_finite()
            || !second_state.state().velocity.is_finite()
        {
            return Err(OrbitError::NumericalFailure);
        }
        Ok([first_state, second_state])
    }
}

impl Kernel<KeplerPairEvolutionInput<'_>> for KeplerPairEvolutionKernel {
    type Output = KeplerPairEvolutionOutput;
    type Error = KeplerPairEvolutionError;

    fn evaluate(
        &mut self,
        input: &KeplerPairEvolutionInput<'_>,
    ) -> Result<Self::Output, Self::Error> {
        let state = input.state;
        let settings = input.settings;
        if !settings.dt.is_finite()
            || settings.dt <= 0.0
            || !settings.gravitational_constant.is_finite()
            || settings.gravitational_constant <= 0.0
        {
            return Err(KeplerPairEvolutionError::InvalidSettings);
        }
        if !input.baseline_acceleration.is_finite() {
            return Err(KeplerPairEvolutionError::InvalidBaselineAcceleration);
        }
        let pair_masses = pair_members(state.pair, input.masses)?;
        let propagated = self.pair_state_at(
            state.pair,
            &pair_masses,
            state.elements,
            state.barycenter,
            state.barycenter_velocity,
            settings.gravitational_constant,
            settings.dt,
        )?;
        let mean_motion = orbital_mean_motion(
            state.elements,
            &pair_masses,
            settings.gravitational_constant,
        )?;
        let elements = OrbitalElements {
            mean_anomaly: (state.elements.mean_anomaly + mean_motion * settings.dt)
                .rem_euclid(std::f64::consts::TAU),
            ..state.elements
        };
        let barycenter_displacement = input
            .baseline_acceleration
            .scale(0.5 * settings.dt * settings.dt);
        let next_state = KeplerPairState {
            elements,
            barycenter: state
                .barycenter
                .add(state.barycenter_velocity.scale(settings.dt))
                .add(barycenter_displacement),
            barycenter_velocity: state
                .barycenter_velocity
                .add(input.baseline_acceleration.scale(settings.dt)),
            ..state
        };
        let translate_pair = |mut body: PointMassBody| {
            body.state_mut().position = body.state().position.add(barycenter_displacement);
            body.state_mut().velocity = body
                .state()
                .velocity
                .add(input.baseline_acceleration.scale(settings.dt));
            body
        };
        let propagated = propagated.map(translate_pair);
        let spectators = input
            .masses
            .iter()
            .filter(|body| body.id() != state.pair.first && body.id() != state.pair.second)
            .cloned()
            .collect::<Vec<_>>();
        if spectators.is_empty() {
            return Ok(KeplerPairEvolutionOutput {
                masses: propagated.to_vec(),
                state: next_state,
            });
        }

        let mut gravity_field_kernel = input.gravity_field_kernel;
        let pair_ids = [state.pair.first, state.pair.second];
        let pair_procedures = input
            .source_procedures
            .iter()
            .filter(|procedure| pair_ids.contains(&procedure.identity))
            .copied()
            .collect::<Vec<_>>();
        let initial_field = gravity_field_kernel.unsoftened_procedure_field(
            &pair_procedures,
            settings.gravitational_constant,
            input.baseline_acceleration,
        )?;
        let mut next_procedures = pair_procedures;
        crate::usf_content::kernels::gravity::synchronize_mass_procedure_kinematics(
            &mut next_procedures,
            &propagated,
        );
        let next_field = gravity_field_kernel.unsoftened_procedure_field(
            &next_procedures,
            settings.gravitational_constant,
            input.baseline_acceleration,
        )?;
        let drifted = crate::usf_content::kernels::n_body_gravity::drift_targets(
            &spectators,
            &initial_field,
            settings.dt,
        )?;
        let advanced_spectators = crate::usf_content::kernels::n_body_gravity::kick_targets(
            drifted,
            &next_field,
            settings.dt,
        )?;
        let mut updates = propagated
            .into_iter()
            .chain(advanced_spectators)
            .map(|body| (body.id(), body))
            .collect::<std::collections::BTreeMap<_, _>>();
        let masses = input
            .masses
            .iter()
            .map(|body| updates.remove(&body.id()).ok_or(OrbitError::MissingMember))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(KeplerPairEvolutionOutput {
            masses,
            state: next_state,
        })
    }
}

fn pair_members(
    pair: OrbitPair,
    masses: &[PointMassBody],
) -> Result<Vec<PointMassBody>, OrbitError> {
    let first = masses
        .iter()
        .find(|body| body.id() == pair.first)
        .cloned()
        .ok_or(OrbitError::MissingMember)?;
    let second = masses
        .iter()
        .find(|body| body.id() == pair.second)
        .cloned()
        .ok_or(OrbitError::MissingMember)?;
    Ok(vec![first, second])
}

fn unique_member(
    masses: &[PointMassBody],
    id: usf_core::phenomenon::PhenomenonId,
) -> Result<&PointMassBody, OrbitError> {
    let mut matching = masses.iter().filter(|mass| mass.id() == id);
    let member = matching.next().ok_or(OrbitError::MissingMember)?;
    if matching.next().is_some() {
        return Err(OrbitError::InvalidInput);
    }
    Ok(member)
}

fn solve_kepler(mean: f64, eccentricity: f64) -> Result<f64, OrbitError> {
    const MAX_ITERATIONS: usize = 64;
    if mean == 0.0 {
        return Ok(0.0);
    }
    let mut lower = 0.0;
    let mut upper = std::f64::consts::TAU;
    let mut eccentric_anomaly = std::f64::consts::PI;
    for _ in 0..MAX_ITERATIONS {
        eccentric_anomaly = 0.5 * (lower + upper);
        let residual = eccentric_anomaly - eccentricity * eccentric_anomaly.sin() - mean;
        if residual.abs() <= 1.0e-13 {
            return Ok(eccentric_anomaly);
        }
        if residual < 0.0 {
            lower = eccentric_anomaly;
        } else {
            upper = eccentric_anomaly;
        }
    }
    let residual = eccentric_anomaly - eccentricity * eccentric_anomaly.sin() - mean;
    (residual.abs() <= 1.0e-11)
        .then_some(eccentric_anomaly)
        .ok_or(OrbitError::NumericalFailure)
}

fn rotate_perifocal(
    position: Vec3,
    velocity: Vec3,
    node: f64,
    inclination: f64,
    periapsis: f64,
) -> (Vec3, Vec3) {
    let (sin_node, cos_node) = node.sin_cos();
    let (sin_inclination, cos_inclination) = inclination.sin_cos();
    let (sin_periapsis, cos_periapsis) = periapsis.sin_cos();
    let transform = |value: Vec3| {
        Vec3([
            (cos_node * cos_periapsis - sin_node * sin_periapsis * cos_inclination) * value.0[0]
                + (-cos_node * sin_periapsis - sin_node * cos_periapsis * cos_inclination)
                    * value.0[1],
            (sin_node * cos_periapsis + cos_node * sin_periapsis * cos_inclination) * value.0[0]
                + (-sin_node * sin_periapsis + cos_node * cos_periapsis * cos_inclination)
                    * value.0[1],
            sin_periapsis * sin_inclination * value.0[0]
                + cos_periapsis * sin_inclination * value.0[1],
        ])
    };
    (transform(position), transform(velocity))
}

fn wrap(angle: f64) -> f64 {
    angle.rem_euclid(std::f64::consts::TAU)
}

fn orbital_mean_motion(
    elements: OrbitalElements,
    masses: &[PointMassBody],
    gravitational_constant: f64,
) -> Result<f64, OrbitError> {
    let mass_sum = masses
        .iter()
        .try_fold(0.0, |sum, body| body.state().mass().map(|mass| sum + mass))
        .ok_or(OrbitError::InvalidInput)?;
    let mean_motion = (gravitational_constant * mass_sum / elements.semi_major_axis.powi(3)).sqrt();
    mean_motion
        .is_finite()
        .then_some(mean_motion)
        .ok_or(OrbitError::NumericalFailure)
}
