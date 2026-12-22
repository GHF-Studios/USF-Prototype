//! Runtime integration from the authored Field membership into hosted Fields.

use usf::field::FieldId;
use usf_bevy_runtime::Universe;
use usf_poc::{
    fields::{gravity::GravitationalField, mass::MassField, relations::FieldPhenomenonRelations},
    gravity::{GravitySettings, PointMass},
    gravity_field_integration::{
        mass_field_from_point_masses, mass_field_sources, point_mass_gravity_field,
        unsoftened_point_mass_gravity_field,
    },
    orbital::ActiveModel,
    phenomena::PointMassState,
};
use usf_runtime_api::RuntimeError;

use crate::{gravity_poc_phenomenon_integration::point_mass_snapshot, POINT_MASS_SCALE};

/// Select positive-mass contributors for orbital classification and handoff.
pub(crate) fn influencing_mass_sources(
    masses: &[PointMass],
    relations: &FieldPhenomenonRelations,
) -> Vec<PointMass> {
    mass_field_sources(masses, relations)
        .into_iter()
        .filter(|mass| mass.mass > 0.0)
        .collect()
}

/// Rebuild every hosted scale representation from current Phenomena and the
/// authored membership relation. Preflight every replacement before publishing
/// any representation, so a type/scale mismatch cannot leave a partial update.
pub(crate) fn synchronize_fields(
    universe: &mut Universe,
    relations: &FieldPhenomenonRelations,
    settings: GravitySettings,
    active_model: ActiveModel,
) -> Result<(), RuntimeError> {
    let scales = universe.spatial_scales().to_vec();
    let mut next_fields = Vec::with_capacity(scales.len());
    for scale in scales {
        let masses = universe
            .phenomena::<PointMassState>(scale)
            .unwrap_or_default()
            .iter()
            .map(point_mass_snapshot)
            .collect::<Vec<_>>();
        let sources = mass_field_sources(&masses, relations);
        let mass_field = mass_field_from_point_masses(&sources)
            .map_err(|error| RuntimeError(format!("mass Field update failed: {error:?}")))?;
        let gravity_field =
            if scale == POINT_MASS_SCALE && active_model == ActiveModel::KeplerTwoBody {
                unsoftened_point_mass_gravity_field(&sources, settings.gravitational_constant)
            } else {
                point_mass_gravity_field(&sources, settings)
            }
            .map_err(|error| RuntimeError(format!("gravity Field update failed: {error:?}")))?;
        next_fields.push((scale, mass_field, gravity_field));
    }

    for (scale, _, _) in &next_fields {
        if !universe
            .can_upsert_field_instance::<MassField>(&FieldId::new(MassField::DEFINITION_ID), *scale)
            || !universe.can_upsert_field_instance::<GravitationalField>(
                &FieldId::new(GravitationalField::DEFINITION_ID),
                *scale,
            )
        {
            return Err(RuntimeError(format!(
                "Field representation type changed at scale {}",
                scale.label()
            )));
        }
    }

    for (scale, mass_field, gravity_field) in next_fields {
        assert!(universe.upsert_field_instance(scale, mass_field));
        assert!(universe.upsert_field_instance(scale, gravity_field));
    }
    Ok(())
}
