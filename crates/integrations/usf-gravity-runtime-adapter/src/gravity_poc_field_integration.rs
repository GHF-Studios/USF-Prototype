//! Runtime integration from the authored Field membership into hosted Fields.

use usf_core::field::{FieldId, FieldInstance};
use usf_bevy_host::{SpatialScale, Universe};
use usf_poc::{
    fields::{gravity::GravitationalField, mass::MassField, relations::FieldPhenomenonRelations},
    gravity::{GravitySettings, PointMass},
    gravity_field_integration::{
        gravity_field_from_sources, mass_field_contributions, mass_field_from_sources,
        mass_field_point_mass_sources, mass_field_sources, unsoftened_point_mass_gravity_field,
    },
    orbital::ActiveModel,
    phenomena::{AnchoredMassState, PointMassState},
};
use usf_runtime_workbench_api::RuntimeError;

use crate::POINT_MASS_SCALE;

/// Select positive-mass contributors for orbital classification and handoff.
pub(crate) fn influencing_mass_sources(
    masses: &[PointMass],
    anchored: &[usf_poc::gravity::AnchoredMass],
    relations: &FieldPhenomenonRelations,
) -> Vec<PointMass> {
    mass_field_point_mass_sources(masses, anchored, relations)
        .into_iter()
        .filter(|mass| mass.state().mass > 0.0)
        .collect()
}

/// A complete replacement set for the POC's hosted mass and gravity Fields.
/// Constructing it performs all domain evaluation without mutating the host.
pub(crate) struct PreparedFieldInstances(
    Vec<(
        SpatialScale,
        FieldInstance<MassField>,
        FieldInstance<GravitationalField>,
    )>,
);

/// Prepare Fields against either the current Phenomena or a candidate set at
/// the POC's PointMass scale. All other scales use their currently hosted
/// PointMass values.
pub(crate) fn prepare_field_instances(
    universe: &Universe,
    candidate_masses: Option<&[PointMass]>,
    candidate_anchored: Option<&[usf_poc::gravity::AnchoredMass]>,
    relations: &FieldPhenomenonRelations,
    settings: GravitySettings,
    active_model: ActiveModel,
) -> Result<PreparedFieldInstances, RuntimeError> {
    let scales = universe.spatial_scales().to_vec();
    let mut next_fields = Vec::with_capacity(scales.len());
    for scale in scales {
        let candidate = (scale == POINT_MASS_SCALE)
            .then_some(candidate_masses)
            .flatten();
        let masses = match candidate {
            Some(masses) => masses.to_vec(),
            None => universe
                .phenomena::<PointMassState>(scale)
                .unwrap_or_default()
                .iter()
                .cloned()
                .collect::<Vec<_>>(),
        };
        let sources = mass_field_sources(&masses, relations);
        let anchored = match (scale == POINT_MASS_SCALE)
            .then_some(candidate_anchored)
            .flatten()
        {
            Some(masses) => masses.to_vec(),
            None => universe
                .phenomena::<AnchoredMassState>(scale)
                .unwrap_or_default(),
        };
        let contributions = mass_field_contributions(&masses, &anchored, relations);
        let anchored_is_a_source = relations
            .contributors(&FieldId::new(MassField::DEFINITION_ID))
            .is_some_and(|ids| {
                anchored
                    .iter()
                    .any(|mass| mass.state().mass > 0.0 && ids.contains(&mass.id()))
            });
        let mass_field = mass_field_from_sources(contributions.iter().copied())
            .map_err(|error| RuntimeError(format!("mass Field update failed: {error:?}")))?;
        let gravity_field = if scale == POINT_MASS_SCALE
            && active_model == ActiveModel::KeplerTwoBody
            && !anchored_is_a_source
        {
            unsoftened_point_mass_gravity_field(&sources, settings.gravitational_constant)
        } else {
            gravity_field_from_sources(&contributions, settings)
        }
        .map_err(|error| RuntimeError(format!("gravity Field update failed: {error:?}")))?;
        next_fields.push((scale, mass_field, gravity_field));
    }

    Ok(PreparedFieldInstances(next_fields))
}

pub(crate) fn validate_field_publication(
    universe: &Universe,
    prepared: &PreparedFieldInstances,
) -> Result<(), RuntimeError> {
    for (scale, _, _) in &prepared.0 {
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
    Ok(())
}

pub(crate) fn publish_field_instances(universe: &mut Universe, prepared: PreparedFieldInstances) {
    for (scale, mass_field, gravity_field) in prepared.0 {
        assert!(universe.upsert_field_instance(scale, mass_field));
        assert!(universe.upsert_field_instance(scale, gravity_field));
    }
}
