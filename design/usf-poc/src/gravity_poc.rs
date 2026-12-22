use std::{
    collections::{BTreeMap, VecDeque},
    sync::{Arc, Mutex},
};

use usf_runtime_api::{
    ComputedFieldSample, InspectableValue, ObservationContext, PhenomenonPropertyValue,
    RuntimeCommand, RuntimeCommandOutcome, RuntimeError, SemanticStateSnapshot, TrajectoryKind,
    TrajectoryPoint, TrajectorySnapshot, UniverseDefinition, UniverseSnapshot, UniverseState,
};

#[path = "gravity_poc_commands.rs"]
mod commands;
#[path = "gravity_poc_observation.rs"]
mod observation;

use crate::orbital::{orbital_semantic_state_value, OrbitalCoordinator};
use crate::{
    definition,
    gravity::{GravitationalField, GravitySettings, PointMass},
    runtime::{SpatialScale, Universe, UniverseSeed},
};
use commands::{parse_orbital_elements, parse_point_mass_properties};
use observation::{
    computed_field_sample, phenomenon_snapshots, point_mass_properties, probe_position,
    scale_address,
};

/// The two-body gravity UniverseDefinition shipped by this POC.
#[derive(Clone, Copy, Debug, Default)]
pub struct GravityPoc;

/// Selects the statically linked gravity POC content through the Core contract.
pub const fn gravity_poc() -> GravityPoc {
    GravityPoc
}

impl UniverseDefinition for GravityPoc {
    fn inventory(&self) -> usf_runtime_api::definition::DefinitionInventory {
        definition::GravityDefinition::default().inventory()
    }

    fn instantiate(&self, seed: u64) -> Box<dyn UniverseState> {
        Box::new(GravityState::new(
            seed,
            definition::GravityDefinition::default(),
        ))
    }
}

struct GravityState {
    seed: u64,
    settings: GravitySettings,
    definition: definition::GravityDefinition,
    universe: Universe,
    update_count: u64,
    next_phenomenon_id: u64,
    step_error: Arc<Mutex<Option<String>>>,
    orbital_coordinator: Arc<Mutex<OrbitalCoordinator>>,
    history: VecDeque<(f64, u64, String, Vec<PointMass>)>,
}

impl GravityState {
    fn new(seed: u64, definition: definition::GravityDefinition) -> Self {
        let settings = definition.settings;
        let initial_masses = definition.initial_masses.clone();
        let next_phenomenon_id = initial_masses
            .iter()
            .map(|body| body.phenomenon.get())
            .max()
            .unwrap_or(0)
            .saturating_add(1);
        let step_error = Arc::new(Mutex::new(None));
        let orbital_coordinator = Arc::new(Mutex::new(OrbitalCoordinator::new()));
        let universe = create_universe(
            seed,
            settings,
            initial_masses.clone(),
            Arc::clone(&step_error),
            Arc::clone(&orbital_coordinator),
        );
        Self {
            seed,
            settings,
            definition,
            universe,
            update_count: 0,
            next_phenomenon_id,
            step_error,
            orbital_coordinator,
            history: VecDeque::new(),
        }
    }

    fn restart(&mut self) {
        if let Ok(mut error) = self.step_error.lock() {
            *error = None;
        }
        self.orbital_coordinator = Arc::new(Mutex::new(OrbitalCoordinator::new()));
        self.universe = create_universe(
            self.seed,
            self.settings,
            self.definition.initial_masses.clone(),
            Arc::clone(&self.step_error),
            Arc::clone(&self.orbital_coordinator),
        );
        self.update_count = 0;
        self.history.clear();
    }

    fn selected_scale(context: &ObservationContext) -> Option<SpatialScale> {
        let index = match context.scale.as_deref() {
            Some(value) => value.parse::<i32>().ok()?,
            None => definition::POINT_MASS_SCALE.index(),
        };
        Some(SpatialScale::new(index))
    }

    fn point_masses(&self, scale: SpatialScale) -> Option<&[PointMass]> {
        self.universe.phenomena::<PointMass>(scale)
    }

    fn trajectory_snapshots(&self, semantic: &OrbitalCoordinator) -> Vec<TrajectorySnapshot> {
        let mut output = Vec::new();
        let mut history: BTreeMap<_, Vec<_>> = BTreeMap::new();
        for (time, segment, model, masses) in &self.history {
            for mass in masses {
                history
                    .entry((mass.phenomenon, *segment, model.clone()))
                    .or_default()
                    .push(TrajectoryPoint {
                        simulation_time: *time,
                        position: mass.position.0.to_vec(),
                    });
            }
        }
        for ((id, segment_id, model), points) in history {
            output.push(TrajectorySnapshot {
                phenomenon_id: id,
                segment_id,
                model,
                kind: TrajectoryKind::History,
                points,
            });
        }

        if let Some(current) = self.point_masses(definition::POINT_MASS_SCALE) {
            let mut simulation = semantic.clone();
            let prediction_model = simulation.model_label();
            let prediction_segment = simulation.provenance.segment_id;
            let mut prediction_state = current.to_vec();
            let mut future: BTreeMap<_, Vec<_>> = BTreeMap::new();
            for step in 1..=64 {
                let Ok(prepared) = simulation.prepare_step(&prediction_state, self.settings) else {
                    break;
                };
                // A predicted path is valid only under the model that produced
                // it. Stop at a handoff instead of labeling N-body points as
                // Kepler (or vice versa).
                if prepared.coordinator.model_label() != prediction_model
                    || prepared.coordinator.provenance.segment_id != prediction_segment
                {
                    break;
                }
                prediction_state = prepared.masses;
                simulation = prepared.coordinator;
                let time = semantic.provenance.simulation_time + step as f64 * self.settings.dt;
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
            for (id, points) in future {
                output.push(TrajectorySnapshot {
                    phenomenon_id: id,
                    segment_id: semantic.provenance.segment_id,
                    model: format!("short prediction from {prediction_model}"),
                    kind: TrajectoryKind::Prediction,
                    points,
                });
            }

            if let (Some(pair), Some(elements)) = (semantic.state.pair, semantic.state.elements) {
                let mu = self.settings.gravitational_constant
                    * current.iter().map(|body| body.mass).sum::<f64>();
                let period = std::f64::consts::TAU * (elements.semi_major_axis.powi(3) / mu).sqrt();
                if period.is_finite() && period > 0.0 {
                    for index in 0..=96 {
                        let time = period * index as f64 / 96.0;
                        if let Ok(state) = crate::orbit::pair_state_at(
                            pair,
                            current,
                            elements,
                            semantic.state.barycenter,
                            semantic.state.barycenter_velocity,
                            self.settings.gravitational_constant,
                            time,
                        ) {
                            for body in state {
                                let points = output.iter_mut().find(|path| {
                                    path.kind == TrajectoryKind::Geometry
                                        && path.phenomenon_id == body.phenomenon
                                });
                                if let Some(path) = points {
                                    path.points.push(TrajectoryPoint {
                                        simulation_time: time,
                                        position: body.position.0.to_vec(),
                                    });
                                } else {
                                    output.push(TrajectorySnapshot {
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
                    }
                }
            }
        }
        output
    }
}

impl UniverseState for GravityState {
    fn observe(&self, context: &ObservationContext) -> UniverseSnapshot {
        let scale_range = self.universe.spatial_scale_indices();
        let scales: Vec<_> = scale_range.clone().map(|scale| scale.to_string()).collect();
        let selected_scale = Self::selected_scale(context);
        let semantic = self
            .orbital_coordinator
            .lock()
            .map(|semantic| semantic.clone())
            .unwrap_or_else(|_| OrbitalCoordinator::new());
        let fields = vec![];
        let semantic_states = vec![SemanticStateSnapshot {
            definition_id: definition::ORBITAL_STATE_ID.into(),
            subject_ids: semantic
                .state
                .pair
                .map(|pair| vec![pair.first, pair.second])
                .unwrap_or_default(),
            value: orbital_semantic_state_value(&semantic.state),
        }];
        let phenomena = phenomenon_snapshots(
            self.point_masses(definition::POINT_MASS_SCALE)
                .expect("the Gravity POC installs PointMass Phenomena at Scale 0"),
        );
        let address = scale_address(context);
        let selected_masses = selected_scale.and_then(|scale| self.point_masses(scale));
        let exact_pair = selected_scale == Some(definition::POINT_MASS_SCALE)
            && semantic.state.active_model == crate::orbital::ActiveModel::KeplerTwoBody;
        let field = selected_masses
            .ok_or_else(|| format!("no PointMass Phenomena at scale `{address}`"))
            .and_then(|masses| {
                GravitationalField::new(masses, self.settings).map_err(|error| format!("{error:?}"))
            });
        let center = probe_position(&context.location);
        let mut computed_field_samples = Vec::with_capacity(context.field_probes.len() + 1);
        computed_field_samples.push(computed_field_sample(
            &field,
            selected_masses,
            exact_pair,
            self.settings.gravitational_constant,
            &address,
            context.location.clone(),
            center,
            None,
        ));
        computed_field_samples.extend(context.field_probes.iter().map(|probe| {
            computed_field_sample(
                &field,
                selected_masses,
                exact_pair,
                self.settings.gravitational_constant,
                &address,
                probe.location.clone(),
                probe_position(&probe.location),
                Some(probe.id),
            )
        }));
        let mass_field = selected_masses
            .ok_or_else(|| format!("no PointMass Phenomena at scale `{address}`"))
            .and_then(|masses| {
                crate::fields::mass::MassField::new(masses).map_err(|error| format!("{error:?}"))
            });
        for (probe_id, location) in std::iter::once((None, &context.location)).chain(
            context
                .field_probes
                .iter()
                .map(|probe| (Some(probe.id), &probe.location)),
        ) {
            use usf::field::FieldRead;
            let result = probe_position(location)
                .map_err(|error| format!("{error:?}"))
                .and_then(|position| {
                    mass_field
                        .as_ref()
                        .map_err(Clone::clone)?
                        .sample(&position)
                        .map_err(|error| format!("{error:?}"))
                })
                .and_then(|sample| sample.ok_or_else(|| "missing mass sample".into()))
                .map(InspectableValue::Scalar);
            computed_field_samples.push(ComputedFieldSample {
                field_id: definition::MASS_ID.into(),
                source_field_id: None,
                field_name: "Mass".into(),
                description:
                    "Exact scalar point-source mass from Phenomena; zero away from sources.".into(),
                address: address.clone(),
                location: location.clone(),
                probe_id,
                result,
            });
        }
        let status = self
            .step_error
            .lock()
            .map(|error| {
                error.as_ref().map_or_else(
                    || {
                        format!(
                            "Ready · {} · perturbation ratio {:.3e}",
                            semantic.diagnostics.reason, semantic.diagnostics.perturbation_ratio
                        )
                    },
                    |error| format!("Simulation step failed: {error}"),
                )
            })
            .unwrap_or_else(|_| "Gravity step status unavailable".into());

        let trajectories = self.trajectory_snapshots(&semantic);
        UniverseSnapshot {
            seed: self.seed,
            update_count: self.update_count,
            status,
            scales,
            fields,
            semantic_states,
            phenomena,
            computed_field_samples,
            trajectories,
        }
    }

    fn step(&mut self) -> Result<(), RuntimeError> {
        *self
            .step_error
            .lock()
            .map_err(|_| RuntimeError("gravity step status lock poisoned".into()))? = None;
        self.universe.update();
        if let Some(error) = self
            .step_error
            .lock()
            .map_err(|_| RuntimeError("gravity step status lock poisoned".into()))?
            .clone()
        {
            return Err(RuntimeError(error));
        }
        self.update_count += 1;
        self.record_current_state();
        Ok(())
    }

    fn apply(&mut self, command: RuntimeCommand) -> Result<RuntimeCommandOutcome, RuntimeError> {
        match command {
            RuntimeCommand::SetPhenomenonProperty {
                phenomenon_id,
                property_id,
                value,
            } => {
                self.require_point_mass(phenomenon_id)?;
                let mut candidate = self
                    .point_masses(definition::POINT_MASS_SCALE)
                    .unwrap()
                    .to_vec();
                let body = candidate
                    .iter_mut()
                    .find(|body| body.phenomenon == phenomenon_id)
                    .unwrap();
                let mut properties = point_mass_properties(body);
                let property = properties
                    .iter_mut()
                    .find(|p| p.id == property_id)
                    .ok_or_else(|| {
                        RuntimeError(format!("unknown PointMass property `{property_id}`"))
                    })?;
                property.value = value;
                *body = parse_point_mass_properties(
                    phenomenon_id,
                    properties
                        .into_iter()
                        .map(|p| PhenomenonPropertyValue {
                            id: p.id,
                            value: p.value,
                        })
                        .collect(),
                )?;
                self.validate_and_replace(candidate)?;
                Ok(RuntimeCommandOutcome::Applied)
            }
            RuntimeCommand::CreatePhenomenon {
                type_id,
                properties,
            } => {
                if type_id != crate::phenomena::POINT_MASS_TYPE_ID {
                    return Err(RuntimeError(format!("unknown Phenomenon type `{type_id}`")));
                }
                let id = crate::phenomena::PhenomenonId::new(self.next_phenomenon_id);
                let next_id = self
                    .next_phenomenon_id
                    .checked_add(1)
                    .ok_or_else(|| RuntimeError("Phenomenon ID space exhausted".into()))?;
                let body = parse_point_mass_properties(id, properties)?;
                let mut candidate = self
                    .point_masses(definition::POINT_MASS_SCALE)
                    .unwrap()
                    .to_vec();
                candidate.push(body);
                self.validate_and_replace(candidate)?;
                self.next_phenomenon_id = next_id;
                Ok(RuntimeCommandOutcome::PhenomenonCreated(id))
            }
            RuntimeCommand::RemovePhenomenon { phenomenon_id } => {
                self.require_point_mass(phenomenon_id)?;
                if crate::phenomena::is_permanent(phenomenon_id) {
                    return Err(RuntimeError(
                        "Mass A and Mass B are permanent Phenomena".into(),
                    ));
                }
                let candidate = self
                    .point_masses(definition::POINT_MASS_SCALE)
                    .unwrap()
                    .iter()
                    .copied()
                    .filter(|body| body.phenomenon != phenomenon_id)
                    .collect();
                self.validate_and_replace(candidate)?;
                Ok(RuntimeCommandOutcome::Applied)
            }
            RuntimeCommand::SetSemanticStateValue {
                semantic_state_id,
                subject_ids,
                value,
            } => {
                if semantic_state_id != definition::ORBITAL_STATE_ID {
                    return Err(RuntimeError(format!(
                        "semantic state `{semantic_state_id}` is not editable"
                    )));
                }
                let elements = parse_orbital_elements(value)?;
                let masses = self
                    .point_masses(definition::POINT_MASS_SCALE)
                    .unwrap()
                    .to_vec();
                let mut semantic = self
                    .orbital_coordinator
                    .lock()
                    .map_err(|_| RuntimeError("orbital semantic state lock poisoned".into()))?;
                let expected_subjects = semantic
                    .state
                    .pair
                    .map(|pair| vec![pair.first, pair.second])
                    .unwrap_or_default();
                if subject_ids != expected_subjects || subject_ids.is_empty() {
                    return Err(RuntimeError(
                        "orbital semantic state edit subjects do not match the active pair".into(),
                    ));
                }
                let prepared = semantic
                    .prepare_element_edit(&masses, self.settings, elements)
                    .map_err(RuntimeError)?;
                self.universe
                    .replace_phenomena::<PointMass>(prepared.masses);
                *semantic = prepared.coordinator;
                drop(semantic);
                self.record_current_state();
                Ok(RuntimeCommandOutcome::Applied)
            }
            RuntimeCommand::SetFieldValue { field_id, .. } => Err(RuntimeError(format!(
                "field `{field_id}` is not editable in this POC"
            ))),
            RuntimeCommand::DuplicateSequenceItem { .. } => Err(RuntimeError(
                "PointMass duplication requires CreatePhenomenon with copied properties".into(),
            )),
        }
    }

    fn reset(&mut self) {
        self.restart();
    }
}

impl GravityState {
    fn record_current_state(&mut self) {
        let Some(masses) = self
            .point_masses(definition::POINT_MASS_SCALE)
            .map(<[PointMass]>::to_vec)
        else {
            return;
        };
        if let Ok(semantic) = self.orbital_coordinator.lock() {
            self.history.push_back((
                semantic.provenance.simulation_time,
                semantic.provenance.segment_id,
                semantic.model_label().into(),
                masses,
            ));
            while self.history.len() > 512 {
                self.history.pop_front();
            }
        }
    }

    fn require_point_mass(&self, id: crate::phenomena::PhenomenonId) -> Result<(), RuntimeError> {
        if self
            .point_masses(definition::POINT_MASS_SCALE)
            .is_some_and(|bodies| bodies.iter().any(|body| body.phenomenon == id))
        {
            Ok(())
        } else {
            Err(RuntimeError(format!(
                "unknown PointMass Phenomenon {}",
                id.get()
            )))
        }
    }

    fn validate_and_replace(&mut self, candidate: Vec<PointMass>) -> Result<(), RuntimeError> {
        crate::gravity::step_masses(&candidate, self.settings)
            .map_err(|error| RuntimeError(format!("invalid PointMass state: {error:?}")))?;
        let mut semantic = self
            .orbital_coordinator
            .lock()
            .map_err(|_| RuntimeError("orbital semantic state lock poisoned".into()))?;
        let mut next_semantic = semantic.clone();
        let retained_orbit = next_semantic.state.active_model
            == crate::orbital::ActiveModel::KeplerTwoBody
            && candidate.len() > 2
            && next_semantic.state.pair.is_some_and(|pair| {
                candidate.iter().any(|body| body.phenomenon == pair.first)
                    && candidate.iter().any(|body| body.phenomenon == pair.second)
            });
        if retained_orbit {
            next_semantic
                .note_external_bodies_added(&candidate, self.settings.gravitational_constant);
        } else {
            next_semantic.reset_for_discontinuity("PointMass Phenomena edited");
        }
        self.universe.replace_phenomena::<PointMass>(candidate);
        *semantic = next_semantic;
        drop(semantic);
        self.record_current_state();
        Ok(())
    }
}

fn create_universe(
    seed: u64,
    settings: GravitySettings,
    initial_masses: Vec<PointMass>,
    step_error: Arc<Mutex<Option<String>>>,
    orbital_coordinator: Arc<Mutex<OrbitalCoordinator>>,
) -> Universe {
    Universe::create(
        move |definition| {
            definition::define(
                definition,
                settings,
                initial_masses,
                step_error,
                orbital_coordinator,
            )
        },
        UniverseSeed(seed),
    )
}

#[cfg(test)]
#[path = "gravity_poc_tests.rs"]
mod tests;
