use crate::usf_content::{
    fields::mass::{MassContribution, MassField, MassFieldError},
    phenomena::point_mass::PointMassBody,
};
use usf_core::field::{FieldId, FieldInstance};

/// Build the analytical Mass Field from its own authored procedures.
/// This is not a projection from Phenomena.
pub fn mass_field_from_procedures(
    procedures: impl IntoIterator<Item = MassContribution>,
    baseline_density: f64,
) -> Result<FieldInstance<MassField>, MassFieldError> {
    MassField::with_baseline(baseline_density, procedures.into_iter().collect())
        .map(|field| FieldInstance::new(FieldId::new(MassField::DEFINITION_ID), field))
}

/// Build the current mass procedures from accepted spherical semantic values.
/// This is the POC's explicit simulation bridge; it does not make Phenomena
/// members or storage containers of the Mass Field.
pub fn mass_procedures_from_bodies(bodies: &[PointMassBody]) -> Vec<MassContribution> {
    bodies
        .iter()
        .map(|body| {
            let state = body.state();
            MassContribution {
                identity: body.id(),
                position: state.position,
                velocity: state.velocity,
                radius: state.radius,
                average_density: state.average_density,
            }
        })
        .collect()
}
