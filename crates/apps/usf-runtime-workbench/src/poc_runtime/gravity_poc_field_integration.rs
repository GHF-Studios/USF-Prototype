use crate::runtime_api::RuntimeError;
use usf_bevy_host::Universe;
use usf_core::field::FieldId;
use usf_poc::{
    fields::{
        gravity::GravitationalField, mass::MassField, mass_contributors::MassFieldContributors,
    },
    gravity::{GravitySettings, PointMass},
    gravity_runtime::PreparedFieldInstances,
    orbital::ActiveModel,
};

use super::POINT_MASS_SCALE;

/// Prepare replacement Fields through the POC-owned typed construction path.
pub(crate) fn prepare_field_instances(
    candidate_masses: &[PointMass],
    contributors: &MassFieldContributors,
    settings: GravitySettings,
    active_model: ActiveModel,
) -> Result<PreparedFieldInstances, RuntimeError> {
    usf_poc::gravity_runtime::prepare_field_instances(
        candidate_masses,
        contributors,
        settings,
        active_model,
    )
    .map_err(|error| RuntimeError(format!("Field update failed: {error:?}")))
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
    let (mass, gravity) = prepared.into_fields();
    assert!(universe.upsert_field_instance(POINT_MASS_SCALE, mass));
    assert!(universe.upsert_field_instance(POINT_MASS_SCALE, gravity));
}
