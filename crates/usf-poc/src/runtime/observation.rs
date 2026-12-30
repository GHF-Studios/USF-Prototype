//! POC-specific composition of accepted state into runtime observations.

use usf_core::runtime::{ObservationContext, ScaleObservationContext, UniverseSnapshot};

use super::PocUniverseState;
use crate::usf_content::universes::poc::PocScale;

#[path = "observation/fields.rs"]
mod fields;
#[path = "observation/gravity.rs"]
mod gravity;
#[path = "observation/participants.rs"]
mod participants;
pub(super) fn semantic_subject_snapshot(
    subject: &crate::usf_content::semantic_states::orbit::OrbitalClassificationSubject,
) -> usf_core::runtime::SemanticSubjectSnapshot {
    participants::semantic_subject_snapshot(subject)
}

pub(super) fn snapshot(state: &PocUniverseState, context: &ObservationContext) -> UniverseSnapshot {
    if context.scale.is_all() {
        return all_scales_snapshot(state, context);
    }
    let selected_scale = state.selected_scale(context);
    if let Some(requested) = context.scale.specific() {
        if selected_scale.is_none() {
            let fallback = state.definition.scale_domains()[0];
            let mut snapshot = empty_scale_snapshot(state, fallback);
            snapshot.selected_scale = Some(requested.to_owned());
            snapshot.status = format!("No content at requested POC scale {requested}");
            return snapshot;
        }
    }
    let scale = selected_scale.expect("non-All POC observations resolve one authored scale");
    if state.definition.content().geometry.is_none() {
        return gravity::snapshot(state, scale);
    }

    let has_gravity = state
        .definition
        .gravity_scale_domains()
        .any(|gravity_scale| gravity_scale == scale);
    let mut snapshot = if has_gravity {
        gravity::snapshot(state, scale)
    } else {
        empty_scale_snapshot(state, scale)
    };
    super::cube_runtime::observation::append(state, context, &mut snapshot);
    if has_gravity {
        // Gravity values and geometry vertices use separate local charts. Until
        // a snapshot carries a common-frame extent, do not invent one.
        snapshot.spatial_extent = None;
        snapshot.status = format!("{} · geometry", snapshot.status);
    } else {
        snapshot.status = "Cosmic cube · geometry".into();
    }
    snapshot
}

fn empty_scale_snapshot(state: &PocUniverseState, scale: PocScale) -> UniverseSnapshot {
    UniverseSnapshot {
        seed: state.seed,
        update_count: state.update_count,
        status: format!("No gravity-authored content at POC scale {}", scale.label()),
        scales: state
            .definition
            .scale_domains()
            .iter()
            .map(|scale| scale.label().to_string())
            .collect(),
        scale_contexts: scale_contexts(state),
        selected_scale: Some(scale.label().to_string()),
        spatial_extent: None,
        fields: Vec::new(),
        field_contributions: Vec::new(),
        semantic_states: Vec::new(),
        mechanism_states: Vec::new(),
        phenomena: Vec::new(),
        spatial_geometry: Vec::new(),
        phenomenon_relations: Vec::new(),
        spatial_charts: Vec::new(),
        spatial_chart_mappings: Vec::new(),
        trajectories: Vec::new(),
    }
}

fn all_scales_snapshot(state: &PocUniverseState, context: &ObservationContext) -> UniverseSnapshot {
    let scales = state.definition.scale_domains();
    let first = scales
        .first()
        .copied()
        .expect("a running POC Universe has at least one scale");
    let mut combined = empty_scale_snapshot(state, first);
    if state.definition.content().geometry.is_some() {
        super::cube_runtime::observation::append(state, context, &mut combined);
        combined.status = "Cosmic cube · geometry".into();
    }

    for scale in state
        .definition
        .gravity_scale_domains()
        .filter(|scale| scale_meets_composite_floor(*scale, context))
    {
        let _ = gravity::append_content(state, scale, &mut combined);
    }
    combined.selected_scale = None;
    combined.spatial_extent = None;
    let content_scales = scales
        .iter()
        .filter(|scale| {
            let label = scale.label().to_string();
            combined
                .fields
                .iter()
                .any(|field| field.scale == label && !field.entries.is_empty())
                || combined.field_contributions.iter().any(|contribution| {
                    contribution.scale == label && !contribution.procedures.is_empty()
                })
                || combined
                    .semantic_states
                    .iter()
                    .any(|semantic| semantic.scale == label)
                || combined
                    .phenomena
                    .iter()
                    .any(|phenomenon| phenomenon.scale == label)
        })
        .count();
    combined.status = format!(
        "All scales · {} declared · observed in {content_scales}",
        scales.len()
    );
    combined
}

fn scale_meets_composite_floor(scale: PocScale, context: &ObservationContext) -> bool {
    context
        .view_demand
        .as_ref()
        .and_then(|demand| demand.scale_floor.as_deref())
        .is_none_or(|floor| {
            floor
                .parse::<i32>()
                .is_ok_and(|floor| scale.label() >= floor)
        })
}

fn scale_contexts(state: &PocUniverseState) -> Vec<ScaleObservationContext> {
    let epoch = state
        .app
        .world()
        .get_resource::<crate::ecs_integration::PocSimulationClock>()
        .map_or(0.0, |clock| clock.0);
    let canonical_spatial_unit = state
        .definition
        .scale_domains()
        .iter()
        .filter_map(|&scale| state.definition.scale_domain(scale))
        .find(|domain| domain.parent.is_none())
        .map(|content| content.spacetime.spatial_unit_name)
        .unwrap_or("canonical length");
    state
        .definition
        .scale_domains()
        .iter()
        .filter_map(|&scale| {
            let domain = state.definition.scale_domain(scale)?;
            let mapping = domain.spacetime;
            let coordinate_origin = state
                .definition
                .gravity_scale_relations()
                .iter()
                .find(|relation| relation.detail_scale == scale)
                .map(|relation| relation.aggregate);
            Some(ScaleObservationContext {
                scale: scale.label().to_string(),
                parent_scale: domain.parent.map(|parent| parent.label().to_string()),
                canonical_epoch: epoch,
                local_epoch: mapping.local_time(epoch)?,
                local_time_rate: mapping.local_time_rate_at(epoch),
                local_time_rate_acceleration: mapping.local_time_rate_acceleration,
                clock_unit_scale: mapping.clock_unit_scale,
                semantic_time_rate: mapping.semantic_time_rate,
                canonical_length_per_local_unit: mapping.spatial_unit,
                coordinate_origin,
                coordinate_frame: coordinate_origin.map_or_else(
                    || format!("scale-{}", scale.label()),
                    |origin| format!("relative-to-phenomenon-{}", origin.get()),
                ),
                spatial_unit: mapping.spatial_unit_name.into(),
                time_unit: mapping.time_unit_name.into(),
                canonical_spatial_unit: canonical_spatial_unit.into(),
                canonical_time_unit: state.definition.content().canonical_time_unit.into(),
            })
        })
        .collect()
}
