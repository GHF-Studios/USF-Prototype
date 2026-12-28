//! Bevy schedule registration and one-tick POC transition orchestration.

use usf_app::{App, Update, exclusive_system};
use usf_ecs::WorldMut;

use crate::{
    runtime::transition::prepare_field_instances, transition_error::OrbitalTransitionError,
};

use super::{
    PocScaleComposition, PocSimulationClock, PocTransitionResource, current_mass_procedures,
    orbital_semantic_state, point_masses_from_semantics, publish_prepared_transitions,
};
use crate::spacetime::{
    CanonicalTime, LocalAcceleration, LocalPosition, LocalVelocity, SpacetimeMap,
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
    let spacetime = composition
        .content
        .iter()
        .map(|(&scale, content)| (scale, content.spacetime))
        .collect::<std::collections::BTreeMap<_, _>>();
    scales.sort_by_key(|scale| {
        let mut depth = 0;
        let mut cursor = Some(*scale);
        while let Some(current) = cursor {
            cursor = composition
                .content
                .get(&current)
                .and_then(|content| content.parent);
            if cursor.is_some() {
                depth += 1;
            }
        }
        depth
    });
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
        let current_masses = point_masses_from_semantics(world.as_ref(), scale);
        let current_semantic = orbital_semantic_state(world.as_ref(), scale)
            .ok_or(OrbitalTransitionError::SemanticStateNotInstalled)?;
        let current_procedures = current_mass_procedures(&world.as_ref(), scale)?;
        let transition = transitions
            .0
            .get(&scale)
            .ok_or(OrbitalTransitionError::CandidatePhenomenonSetChanged)?;
        let scale_mapping = spacetime
            .get(&scale)
            .ok_or(OrbitalTransitionError::CandidatePhenomenonSetChanged)?;
        let substeps = scale_mapping.solver_substeps;
        let local_step = transition.settings().dt;
        let time_rate = scale_mapping.local_time_rate();
        let local_elapsed = local_step * f64::from(substeps);
        let expected_local_elapsed = time_rate * canonical_step;
        if !canonical_step.is_finite()
            || canonical_step <= 0.0
            || !local_elapsed.is_finite()
            || !expected_local_elapsed.is_finite()
            || (local_elapsed - expected_local_elapsed).abs()
                > expected_local_elapsed.abs().max(1.0) * 1.0e-12
        {
            return Err(OrbitalTransitionError::CandidatePhenomenonSetChanged);
        }

        let mut working = transition.clone();
        let mut masses = current_masses.clone();
        let mut semantic = current_semantic.clone();
        for substep in 0..substeps {
            let fraction = (f64::from(substep) + 0.5) / f64::from(substeps);
            let epoch = current_epoch + canonical_step * fraction;
            let environment = if let Some(relation) = relations
                .iter()
                .find(|relation| relation.detail_scale == scale)
            {
                let before = current_mass_procedures(&world.as_ref(), relation.aggregate_scale)?;
                let after = candidate_procedures
                    .get(&relation.aggregate_scale)
                    .ok_or(OrbitalTransitionError::ScaleRelationMismatch)?;
                let parent_contributions =
                    interpolate_scale_contributions(&before, after, fraction)
                        .map_err(OrbitalTransitionError::Gravity)?;
                let detail_contributions =
                    crate::fields::integration::mass_procedures_from_bodies(&masses);
                let parent_mapping = *spacetime
                    .get(&relation.aggregate_scale)
                    .ok_or(OrbitalTransitionError::ScaleRelationMismatch)?;
                let detail_mapping = *spacetime
                    .get(&relation.detail_scale)
                    .ok_or(OrbitalTransitionError::ScaleRelationMismatch)?;
                Some(
                    crate::usf_content::kernels::scale_gravity::prepare_related_scale_gravity(
                        relation,
                        &parent_contributions,
                        &detail_contributions,
                        parent_mapping,
                        detail_mapping,
                        epoch,
                        transition.settings(),
                        transition.gravity_baseline_acceleration(),
                    )
                    .map_err(OrbitalTransitionError::Gravity)?,
                )
            } else {
                None
            };
            let prepared = if let Some(environment) = &environment {
                working.prepare_step_with_environment(
                    &masses,
                    &semantic,
                    &environment.sources,
                    environment.baseline_acceleration,
                )?
            } else {
                working.prepare_step(&masses, &semantic)?
            };
            masses = prepared.masses.clone();
            semantic = prepared.semantic_state.clone();
            working.accept(&prepared);
        }
        let prepared = working.finish_candidate(&current_masses, masses.clone(), semantic)?;
        let next_procedures = prepared.procedures_after(&current_procedures)?;
        let final_environment = if let Some(relation) = relations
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
            Some(
                crate::usf_content::kernels::scale_gravity::prepare_related_scale_gravity(
                    relation,
                    parent_contributions,
                    &next_procedures,
                    parent_mapping,
                    detail_mapping,
                    current_epoch + canonical_step,
                    transition.settings(),
                    transition.gravity_baseline_acceleration(),
                )
                .map_err(OrbitalTransitionError::Gravity)?,
            )
        } else {
            None
        };
        let fields = prepare_field_instances(
            &next_procedures,
            final_environment
                .as_ref()
                .map_or(&[][..], |environment| environment.procedures.as_slice()),
            transition.mass_baseline_density(),
            final_environment
                .as_ref()
                .map_or(transition.gravity_baseline_acceleration(), |environment| {
                    environment.baseline_acceleration
                }),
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

fn interpolate_scale_contributions(
    before: &[crate::usf_content::fields::mass::MassContribution],
    after: &[crate::usf_content::fields::mass::MassContribution],
    fraction: f64,
) -> Result<
    Vec<crate::usf_content::fields::mass::MassContribution>,
    crate::usf_content::kernels::gravity::GravityError,
> {
    if !fraction.is_finite() || !(0.0..=1.0).contains(&fraction) || before.len() != after.len() {
        return Err(crate::usf_content::kernels::gravity::GravityError::InvalidSettings);
    }
    before
        .iter()
        .map(|contribution| {
            let next = after
                .iter()
                .find(|candidate| candidate.identity == contribution.identity)
                .ok_or(
                    crate::usf_content::kernels::gravity::GravityError::InvalidBody(
                        contribution.identity,
                    ),
                )?;
            let mut interpolated = *contribution;
            interpolated.position = contribution
                .position
                .scale(1.0 - fraction)
                .add(next.position.scale(fraction));
            interpolated.velocity = contribution
                .velocity
                .scale(1.0 - fraction)
                .add(next.velocity.scale(fraction));
            Ok(interpolated)
        })
        .collect()
}

pub(super) fn validate_scale_relations(
    candidates: &std::collections::BTreeMap<
        crate::usf_content::universes::poc::PocScale,
        Vec<crate::usf_content::phenomena::point_mass::PointMassBody>,
    >,
    relations: &[crate::usf_content::universes::poc::PocScaleRelation],
    spacetime: &std::collections::BTreeMap<
        crate::usf_content::universes::poc::PocScale,
        crate::usf_content::universes::poc::ScaleSpacetime,
    >,
    canonical_epoch: f64,
) -> Result<(), OrbitalTransitionError> {
    for relation in relations {
        let aggregate = candidates
            .get(&relation.aggregate_scale)
            .and_then(|bodies| bodies.iter().find(|body| body.id() == relation.aggregate))
            .ok_or(OrbitalTransitionError::CandidatePhenomenonSetChanged)?;
        let members = candidates
            .get(&relation.detail_scale)
            .ok_or(OrbitalTransitionError::CandidatePhenomenonSetChanged)?;
        let mut total_mass = 0.0;
        let mut barycenter = crate::math::Vec3([0.0; 3]);
        let mut barycenter_velocity = crate::math::Vec3([0.0; 3]);
        for id in &relation.members {
            let body = members
                .iter()
                .find(|body| body.id() == *id)
                .ok_or(OrbitalTransitionError::CandidatePhenomenonSetChanged)?;
            let mass = body
                .state()
                .mass()
                .ok_or(OrbitalTransitionError::CandidatePhenomenonSetChanged)?;
            total_mass += mass;
            barycenter = barycenter.add(body.state().position.scale(mass));
            barycenter_velocity = barycenter_velocity.add(body.state().velocity.scale(mass));
        }
        if !total_mass.is_finite() || total_mass <= 0.0 {
            return Err(OrbitalTransitionError::CandidatePhenomenonSetChanged);
        }
        barycenter = barycenter.scale(1.0 / total_mass);
        barycenter_velocity = barycenter_velocity.scale(1.0 / total_mass);
        let relative_mass_error = (aggregate.state().total_mass - total_mass).abs()
            / aggregate.state().total_mass.abs().max(total_mass.abs());
        let parent_mapping = spacetime
            .get(&relation.aggregate_scale)
            .ok_or(OrbitalTransitionError::ScaleRelationMismatch)?;
        let detail_mapping = spacetime
            .get(&relation.detail_scale)
            .ok_or(OrbitalTransitionError::ScaleRelationMismatch)?;
        let parent_time = parent_mapping.map_time(CanonicalTime(canonical_epoch));
        let detail_time = detail_mapping.map_time(CanonicalTime(canonical_epoch));
        let zero = crate::math::Vec3([0.0; 3]);
        let _parent_origin = parent_mapping
            .map_kinematics(
                LocalPosition(aggregate.state().position),
                LocalVelocity(aggregate.state().velocity),
                LocalAcceleration(zero),
                parent_time,
            )
            .map_err(|_| OrbitalTransitionError::ScaleRelationMismatch)?;
        let detail_offset = detail_mapping
            .map_kinematics(
                LocalPosition(barycenter),
                LocalVelocity(barycenter_velocity),
                LocalAcceleration(zero),
                detail_time,
            )
            .map_err(|_| OrbitalTransitionError::ScaleRelationMismatch)?;
        // The detailed domain is a comoving barycentric chart. Its local
        // center offset and relative velocity must be zero after coordinate
        // conversion. Comparing these offsets directly avoids proving only
        // the arithmetic identity of adding and subtracting the same parent.
        let position_error = detail_offset.position.0.squared_length();
        let velocity_error = detail_offset.velocity.0.squared_length();
        if relative_mass_error > 1.0e-10 || position_error > 1.0e-18 || velocity_error > 1.0e-18 {
            return Err(OrbitalTransitionError::ScaleRelationMismatch);
        }
    }
    Ok(())
}
