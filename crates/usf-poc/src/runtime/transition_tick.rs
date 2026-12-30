//! Cross-scale POC candidate preparation for one accepted Universe step.

use std::collections::BTreeMap;

use crate::{
    runtime::{
        gravity_relations::{
            interpolate_scale_contributions, recenter_related_detail,
            validate_gravity_scale_relations,
        },
        transition::{PocTransitionState, PreparedScaleTransition, prepare_scale_field_instances},
    },
    transition_error::OrbitalTransitionError,
    usf_content::universes::poc::{PocScale, ScaleSpacetime},
    usf_content::{fields::mass::MassContribution, phenomena::point_mass::PointMassBody},
    usf_content::{
        gravity::{RelatedScaleGravityInput, prepare_related_scale_environment},
        relations::gravity_scale::PocGravityScaleRelation,
        semantic_states::orbit::OrbitalSemanticStateInstance,
    },
};

/// Accepted participant data gathered by the ECS read adapter for one scale.
pub(crate) struct PocScaleSnapshot {
    pub(crate) masses: Vec<PointMassBody>,
    pub(crate) orbital_semantic: Option<OrbitalSemanticStateInstance>,
    pub(crate) mass_procedures: Option<Vec<MassContribution>>,
}

pub(crate) struct PreparedPocStep {
    pub(crate) scale_transitions: Vec<PreparedScaleTransition>,
    pub(crate) next_epoch: f64,
}

/// Prepare the POC's complete cross-scale candidate without reading or mutating
/// ECS state. The adapter owns snapshot gathering and accepted publication.
pub(crate) fn prepare(
    scales: &[PocScale],
    parents: &BTreeMap<PocScale, Option<PocScale>>,
    gravity_relations: &[PocGravityScaleRelation],
    spacetime: &BTreeMap<PocScale, ScaleSpacetime>,
    canonical_step: f64,
    transitions: &BTreeMap<PocScale, PocTransitionState>,
    snapshots: &BTreeMap<PocScale, PocScaleSnapshot>,
    current_epoch: f64,
) -> Result<PreparedPocStep, OrbitalTransitionError> {
    let mut scales = scales.to_vec();
    scales.sort_by_key(|scale| {
        let mut depth = 0;
        let mut cursor = Some(*scale);
        while let Some(current) = cursor {
            cursor = parents.get(&current).copied().flatten();
            if cursor.is_some() {
                depth += 1;
            }
        }
        depth
    });
    let mut candidates = Vec::with_capacity(scales.len());
    let mut candidate_bodies: std::collections::BTreeMap<_, Vec<_>> =
        std::collections::BTreeMap::new();
    let mut candidate_procedures: std::collections::BTreeMap<_, Vec<_>> =
        std::collections::BTreeMap::new();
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
        // The accepted Field procedure set drives gravity. Each local
        // substep advances the procedures for its evolved targets while
        // retaining any other accepted contribution.
        let mut procedures = current_procedures.to_vec();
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
            let environment = if let Some(relation) = gravity_relations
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
                let detail_contributions = &procedures;
                let parent_mapping = *spacetime
                    .get(&relation.aggregate_scale)
                    .ok_or(OrbitalTransitionError::ScaleRelationMismatch)?;
                let detail_mapping = *spacetime
                    .get(&relation.detail_scale)
                    .ok_or(OrbitalTransitionError::ScaleRelationMismatch)?;
                Some(
                    prepare_related_scale_environment(
                        transition.kernels(),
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
            let (sources, field_procedures, baseline_acceleration) =
                if let Some(environment) = &environment {
                    (
                        environment.sources.as_slice(),
                        environment.procedures.as_slice(),
                        environment.baseline_acceleration,
                    )
                } else {
                    (&[][..], &[][..], transition.gravity_baseline_acceleration())
                };
            let mut prepared = working.prepare_step_with_environment(
                &masses,
                &procedures,
                &semantic,
                sources,
                field_procedures,
                baseline_acceleration,
                local_dt,
            )?;
            if let Some(relation) = gravity_relations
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
                    } = &mut *prepared.semantic_state.state_mut()
                    {
                        *barycenter = crate::math::Vec3([0.0; 3]);
                        *barycenter_velocity = crate::math::Vec3([0.0; 3]);
                    }
                }
            }
            let mut next_procedures = prepared.procedures_after(&procedures)?;
            crate::usf_content::kernels::gravity::synchronize_mass_procedure_kinematics(
                &mut next_procedures,
                &prepared.masses,
            );
            procedures = next_procedures;
            masses = prepared.masses.clone();
            semantic = prepared.semantic_state.clone();
            working.accept(&prepared);
        }
        let prepared = working.finish_candidate(&snapshot.masses, masses.clone(), semantic)?;
        let next_procedures = prepared.procedures_after(current_procedures)?;
        let final_related_scale = if let Some(relation) = gravity_relations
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
            transition.kernels(),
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
        candidates.push(PreparedScaleTransition {
            scale,
            transition: prepared,
            fields,
        });
    }

    let next_epoch = current_epoch + canonical_step;
    if !next_epoch.is_finite() {
        return Err(OrbitalTransitionError::CandidatePhenomenonSetChanged);
    }
    validate_gravity_scale_relations(&candidate_bodies, gravity_relations, spacetime, next_epoch)?;
    Ok(PreparedPocStep {
        scale_transitions: candidates,
        next_epoch,
    })
}
