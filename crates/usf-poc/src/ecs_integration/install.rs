//! Initial materialization of one authored POC Universe into USF ECS.

use usf_ecs::semantic::UniverseComposition;
use usf_ecs::{
    WorldMut,
    semantic::{AcceptedSemanticState, FieldRepresentation},
};

use crate::{
    runtime::transition::{
        PocTransitionState, RelatedScaleGravityInput, prepare_scale_field_instances,
    },
    usf_content::{
        phenomena::point_mass::PointMass,
        universes::poc::{PocScale, PocScaleMembership, PocUniverseDefinition, PocUniverseError},
    },
};

use super::{PocScaleComposition, PocSimulationClock, PocTransitionResource};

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
    // Prepare every fallible transition and Field before touching the world.
    // Related-scale gravity reads authored parent procedures directly;
    // installation order must not become an accidental dependency.
    let gravity_scales = definition.gravity_scale_domains().collect::<Vec<_>>();
    if gravity_scales.is_empty() {
        world.insert_resource(seed);
        if let Some(geometry) = &definition.content().geometry {
            crate::runtime::geometry_runtime::host_install::install(
                world,
                geometry,
                &definition.content().scale_domains,
            );
        }
        return Ok(());
    }
    let procedures_by_scale = gravity_scales
        .iter()
        .map(|&scale| (scale, definition.initial_mass_procedures_at(scale)))
        .collect::<std::collections::BTreeMap<_, _>>();
    let mut prepared_scales = Vec::with_capacity(gravity_scales.len());
    let mut transitions = std::collections::BTreeMap::new();
    for &scale in &gravity_scales {
        let content = definition
            .scale_content(scale)
            .expect("gravity scale domain has authored gravity content");
        let procedures = procedures_by_scale
            .get(&scale)
            .expect("every declared scale has an authored procedure set");
        let scale_domain = definition
            .scale_domain(scale)
            .expect("gravity content has a shared scale domain");
        let local_time_at_epoch = scale_domain
            .spacetime
            .local_time(0.0)
            .expect("validated POC clock maps canonical epoch zero");
        let mut transition = PocTransitionState::new(content, local_time_at_epoch);
        let initial_model = transition.coordinator().active_model();
        let mass_states = transition
            .classify_initial_procedures(procedures)
            .map_err(PocUniverseError::InvalidMassProcedure)?;
        let related_scale = definition
            .gravity_scale_relations()
            .iter()
            .find(|relation| relation.detail_scale == scale)
            .map(|relation| {
                let parent = procedures_by_scale
                    .get(&relation.aggregate_scale)
                    .expect("validated aggregate scale has authored procedures");
                let parent_mapping = definition
                    .scale_domain(relation.aggregate_scale)
                    .expect("validated aggregate scale exists")
                    .spacetime;
                RelatedScaleGravityInput {
                    relation,
                    parent_procedures: parent,
                    parent_mapping,
                    detail_mapping: definition
                        .scale_domain(scale)
                        .expect("gravity content has a shared scale domain")
                        .spacetime,
                    canonical_epoch: 0.0,
                }
            });
        let (mass_field, gravity_field) = prepare_scale_field_instances(
            content.kernels,
            procedures,
            related_scale,
            content.fields.mass_baseline_density,
            content.fields.gravity_baseline_acceleration,
            definition.settings_at(scale),
            initial_model,
        )
        .map_err(PocUniverseError::InvalidFieldConfiguration)?
        .into_fields();

        prepared_scales.push((scale, mass_states, mass_field, gravity_field));
        transitions.insert(scale, transition);
    }

    // All operations below are infallible ECS publication. The World is still
    // untouched if any classification, relation, or Field preparation failed.
    world.insert_resource(seed);
    world.insert_resource(PocScaleComposition {
        canonical_step: definition.content().canonical_step,
        scales: gravity_scales,
        gravity_relations: definition.gravity_scale_relations().to_vec(),
        scale_parents: definition
            .scale_domains()
            .iter()
            .map(|&scale| {
                (
                    scale,
                    definition
                        .scale_domain(scale)
                        .expect("validated scale domain has content")
                        .parent,
                )
            })
            .collect(),
        spacetime: definition
            .scale_domains()
            .iter()
            .map(|&scale| {
                (
                    scale,
                    definition
                        .scale_domain(scale)
                        .expect("validated scale domain has content")
                        .spacetime,
                )
            })
            .collect(),
    });
    world.insert_resource(PocSimulationClock(0.0));
    world.insert_resource(PocTransitionResource(transitions));

    for (scale, mass_states, mass_field, gravity_field) in prepared_scales {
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
    }
    if let Some(geometry) = &definition.content().geometry {
        crate::runtime::geometry_runtime::host_install::install(
            world,
            geometry,
            &definition.content().scale_domains,
        );
    }
    Ok(())
}
