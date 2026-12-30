//! Runtime trajectory observations for the POC.
//!
//! Recorded history, short model predictions, and ideal orbital geometry are
//! distinct observations. This module builds their runtime-API projection from
//! POC state; it does not own or advance authoritative physical state.

use std::collections::{BTreeMap, VecDeque};

use usf_core::phenomenon::PhenomenonId;
use usf_core::runtime::{TrajectoryKind, TrajectoryPoint, TrajectorySnapshot};

use crate::{
    orbit::{
        OrbitalCoordinator,
        model_selection::{self, ActiveModel},
    },
    usf_content::{
        fields::mass::MassContribution, gravity_model::GravitySettings,
        kernels::gravity::synchronize_mass_procedure_kinematics,
        phenomena::point_mass::PointMassBody, semantic_states::orbit::OrbitalSemanticStateInstance,
    },
};

pub(super) const MAX_HISTORY_FRAMES: usize = 512;

const PREDICTION_STEPS: u32 = 64;
const ORBIT_GEOMETRY_SEGMENTS: u32 = 96;

pub(super) struct Frame {
    pub(super) simulation_time: f64,
    pub(super) segment_id: u64,
    pub(super) model: &'static str,
    pub(super) masses: Vec<PointMassBody>,
}

pub(super) fn snapshots(
    history: &VecDeque<Frame>,
    scale: String,
    current: &[PointMassBody],
    current_procedures: &[MassContribution],
    settings: GravitySettings,
    semantic: &OrbitalCoordinator,
    semantic_state: &OrbitalSemanticStateInstance,
    gravity_baseline_acceleration: crate::math::Vec3,
    allow_model_prediction: bool,
) -> Vec<TrajectorySnapshot> {
    let mut output = history_snapshots(history, &scale);
    if allow_model_prediction {
        output.extend(prediction_snapshots(
            &scale,
            current,
            current_procedures,
            settings,
            semantic,
            semantic_state,
            gravity_baseline_acceleration,
        ));
        output.extend(ideal_orbit_snapshots(
            &scale,
            current,
            settings,
            semantic,
            semantic_state,
        ));
    }
    output
}

fn history_snapshots(history: &VecDeque<Frame>, scale: &str) -> Vec<TrajectorySnapshot> {
    let mut paths: BTreeMap<(PhenomenonId, u64, &'static str), Vec<TrajectoryPoint>> =
        BTreeMap::new();
    for frame in history {
        for mass in &frame.masses {
            paths
                .entry((mass.id(), frame.segment_id, frame.model))
                .or_default()
                .push(TrajectoryPoint {
                    simulation_time: frame.simulation_time,
                    position: mass.state().position.0.to_vec(),
                });
        }
    }
    paths
        .into_iter()
        .map(
            |((phenomenon_id, segment_id, model), points)| TrajectorySnapshot {
                phenomenon_id,
                scale: scale.into(),
                segment_id,
                model: model.into(),
                kind: TrajectoryKind::History,
                points,
            },
        )
        .collect()
}

fn prediction_snapshots(
    scale: &str,
    current: &[PointMassBody],
    current_procedures: &[MassContribution],
    settings: GravitySettings,
    semantic: &OrbitalCoordinator,
    semantic_state: &OrbitalSemanticStateInstance,
    gravity_baseline_acceleration: crate::math::Vec3,
) -> Vec<TrajectorySnapshot> {
    let mut simulation = semantic.clone();
    let mut prediction_semantic_state = semantic_state.clone();
    let prediction_model = simulation.active_model();
    let prediction_segment = simulation.provenance.segment_id;
    let can_enter_kepler = model_selection::has_isolated_two_body_sources(current, current);
    let mut prediction_state = current.to_vec();
    let mut prediction_procedures = current_procedures.to_vec();
    let mut future = prediction_state
        .iter()
        .map(|body| (body.id(), Vec::with_capacity(PREDICTION_STEPS as usize)))
        .collect::<Vec<_>>();
    let source_field =
        usf_core::field::FieldId::new(crate::usf_content::fields::mass::MassField::DEFINITION_ID);

    for step in 1..=PREDICTION_STEPS {
        let next = if simulation.active_model() == ActiveModel::SoftenedNBody && !can_enter_kepler {
            // With a source set that cannot form an isolated pair, orbital
            // classification cannot change the active model. Keep the same
            // POC gravity Kernel path and skip coordinator work per preview
            // step.
            crate::orbit::evolution::advance_n_body(
                simulation.n_body_kernel(),
                simulation.gravity_field_kernel(),
                &prediction_state,
                &prediction_procedures,
                settings,
                gravity_baseline_acceleration,
            )
        } else {
            simulation.advance_prediction(
                &mut prediction_semantic_state,
                &prediction_state,
                &source_field,
                &prediction_state,
                &prediction_procedures,
                settings,
                gravity_baseline_acceleration,
            )
        };
        let Ok(next) = next else {
            break;
        };
        // A predicted path is valid only under the model that produced it.
        // Stop at a handoff instead of labeling N-body points as Kepler (or
        // vice versa).
        if simulation.active_model() != prediction_model
            || simulation.provenance.segment_id != prediction_segment
        {
            break;
        }
        synchronize_mass_procedure_kinematics(&mut prediction_procedures, &next);
        prediction_state = next;
        let time = semantic.provenance.simulation_time + step as f64 * settings.dt;
        for ((_, points), mass) in future.iter_mut().zip(&prediction_state) {
            points.push(TrajectoryPoint {
                simulation_time: time,
                position: mass.state().position.0.to_vec(),
            });
        }
    }

    future
        .into_iter()
        .map(|(phenomenon_id, points)| TrajectorySnapshot {
            phenomenon_id,
            scale: scale.into(),
            segment_id: semantic.provenance.segment_id,
            model: format!("short prediction from {}", prediction_model.identifier()),
            kind: TrajectoryKind::Prediction,
            points,
        })
        .collect()
}

fn ideal_orbit_snapshots(
    scale: &str,
    current: &[PointMassBody],
    settings: GravitySettings,
    semantic: &OrbitalCoordinator,
    semantic_state: &OrbitalSemanticStateInstance,
) -> Vec<TrajectorySnapshot> {
    let Some(pair) = semantic_state.subject().pair() else {
        return Vec::new();
    };
    let crate::usf_content::semantic_states::orbit::OrbitalClassification::EllipticPair {
        elements,
        barycenter,
        barycenter_velocity,
    } = semantic_state.state()
    else {
        return Vec::new();
    };
    let Some(total_mass) = current
        .iter()
        .try_fold(0.0, |sum, body| body.state().mass().map(|mass| sum + mass))
    else {
        return Vec::new();
    };
    let mu = settings.gravitational_constant * total_mass;
    let period = std::f64::consts::TAU * (elements.semi_major_axis.powi(3) / mu).sqrt();
    if !period.is_finite() || period <= 0.0 {
        return Vec::new();
    }

    let mut paths = Vec::new();
    for index in 0..=ORBIT_GEOMETRY_SEGMENTS {
        let time = period * index as f64 / ORBIT_GEOMETRY_SEGMENTS as f64;
        let Ok(state) = semantic.kepler_kernel().pair_state_at(
            pair,
            current,
            *elements,
            *barycenter,
            *barycenter_velocity,
            settings.gravitational_constant,
            time,
        ) else {
            continue;
        };
        for body in state {
            let existing = paths
                .iter_mut()
                .find(|path: &&mut TrajectorySnapshot| path.phenomenon_id == body.id());
            if let Some(path) = existing {
                path.points.push(TrajectoryPoint {
                    simulation_time: time,
                    position: body.state().position.0.to_vec(),
                });
            } else {
                paths.push(TrajectorySnapshot {
                    phenomenon_id: body.id(),
                    scale: scale.into(),
                    segment_id: semantic.provenance.segment_id,
                    model: "one-period ideal Kepler geometry".into(),
                    kind: TrajectoryKind::Geometry,
                    points: vec![TrajectoryPoint {
                        simulation_time: time,
                        position: body.state().position.0.to_vec(),
                    }],
                });
            }
        }
    }
    paths
}
