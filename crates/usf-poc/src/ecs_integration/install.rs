//! Initial materialization of one authored POC Universe into USF ECS.

use usf_ecs::{
    semantic::{AcceptedSemanticState, FieldRepresentation},
    WorldMut,
};

use crate::{
    orbit::model_selection::ActiveModel,
    runtime::transition::{prepare_field_instances, PocTransitionState},
    usf_content::{
        phenomena::point_mass::PointMass,
        universes::poc::{PocUniverseDefinition, PocUniverseError},
    },
};

use super::PocTransitionResource;

pub(crate) fn install(
    world: &mut WorldMut<'_>,
    definition: &PocUniverseDefinition,
    seed: u64,
) -> Result<(), PocUniverseError> {
    let procedures = definition.initial_mass_procedures();
    let mut transition = PocTransitionState::new(definition);
    let mass_states = transition
        .classify_initial_procedures(&procedures)
        .expect("validated bootstrap procedure must classify in the initial transition");

    let (mass_field, gravity_field) = prepare_field_instances(
        &procedures,
        definition.content().fields.mass_baseline_density,
        definition.content().fields.gravity_baseline_acceleration,
        definition.settings(),
        ActiveModel::SoftenedNBody,
    )
    .map_err(PocUniverseError::InvalidFieldConfiguration)?
    .into_fields();

    world.insert_resource(seed);
    world.insert_resource(PocTransitionResource(transition));

    for accepted in &mass_states {
        world.spawn(AcceptedSemanticState::new(accepted.clone()));
        world.spawn(PointMass::manifestation(
            *accepted.subject(),
            definition
                .initial_phenomenon_name(*accepted.subject())
                .map(str::to_owned)
                .unwrap_or_else(|| format!("Spherical mass {}", accepted.subject().get())),
            *accepted.state(),
        ));
    }
    world.spawn(FieldRepresentation::new(mass_field));
    world.spawn(FieldRepresentation::new(gravity_field));
    world.spawn(AcceptedSemanticState::new(
        definition.initial_semantic_state(),
    ));
    Ok(())
}
