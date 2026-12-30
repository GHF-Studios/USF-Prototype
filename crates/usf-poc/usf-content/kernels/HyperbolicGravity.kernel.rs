//! One covariant H³ gravity transition driven by the H³ acceleration Field.

use crate::{
    math::geometry::hyperbolic3::Hyperbolic3,
    usf_content::{
        fields::hyperbolic_gravity::{
            HyperbolicGravityError, HyperbolicGravityField, HyperbolicMassProcedure,
        },
        phenomena::hyperbolic_point_mass::HyperbolicPointMass,
    },
};
use usf_core::{definition::KernelDefinition, kernel::Kernel, phenomenon::PhenomenonId};

/// Inputs required to prepare one local H³ gravity transition.
pub struct HyperbolicGravityInputs<'a> {
    pub geometry: Hyperbolic3,
    pub bodies: &'a [(PhenomenonId, HyperbolicPointMass)],
    pub gravitational_constant: f64,
    pub dt: f64,
}

/// Candidate local state and its matching derived Gravity Field.
#[derive(Clone, Debug, PartialEq)]
pub struct HyperbolicGravityCandidate {
    pub bodies: Vec<(PhenomenonId, HyperbolicPointMass)>,
    pub gravity_field: HyperbolicGravityField,
}

/// Content-authored H³ point-mass gravity and covariant integration Kernel.
#[derive(Clone, Copy, Debug, Default)]
pub struct HyperbolicGravityKernel;

impl HyperbolicGravityKernel {
    pub const DEFINITION_ID: &'static str = "hyperbolic-gravity";

    pub fn definition() -> KernelDefinition {
        KernelDefinition {
            id: Self::DEFINITION_ID.into(),
            name: "Hyperbolic point-mass gravity".into(),
            rust_type: std::any::type_name::<Self>().into(),
            description: "Samples a continuous H³ acceleration Field and prepares a tangent-space velocity kick, geodesic exponential-map drift, parallel transport, and final kick.".into(),
            input_field_ids: vec![HyperbolicGravityField::DEFINITION_ID.into()],
            input_phenomenon_type_ids: vec![],
            output_field_ids: vec![HyperbolicGravityField::DEFINITION_ID.into()],
        }
    }
}

impl Kernel<HyperbolicGravityInputs<'_>> for HyperbolicGravityKernel {
    type Output = HyperbolicGravityCandidate;
    type Error = HyperbolicGravityError;

    fn evaluate(
        &mut self,
        inputs: &HyperbolicGravityInputs<'_>,
    ) -> Result<Self::Output, Self::Error> {
        if !inputs.dt.is_finite() || inputs.dt <= 0.0 {
            return Err(HyperbolicGravityError::InvalidTimeStep);
        }
        if !inputs.gravitational_constant.is_finite() || inputs.gravitational_constant < 0.0 {
            return Err(HyperbolicGravityError::InvalidGravitationalConstant);
        }
        if inputs.bodies.len() < 2 {
            return Err(HyperbolicGravityError::TooFewSources);
        }
        let initial_field = field_for(inputs, inputs.bodies.iter().copied())?;
        let mut drifted = Vec::with_capacity(inputs.bodies.len());
        for (identity, body) in inputs.bodies.iter().copied() {
            let acceleration = initial_field.sample_at(identity, body.position())?;
            let velocity = inputs.geometry.add_tangent(
                body.position(),
                body.velocity(),
                acceleration,
                0.5 * inputs.dt,
            )?;
            let position = inputs
                .geometry
                .exp_map(body.position(), velocity, inputs.dt)?;
            let velocity =
                inputs
                    .geometry
                    .parallel_transport(body.position(), position, velocity)?;
            drifted.push((
                identity,
                HyperbolicPointMass::new(inputs.geometry, body.mass(), position, velocity)?,
            ));
        }

        let final_field = field_for(inputs, drifted.iter().copied())?;
        let mut bodies = Vec::with_capacity(drifted.len());
        for (identity, body) in drifted {
            let acceleration = final_field.sample_at(identity, body.position())?;
            let velocity = inputs.geometry.add_tangent(
                body.position(),
                body.velocity(),
                acceleration,
                0.5 * inputs.dt,
            )?;
            bodies.push((
                identity,
                HyperbolicPointMass::new(inputs.geometry, body.mass(), body.position(), velocity)?,
            ));
        }
        Ok(HyperbolicGravityCandidate {
            bodies,
            gravity_field: final_field,
        })
    }
}

fn field_for<'a>(
    inputs: &HyperbolicGravityInputs<'a>,
    bodies: impl IntoIterator<Item = (PhenomenonId, HyperbolicPointMass)>,
) -> Result<HyperbolicGravityField, HyperbolicGravityError> {
    HyperbolicGravityField::new(
        inputs.geometry,
        inputs.gravitational_constant,
        bodies.into_iter().map(HyperbolicMassProcedure::from),
    )
}
