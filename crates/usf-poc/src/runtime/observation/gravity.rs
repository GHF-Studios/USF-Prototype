//! Gravity-domain projection of accepted POC state into observation values.

use std::collections::VecDeque;
use usf_core::runtime::{
    InspectableValue, MechanismStateSnapshot, ObservationContext, UniverseSnapshot,
};

use crate::orbit::OrbitalCoordinator;
use crate::usf_content::classifiers::orbit::OrbitalClassifier;
use crate::usf_content::universes::poc::PocScale;

use super::{PocUniverseState, empty_scale_snapshot, fields, participants};

pub(super) fn snapshot(state: &PocUniverseState, context: &ObservationContext) -> UniverseSnapshot {
    let scale = state
        .selected_scale(context)
        .or_else(|| state.definition.gravity_scale_domains().next())
        .unwrap_or_else(|| state.definition.scale_domains()[0]);
    let mut snapshot = empty_scale_snapshot(state, scale);
    if let Some(status) = append_content(state, scale, &mut snapshot) {
        snapshot.status = status;
    }
    snapshot
}

pub(super) fn append_content(
    state: &PocUniverseState,
    scale: PocScale,
    snapshot: &mut UniverseSnapshot,
) -> Option<String> {
    state.definition.scale_content(scale)?;
    let transition = state.transition_state_at(scale);
    let semantic = transition.coordinator();
    let semantic_state = state
        .semantic_state_at(scale)
        .expect("the POC installs its orbital Semantic State");
    let masses = state
        .point_masses(scale)
        .expect("the selected POC scale is installed");
    let mass_procedures = state
        .mass_procedures(scale)
        .expect("the selected POC scale has an accepted Mass Field");
    let names = crate::ecs_integration::point_mass_names(state.app.world(), scale);
    let has_parent_gravity = state
        .definition
        .gravity_scale_relations()
        .iter()
        .any(|relation| relation.detail_scale == scale);
    let empty_history = VecDeque::new();
    let history = state.history.get(&scale).unwrap_or(&empty_history);
    let phenomena = participants::phenomenon_snapshots(scale, &masses, &names);
    snapshot.spatial_extent = participants::aggregate_extent(&phenomena);
    snapshot
        .fields
        .extend(fields::field_snapshots(state, scale));
    snapshot
        .field_contributions
        .extend(fields::field_contribution_snapshots(state, scale));
    snapshot
        .semantic_states
        .extend(participants::semantic_state_snapshots(
            scale,
            &semantic_state,
            &masses,
        ));
    snapshot
        .mechanism_states
        .extend(mechanism_state_snapshots(scale, &transition));
    snapshot.phenomena.extend(phenomena);
    snapshot
        .trajectories
        .extend(super::super::trajectory_observation::snapshots(
            history,
            scale.label().to_string(),
            &masses,
            &mass_procedures,
            state.definition.settings_at(scale),
            semantic,
            &semantic_state,
            transition.gravity_baseline_acceleration(),
            !has_parent_gravity,
        ));
    Some(simulation_status(semantic, has_parent_gravity))
}

fn mechanism_state_snapshots(
    scale: PocScale,
    transition: &crate::runtime::transition::PocTransitionState,
) -> Vec<MechanismStateSnapshot> {
    let progress = transition.coordinator().classifier.progress();
    vec![
        MechanismStateSnapshot {
            definition_id: OrbitalClassifier::DEFINITION_ID.into(),
            scale: scale.label().to_string(),
            value: InspectableValue::Record {
                type_name: std::any::type_name::<
                    crate::usf_content::classifiers::orbit::ClassificationProgress,
                >()
                .into(),
                fields: vec![
                    (
                        "pair".into(),
                        progress.pair.map_or(InspectableValue::None, |pair| {
                            InspectableValue::Sequence(vec![
                                InspectableValue::PhenomenonRef(pair.first),
                                InspectableValue::PhenomenonRef(pair.second),
                            ])
                        }),
                    ),
                    (
                        "source_field".into(),
                        progress
                            .source_field
                            .map_or(InspectableValue::None, |field| {
                                InspectableValue::Text(field.as_str().into())
                            }),
                    ),
                    (
                        "consecutive_observations".into(),
                        InspectableValue::Scalar(progress.consecutive_observations.into()),
                    ),
                    (
                        "required_observations".into(),
                        InspectableValue::Scalar(progress.required_observations.into()),
                    ),
                ],
            },
        },
        MechanismStateSnapshot {
            definition_id: "poc.gravity.active-evolution-kernel".into(),
            scale: scale.label().to_string(),
            value: InspectableValue::Text(
                transition
                    .coordinator()
                    .active_kernel_definition_id()
                    .into(),
            ),
        },
    ]
}

fn simulation_status(semantic: &OrbitalCoordinator, has_parent_gravity: bool) -> String {
    let perturbation = semantic.diagnostics.perturbation_ratio.map_or_else(
        || "perturbation ratio not evaluated".to_owned(),
        |ratio| format!("perturbation ratio {ratio:.3e}"),
    );
    let preview = if has_parent_gravity {
        " · future path unavailable for related scale"
    } else {
        ""
    };
    format!(
        "Ready · {} · {}{}",
        semantic.diagnostics.reason, perturbation, preview
    )
}
