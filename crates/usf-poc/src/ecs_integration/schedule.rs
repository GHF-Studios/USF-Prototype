//! Bevy schedule registration and one-tick POC transition orchestration.

use usf_app::{App, Update, exclusive_system};
use usf_ecs::WorldMut;

use crate::{
    runtime::scale_relations::{
        interpolate_scale_contributions, recenter_related_detail, validate_scale_relations,
    },
    runtime::transition::{
        RelatedScaleGravityInput, prepare_related_scale_environment, prepare_scale_field_instances,
    },
    transition_error::OrbitalTransitionError,
};

use super::{
    PocScaleComposition, PocSimulationClock, PocTransitionResource, publish_prepared_transitions,
    transition_snapshots,
};

pub(crate) fn register(app: &mut App) {
    app.add_systems(Update, exclusive_system(advance_poc));
}

fn advance_poc(world: &mut WorldMut<'_>) {
    prepare_and_publish_tick(world)
        .expect("the POC cannot advance without a coherent accepted transition");
}

fn prepare_and_publish_tick(world: &mut WorldMut<'_>) -> Result<(), OrbitalTransitionError> {
    let composition = world
        .get_resource::<PocScaleComposition>()
        .ok_or(OrbitalTransitionError::CandidatePhenomenonSetChanged)?;
    let mut scales = composition.scales.clone();
    let relations = composition.relations.clone();
    let canonical_step = composition.canonical_step;
    let spacetime = composition.spacetime.clone();
    scales.sort_by_key(|scale| {
        let mut depth = 0;
        let mut cursor = Some(*scale);
        while let Some(current) = cursor {
            cursor = composition.parents.get(&current).copied().flatten();
            if cursor.is_some() {
                depth += 1;
            }
        }
        depth
    });
    let snapshots = transition_snapshots(&world.as_ref(), &scales)?;
    let transitions = world
        .get_resource::<PocTransitionResource>()
        .ok_or(OrbitalTransitionError::CandidatePhenomenonSetChanged)?;
    let mut candidates = Vec::with_capacity(scales.len());
    let mut candidate_bodies: std::collections::BTreeMap<_, Vec<_>> =
        std::collections::BTreeMap::new();
    let mut candidate_procedures: std::collections::BTreeMap<_, Vec<_>> =
        std::collections::BTreeMap::new();
    let current_epoch = world
        .get_resource::<PocSimulationClock>()
        .ok_or(OrbitalTransitionError::CandidatePhenomenonSetChanged)?
        .0;

    for &scale in &scales {
        let snapshot = snapshots
            .get(&scale)
            .ok_or(OrbitalTransitionError::CandidatePhenomenonSetChanged)?;
        let current_semantic = snapshot
            .orbital_semantic
            .as_ref()
            .cloned()
            .ok_or(OrbitalTransitionError::SemanticStateNotInstalled)?;
        let current_procedures = snapshot
            .mass_procedures
            .as_deref()
            .ok_or(OrbitalTransitionError::FieldRepresentationChanged)?;
        let transition = transitions
            .0
            .get(&scale)
            .ok_or(OrbitalTransitionError::CandidatePhenomenonSetChanged)?;
        let scale_mapping = spacetime
            .get(&scale)
            .ok_or(OrbitalTransitionError::CandidatePhenomenonSetChanged)?;
        let substeps = scale_mapping.solver_substeps;
        let local_elapsed = scale_mapping
            .local_duration(current_epoch, current_epoch + canonical_step)
            .ok_or(OrbitalTransitionError::CandidatePhenomenonSetChanged)?;
        if !canonical_step.is_finite() || canonical_step <= 0.0 || !local_elapsed.is_finite() {
            return Err(OrbitalTransitionError::CandidatePhenomenonSetChanged);
        }

        let mut working = transition.clone();
        // Keep the accepted snapshot as the baseline for `finish_candidate`;
        // only the mutable working trajectory needs a per-scale copy.
        let mut masses = snapshot.masses.clone();
        let mut semantic = current_semantic.clone();
        for substep in 0..substeps {
            let start_fraction = f64::from(substep) / f64::from(substeps);
            let end_fraction = f64::from(substep + 1) / f64::from(substeps);
            let fraction = 0.5 * (start_fraction + end_fraction);
            let start_epoch = current_epoch + canonical_step * start_fraction;
            let epoch = current_epoch + canonical_step * fraction;
            let end_epoch = current_epoch + canonical_step * end_fraction;
            let local_dt = scale_mapping
                .local_duration(start_epoch, end_epoch)
                .ok_or(OrbitalTransitionError::CandidatePhenomenonSetChanged)?;
            let environment = if let Some(relation) = relations
                .iter()
                .find(|relation| relation.detail_scale == scale)
            {
                let before = snapshots
                    .get(&relation.aggregate_scale)
                    .and_then(|snapshot| snapshot.mass_procedures.as_ref())
                    .ok_or(OrbitalTransitionError::FieldRepresentationChanged)?;
                let after = candidate_procedures
                    .get(&relation.aggregate_scale)
                    .ok_or(OrbitalTransitionError::ScaleRelationMismatch)?;
                let parent_contributions = interpolate_scale_contributions(before, after, fraction)
                    .map_err(OrbitalTransitionError::Gravity)?;
                let detail_contributions =
                    crate::poc_mass_field_bridge::mass_procedures_from_bodies(&masses);
                let parent_mapping = *spacetime
                    .get(&relation.aggregate_scale)
                    .ok_or(OrbitalTransitionError::ScaleRelationMismatch)?;
                let detail_mapping = *spacetime
                    .get(&relation.detail_scale)
                    .ok_or(OrbitalTransitionError::ScaleRelationMismatch)?;
                Some(
                    prepare_related_scale_environment(
                        RelatedScaleGravityInput {
                            relation,
                            parent_procedures: &parent_contributions,
                            parent_mapping,
                            detail_mapping,
                            canonical_epoch: epoch,
                        },
                        &detail_contributions,
                        transition.settings(),
                        transition.gravity_baseline_acceleration(),
                    )
                    .map_err(OrbitalTransitionError::Gravity)?,
                )
            } else {
                None
            };
            let mut prepared = if let Some(environment) = &environment {
                working.prepare_step_with_environment(
                    &masses,
                    &semantic,
                    &environment.sources,
                    environment.baseline_acceleration,
                    local_dt,
                )?
            } else {
                working.prepare_step_with_environment(
                    &masses,
                    &semantic,
                    &[],
                    transition.gravity_baseline_acceleration(),
                    local_dt,
                )?
            };
            if let Some(relation) = relations
                .iter()
                .find(|relation| relation.detail_scale == scale)
            {
                recenter_related_detail(&mut prepared.masses, relation.members.as_slice())?;
                let pair = prepared.semantic_state.subject().pair();
                if relation.members.len() == 2
                    && pair.is_some_and(|pair| {
                        relation.members.contains(&pair.first)
                            && relation.members.contains(&pair.second)
                    })
                {
                    if let crate::usf_content::semantic_states::orbit::OrbitalClassification::EllipticPair {
                        barycenter,
                        barycenter_velocity,
                        ..
                    } = prepared.semantic_state.state_mut()
                    {
                        *barycenter = crate::math::Vec3([0.0; 3]);
                        *barycenter_velocity = crate::math::Vec3([0.0; 3]);
                    }
                }
            }
            masses = prepared.masses.clone();
            semantic = prepared.semantic_state.clone();
            working.accept(&prepared);
        }
        let prepared = working.finish_candidate(&snapshot.masses, masses.clone(), semantic)?;
        let next_procedures = prepared.procedures_after(current_procedures)?;
        let final_related_scale = if let Some(relation) = relations
            .iter()
            .find(|relation| relation.detail_scale == scale)
        {
            let parent_contributions = candidate_procedures
                .get(&relation.aggregate_scale)
                .ok_or(OrbitalTransitionError::ScaleRelationMismatch)?;
            let parent_mapping = *spacetime
                .get(&relation.aggregate_scale)
                .ok_or(OrbitalTransitionError::ScaleRelationMismatch)?;
            let detail_mapping = *spacetime
                .get(&relation.detail_scale)
                .ok_or(OrbitalTransitionError::ScaleRelationMismatch)?;
            Some(RelatedScaleGravityInput {
                relation,
                parent_procedures: parent_contributions,
                parent_mapping,
                detail_mapping,
                canonical_epoch: current_epoch + canonical_step,
            })
        } else {
            None
        };
        let fields = prepare_scale_field_instances(
            &next_procedures,
            final_related_scale,
            transition.mass_baseline_density(),
            transition.gravity_baseline_acceleration(),
            transition.settings(),
            prepared.coordinator.active_model(),
        )
        .map_err(OrbitalTransitionError::Gravity)?;
        candidate_bodies.insert(scale, masses);
        candidate_procedures.insert(scale, next_procedures);
        candidates.push((scale, prepared, fields));
    }

    let next_epoch = current_epoch + canonical_step;
    if !next_epoch.is_finite() {
        return Err(OrbitalTransitionError::CandidatePhenomenonSetChanged);
    }
    validate_scale_relations(&candidate_bodies, &relations, &spacetime, next_epoch)?;
    publish_prepared_transitions(world, candidates)?;
    world
        .get_resource_mut::<PocSimulationClock>()
        .expect("clock was preflighted before publishing scale candidates")
        .0 = next_epoch;
    Ok(())
}
