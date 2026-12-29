//! Initial materialization of one authored POC Universe into USF ECS.

use usf_ecs::semantic::UniverseComposition;
use usf_ecs::{
    semantic::{AcceptedSemanticState, FieldRepresentation},
    WorldMut,
};

use crate::{
    orbit::model_selection::ActiveModel,
    runtime::transition::{prepare_field_instances, PocTransitionState},
    usf_content::{
        phenomena::point_mass::PointMass,
        universes::poc::{PocScale, PocScaleMembership, PocUniverseDefinition, PocUniverseError},
    },
};

use super::{
    current_mass_procedures, PocScaleComposition, PocSimulationClock, PocTransitionResource,
};

impl UniverseComposition for PocUniverseDefinition {
    type Scale = PocScale;
    type InstallError = PocUniverseError;

    fn scale_domains(&self) -> &[Self::Scale] {
        PocUniverseDefinition::scale_domains(self)
    }

    fn install(&self, seed: u64, world: &mut WorldMut<'_>) -> Result<(), Self::InstallError> {
        install(world, self, seed)
    }
}

pub(crate) fn install(
    world: &mut WorldMut<'_>,
    definition: &PocUniverseDefinition,
    seed: u64,
) -> Result<(), PocUniverseError> {
    world.insert_resource(seed);
    world.insert_resource(PocScaleComposition {
        canonical_step: definition.content().canonical_step,
        scales: definition.scale_domains().to_vec(),
        relations: definition.scale_relations().to_vec(),
        content: definition
            .scale_domains()
            .iter()
            .map(|&scale| {
                (
                    scale,
                    definition
                        .scale_content(scale)
                        .expect("validated scale domain has content")
                        .clone(),
                )
            })
            .collect(),
    });
    world.insert_resource(PocSimulationClock(0.0));

    let mut transitions = std::collections::BTreeMap::new();
    for &scale in definition.scale_domains() {
        let content = definition
            .scale_content(scale)
            .expect("validated scale domain has content");
        let procedures = definition.initial_mass_procedures_at(scale);
        let mut transition = PocTransitionState::new(definition, scale);
        let mass_states = transition
            .classify_initial_procedures(&procedures)
            .expect("validated bootstrap procedure must classify in the initial transition");
        let related_environment = definition
            .scale_relations()
            .iter()
            .find(|relation| relation.detail_scale == scale)
            .map(|relation| {
                let parent = current_mass_procedures(&world.as_ref(), relation.aggregate_scale)
                    .expect("parent Mass Field is installed before child scale fields");
                let parent_mapping = definition
                    .scale_content(relation.aggregate_scale)
                    .expect("validated aggregate scale exists")
                    .spacetime;
                crate::usf_content::kernels::scale_gravity::prepare_related_scale_gravity(
                    relation,
                    &parent,
                    &procedures,
                    parent_mapping,
                    content.spacetime,
                    0.0,
                    definition.settings_at(scale),
                    content.fields.gravity_baseline_acceleration,
                )
            })
            .transpose()
            .map_err(PocUniverseError::InvalidFieldConfiguration)?;
        let (mass_field, gravity_field) = prepare_field_instances(
            &procedures,
            related_environment
                .as_ref()
                .map_or(&[][..], |environment| environment.procedures.as_slice()),
            content.fields.mass_baseline_density,
            related_environment.as_ref().map_or(
                content.fields.gravity_baseline_acceleration,
                |environment| environment.baseline_acceleration,
            ),
            definition.settings_at(scale),
            ActiveModel::SoftenedNBody,
        )
        .map_err(PocUniverseError::InvalidFieldConfiguration)?
        .into_fields();

        for accepted in &mass_states {
            world.spawn((
                PocScaleMembership(scale),
                AcceptedSemanticState::new(accepted.clone()),
            ));
            let (phenomenon, name, position, velocity, extent, density) = PointMass::manifestation(
                *accepted.subject(),
                definition
                    .initial_phenomenon_name(*accepted.subject())
                    .map(str::to_owned)
                    .unwrap_or_else(|| format!("Spherical mass {}", accepted.subject().get())),
                *accepted.state(),
            );
            world.spawn((
                PocScaleMembership(scale),
                phenomenon,
                name,
                position,
                velocity,
                extent,
                density,
            ));
        }
        world.spawn((
            PocScaleMembership(scale),
            FieldRepresentation::new(mass_field),
        ));
        world.spawn((
            PocScaleMembership(scale),
            FieldRepresentation::new(gravity_field),
        ));
        world.spawn((
            PocScaleMembership(scale),
            AcceptedSemanticState::new(definition.initial_semantic_state_at(scale)),
        ));
        transitions.insert(scale, transition);
    }
    world.insert_resource(PocTransitionResource(transitions));
    Ok(())
}
