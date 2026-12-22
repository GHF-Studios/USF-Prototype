//! Runtime trajectory projections for the gravity POC.
//!
//! Recorded history, short model predictions, and ideal orbital geometry are
//! distinct observations. This module builds their runtime-API projection from
//! POC state; it does not own or advance authoritative physical state.

use std::collections::{BTreeMap, VecDeque};

use usf::phenomenon::PhenomenonId;
use usf_runtime_api::{TrajectoryKind, TrajectoryPoint, TrajectorySnapshot};

use usf_poc::{
    fields::relations::FieldPhenomenonRelations,
    gravity::{GravitySettings, PointMass},
    gravity_field_integration::mass_field_sources,
    orbital::{OrbitalCoordinator, OrbitalSemanticStateInstance},
};

pub(super) const MAX_HISTORY_FRAMES: usize = 512;

const PREDICTION_STEPS: u32 = 64;
const ORBIT_GEOMETRY_SEGMENTS: u32 = 96;

pub(super) struct Frame {
    pub(super) simulation_time: f64,
    pub(super) segment_id: u64,
    pub(super) model: &'static str,
    pub(super) masses: Vec<PointMass>,
}

pub(super) fn snapshots(
    history: &VecDeque<Frame>,
    current: &[PointMass],
    settings: GravitySettings,
    semantic: &OrbitalCoordinator,
    semantic_state: &OrbitalSemanticStateInstance,
    field_relations: &FieldPhenomenonRelations,
) -> Vec<TrajectorySnapshot> {
    let mut output = history_snapshots(history);
    output.extend(prediction_snapshots(
        current,
        settings,
        semantic,
        semantic_state,
        field_relations,
    ));
    output.extend(ideal_orbit_snapshots(
        current,
        settings,
        semantic,
        semantic_state,
    ));
    output
}

fn history_snapshots(history: &VecDeque<Frame>) -> Vec<TrajectorySnapshot> {
    let mut paths: BTreeMap<(PhenomenonId, u64, &'static str), Vec<TrajectoryPoint>> =
        BTreeMap::new();
    for frame in history {
        for mass in &frame.masses {
            paths
                .entry((mass.phenomenon, frame.segment_id, frame.model))
                .or_default()
                .push(TrajectoryPoint {
                    simulation_time: frame.simulation_time,
                    position: mass.position.0.to_vec(),
                });
        }
    }
    paths
        .into_iter()
        .map(
            |((phenomenon_id, segment_id, model), points)| TrajectorySnapshot {
                phenomenon_id,
                segment_id,
                model: model.into(),
                kind: TrajectoryKind::History,
                points,
            },
        )
        .collect()
}

fn prediction_snapshots(
    current: &[PointMass],
    settings: GravitySettings,
    semantic: &OrbitalCoordinator,
    semantic_state: &OrbitalSemanticStateInstance,
    field_relations: &FieldPhenomenonRelations,
) -> Vec<TrajectorySnapshot> {
    let mut simulation = semantic.clone();
    let mut prediction_semantic_state = semantic_state.clone();
    let prediction_model = simulation.model_label(&prediction_semantic_state);
    let prediction_segment = simulation.provenance.segment_id;
    let mut prediction_state = current.to_vec();
    let mut future: BTreeMap<PhenomenonId, Vec<TrajectoryPoint>> = BTreeMap::new();
    let source_field = usf::field::FieldId::new(usf_poc::fields::mass::MassField::DEFINITION_ID);

    for step in 1..=PREDICTION_STEPS {
        let sources = mass_field_sources(&prediction_state, field_relations);
        let Ok(prepared) = simulation.prepare_step(
            &prediction_semantic_state,
            &prediction_state,
            &source_field,
            &sources,
            settings,
        ) else {
            break;
        };
        // A predicted path is valid only under the model that produced it.
        // Stop at a handoff instead of labeling N-body points as Kepler (or
        // vice versa).
        if prepared.coordinator.model_label(&prepared.semantic_state) != prediction_model
            || prepared.coordinator.provenance.segment_id != prediction_segment
        {
            break;
        }
        prediction_state = prepared.masses;
        simulation = prepared.coordinator;
        prediction_semantic_state = prepared.semantic_state;
        let time = semantic.provenance.simulation_time + step as f64 * settings.dt;
        for mass in &prediction_state {
            future
                .entry(mass.phenomenon)
                .or_default()
                .push(TrajectoryPoint {
                    simulation_time: time,
                    position: mass.position.0.to_vec(),
                });
        }
    }

    future
        .into_iter()
        .map(|(phenomenon_id, points)| TrajectorySnapshot {
            phenomenon_id,
            segment_id: semantic.provenance.segment_id,
            model: format!("short prediction from {prediction_model}"),
            kind: TrajectoryKind::Prediction,
            points,
        })
        .collect()
}

fn ideal_orbit_snapshots(
    current: &[PointMass],
    settings: GravitySettings,
    semantic: &OrbitalCoordinator,
    semantic_state: &OrbitalSemanticStateInstance,
) -> Vec<TrajectorySnapshot> {
    let (Some(pair), Some(elements)) = (
        semantic_state.subject().pair(),
        semantic_state.state().elements,
    ) else {
        return Vec::new();
    };
    let mu = settings.gravitational_constant * current.iter().map(|body| body.mass).sum::<f64>();
    let period = std::f64::consts::TAU * (elements.semi_major_axis.powi(3) / mu).sqrt();
    if !period.is_finite() || period <= 0.0 {
        return Vec::new();
    }

    let mut paths = Vec::new();
    for index in 0..=ORBIT_GEOMETRY_SEGMENTS {
        let time = period * index as f64 / ORBIT_GEOMETRY_SEGMENTS as f64;
        let Ok(state) = usf_poc::orbit::pair_state_at(
            pair,
            current,
            elements,
            semantic_state.state().barycenter,
            semantic_state.state().barycenter_velocity,
            settings.gravitational_constant,
            time,
        ) else {
            continue;
        };
        for body in state {
            let existing = paths
                .iter_mut()
                .find(|path: &&mut TrajectorySnapshot| path.phenomenon_id == body.phenomenon);
            if let Some(path) = existing {
                path.points.push(TrajectoryPoint {
                    simulation_time: time,
                    position: body.position.0.to_vec(),
                });
            } else {
                paths.push(TrajectorySnapshot {
                    phenomenon_id: body.phenomenon,
                    segment_id: semantic.provenance.segment_id,
                    model: "one-period ideal Kepler geometry".into(),
                    kind: TrajectoryKind::Geometry,
                    points: vec![TrajectoryPoint {
                        simulation_time: time,
                        position: body.position.0.to_vec(),
                    }],
                });
            }
        }
    }
    paths
}
