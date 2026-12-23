//! Runtime integration from the authored Field membership into hosted Fields.

use crate::runtime_api::RuntimeError;
use usf_bevy_host::Universe;
use usf_core::field::{FieldId, FieldInstance};
use usf_poc::{
    fields::{
        gravity::GravitationalField, mass::MassField, mass_contributors::MassFieldContributors,
    },
    gravity::{GravitySettings, PointMass},
    gravity_field_integration::{
        gravity_field_from_sources, mass_field_contributions, mass_field_from_sources,
        mass_field_sources, unsoftened_point_mass_gravity_field,
    },
    orbital::ActiveModel,
};

use super::POINT_MASS_SCALE;

/// Select positive-mass contributors for orbital classification and handoff.
pub(crate) fn influencing_mass_sources(
    masses: &[PointMass],
    contributors: &MassFieldContributors,
) -> Vec<PointMass> {
    mass_field_sources(masses, contributors)
        .into_iter()
        .filter(|mass| mass.state().mass > 0.0)
        .collect()
}

/// A complete replacement set for the POC's hosted mass and gravity Fields.
/// Constructing it performs all domain evaluation without mutating the host.
pub(crate) struct PreparedFieldInstances(
    FieldInstance<MassField>,
    FieldInstance<GravitationalField>,
);

/// Prepare the two Field representations for the POC's single PointMass scale.
pub(crate) fn prepare_field_instances(
    candidate_masses: &[PointMass],
    contributors: &MassFieldContributors,
    settings: GravitySettings,
    active_model: ActiveModel,
) -> Result<PreparedFieldInstances, RuntimeError> {
    let sources = mass_field_sources(candidate_masses, contributors);
    let contributions = mass_field_contributions(candidate_masses, contributors);
    let mass_field = mass_field_from_sources(contributions.iter().copied())
        .map_err(|error| RuntimeError(format!("mass Field update failed: {error:?}")))?;
    let gravity_field = if active_model == ActiveModel::KeplerTwoBody {
        unsoftened_point_mass_gravity_field(&sources, settings.gravitational_constant)
    } else {
        gravity_field_from_sources(&contributions, settings)
    }
    .map_err(|error| RuntimeError(format!("gravity Field update failed: {error:?}")))?;

    Ok(PreparedFieldInstances(mass_field, gravity_field))
}

pub(crate) fn validate_field_publication(universe: &Universe) -> Result<(), RuntimeError> {
    if !universe.can_upsert_field_instance::<MassField>(
        &FieldId::new(MassField::DEFINITION_ID),
        POINT_MASS_SCALE,
    ) || !universe.can_upsert_field_instance::<GravitationalField>(
        &FieldId::new(GravitationalField::DEFINITION_ID),
        POINT_MASS_SCALE,
    ) {
        return Err(RuntimeError(format!(
            "Field representation type changed at scale {}",
            POINT_MASS_SCALE.label()
        )));
    }
    Ok(())
}

pub(crate) fn publish_field_instances(universe: &mut Universe, prepared: PreparedFieldInstances) {
    assert!(universe.upsert_field_instance(POINT_MASS_SCALE, prepared.0));
    assert!(universe.upsert_field_instance(POINT_MASS_SCALE, prepared.1));
}
