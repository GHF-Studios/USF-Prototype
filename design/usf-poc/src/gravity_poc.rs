use std::{
    collections::{BTreeMap, VecDeque},
    sync::{Arc, Mutex},
};

use usf_runtime_api::{
    ComputedFieldSample, InspectableValue, ObservationContext, PhenomenonPropertySnapshot,
    PhenomenonPropertyValue, PhenomenonSnapshot, RuntimeCommand, RuntimeCommandOutcome,
    RuntimeError, SemanticStateSnapshot, TrajectoryKind, TrajectoryPoint, TrajectorySnapshot,
    UniverseDefinition, UniverseSnapshot, UniverseState,
};

use crate::orbital::{orbital_semantic_state_value, OrbitalCoordinator};
use crate::{
    definition,
    gravity::{
        sample_unsoftened_field, GravitationalField, GravityError, GravitySettings, PointMass, Vec3,
    },
    orbit::OrbitalElements,
    phenomena::{MASS_A_ID, MASS_B_ID, POINT_MASS_TYPE_ID, UNIVERSE_ID},
    runtime::{SpatialScale, Universe, UniverseSeed},
};

/// The two-body gravity UniverseDefinition shipped by this POC.
#[derive(Clone, Copy, Debug, Default)]
pub struct GravityPoc;

/// Selects the statically linked gravity POC content through the Core contract.
pub const fn gravity_poc() -> GravityPoc {
    GravityPoc
}

impl UniverseDefinition for GravityPoc {
    fn inventory(&self) -> usf::definition::DefinitionInventory {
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

fn parse_point_mass_properties(
    id: crate::phenomena::PhenomenonId,
    properties: Vec<PhenomenonPropertyValue>,
) -> Result<PointMass, RuntimeError> {
    if properties
        .iter()
        .any(|property| property.id == "phenomenon")
    {
        return Err(RuntimeError(
            "Phenomenon identity is allocated by the POC".into(),
        ));
    }
    let mut fields: Vec<_> = properties.into_iter().map(|p| (p.id, p.value)).collect();
    fields.push(("phenomenon".into(), InspectableValue::PhenomenonRef(id)));
    parse_point_mass(InspectableValue::Record {
        type_name: "PointMass".into(),
        fields,
    })
}

fn parse_orbital_elements(value: InspectableValue) -> Result<OrbitalElements, RuntimeError> {
    let InspectableValue::Record { type_name, fields } = value else {
        return Err(RuntimeError(
            "Orbital semantic state edits require an OrbitalElements record".into(),
        ));
    };
    if type_name != "OrbitalElements" {
        return Err(RuntimeError(format!(
            "expected OrbitalElements, found `{type_name}`"
        )));
    }
    let mut values = BTreeMap::new();
    for (name, value) in fields {
        let InspectableValue::Scalar(value) = value else {
            return Err(RuntimeError(format!(
                "orbital element `{name}` must be scalar"
            )));
        };
        if values.insert(name, value).is_some() {
            return Err(RuntimeError("duplicate orbital element field".into()));
        }
    }
    let mut take = |name: &str| {
        values
            .remove(name)
            .ok_or_else(|| RuntimeError(format!("missing orbital element `{name}`")))
    };
    let elements = OrbitalElements {
        semi_major_axis: take("semi_major_axis")?,
        eccentricity: take("eccentricity")?,
        inclination: take("inclination")?,
        longitude_ascending_node: take("longitude_ascending_node")?,
        argument_periapsis: take("argument_periapsis")?,
        mean_anomaly: take("mean_anomaly")?,
    };
    if !values.is_empty() {
        return Err(RuntimeError("unknown orbital element field".into()));
    }
    elements.is_valid().then_some(elements).ok_or_else(|| {
        RuntimeError("orbital elements must be finite and define an elliptic orbit".into())
    })
}

fn parse_point_mass(value: InspectableValue) -> Result<PointMass, RuntimeError> {
    let InspectableValue::Record { type_name, fields } = value else {
        return Err(RuntimeError("each PointMass value must be a record".into()));
    };
    if type_name != "PointMass" {
        return Err(RuntimeError(format!(
            "expected a PointMass record, found `{type_name}`"
        )));
    }
    let mut phenomenon = None;
    let mut mass = None;
    let mut position = None;
    let mut velocity = None;
    for (name, value) in fields {
        match (name.as_str(), value) {
            ("phenomenon", InspectableValue::PhenomenonRef(id)) => {
                if phenomenon.replace(id).is_some() {
                    return Err(RuntimeError(
                        "duplicate PointMass field `phenomenon`".into(),
                    ));
                }
            }
            ("mass", InspectableValue::Scalar(value)) => {
                if mass.replace(value).is_some() {
                    return Err(RuntimeError("duplicate PointMass field `mass`".into()));
                }
            }
            ("position", InspectableValue::Vector(value)) => {
                if position.replace(value).is_some() {
                    return Err(RuntimeError("duplicate PointMass field `position`".into()));
                }
            }
            ("velocity", InspectableValue::Vector(value)) => {
                if velocity.replace(value).is_some() {
                    return Err(RuntimeError("duplicate PointMass field `velocity`".into()));
                }
            }
            ("phenomenon" | "mass" | "position" | "velocity", _) => {
                return Err(RuntimeError(format!("invalid PointMass field `{name}`")));
            }
            _ => return Err(RuntimeError(format!("unknown PointMass field `{name}`"))),
        }
    }
    let vector = |name: &str, values: Option<Vec<f64>>| -> Result<Vec3, RuntimeError> {
        let values =
            values.ok_or_else(|| RuntimeError(format!("missing PointMass field `{name}`")))?;
        let axes: [f64; 3] = values.try_into().map_err(|_| {
            RuntimeError(format!(
                "PointMass `{name}` must have exactly three coordinates"
            ))
        })?;
        if !axes.iter().all(|axis| axis.is_finite()) {
            return Err(RuntimeError(format!(
                "PointMass `{name}` coordinates must be finite"
            )));
        }
        Ok(Vec3(axes))
    };
    let mass = mass.ok_or_else(|| RuntimeError("missing PointMass field `mass`".into()))?;
    if !mass.is_finite() || mass <= 0.0 {
        return Err(RuntimeError(
            "PointMass mass must be finite and positive".into(),
        ));
    }
    Ok(PointMass {
        phenomenon: phenomenon
            .ok_or_else(|| RuntimeError("missing PointMass field `phenomenon`".into()))?,
        mass,
        position: vector("position", position)?,
        velocity: vector("velocity", velocity)?,
    })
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

fn phenomenon_snapshots(bodies: &[PointMass]) -> Vec<PhenomenonSnapshot> {
    std::iter::once(PhenomenonSnapshot {
        id: UNIVERSE_ID,
        type_id: None,
        properties: Vec::new(),
        name: "Universe".into(),
        kind: "POC grouping root".into(),
        parent_id: None,
    })
    .chain(bodies.iter().map(|body| PhenomenonSnapshot {
        id: body.phenomenon,
        type_id: Some(POINT_MASS_TYPE_ID.into()),
        properties: point_mass_properties(body),
        name: point_mass_name(body.phenomenon),
        kind: "Point mass".into(),
        parent_id: Some(UNIVERSE_ID),
    }))
    .collect()
}

fn point_mass_name(id: crate::phenomena::PhenomenonId) -> String {
    match id {
        MASS_A_ID => "Mass A".into(),
        MASS_B_ID => "Mass B".into(),
        _ => format!("Mass {}", id.get()),
    }
}

fn point_mass_properties(body: &PointMass) -> Vec<PhenomenonPropertySnapshot> {
    vec![
        PhenomenonPropertySnapshot {
            id: "mass".into(),
            value: InspectableValue::Scalar(body.mass),
        },
        PhenomenonPropertySnapshot {
            id: "position".into(),
            value: InspectableValue::Vector(body.position.0.to_vec()),
        },
        PhenomenonPropertySnapshot {
            id: "velocity".into(),
            value: InspectableValue::Vector(body.velocity.0.to_vec()),
        },
    ]
}

fn probe_position(location: &[f64]) -> Result<Vec3, GravityError> {
    if location.len() != 3 {
        return Err(GravityError::InvalidSamplePosition);
    }
    let mut position = [0.0; 3];
    for (axis, coordinate) in location.iter().copied().take(3).enumerate() {
        position[axis] = coordinate;
    }
    Ok(Vec3(position))
}

fn scale_address(context: &ObservationContext) -> String {
    context.scale.clone().unwrap_or_else(|| "0".into())
}

fn computed_field_sample(
    field: &Result<GravitationalField, String>,
    sources: Option<&[PointMass]>,
    exact_pair: bool,
    gravitational_constant: f64,
    address: &str,
    location: Vec<f64>,
    position: Result<Vec3, GravityError>,
    probe_id: Option<u64>,
) -> ComputedFieldSample {
    let result = position
        .map_err(|error| format!("{error:?}"))
        .and_then(|position| {
            if exact_pair {
                sample_unsoftened_field(
                    sources.ok_or_else(|| "no masses available".to_string())?,
                    gravitational_constant,
                    position,
                )
                .map_err(|error| format!("{error:?}"))
            } else {
                field
                    .as_ref()
                    .map_err(Clone::clone)?
                    .sample(position)
                    .map_err(|error| format!("{error:?}"))
            }
        })
        .map(|sample| InspectableValue::Vector(sample.0.to_vec()));

    ComputedFieldSample {
        field_id: definition::GRAVITY_ACCELERATION_ID.into(),
        source_field_id: Some(definition::MASS_ID.into()),
        field_name: "Gravitational acceleration".into(),
        description: "Sampled from the computed 3D gravitational interaction field using the scalar mass Field derived from PointMass Phenomena at this scale.".into(),
        address: address.into(),
        location,
        probe_id,
        result,
    }
}

#[cfg(test)]
mod tests {
    use super::{gravity_poc, GravityPoc, GravityState};
    use crate::definition;
    use crate::gravity::{initial_masses, GravitationalField, GravitySettings, PointMass, Vec3};
    use crate::phenomena::{POINT_MASS_TYPE_ID, UNIVERSE_ID};
    use usf::phenomenon::PhenomenonId;
    use usf_runtime_api::{
        FieldProbe, InspectableValue, ObservationContext, PhenomenonPropertyValue, RuntimeCommand,
        TrajectoryKind, UniverseDefinition, UniverseState,
    };

    fn duplicate_command(
        snapshot: &usf_runtime_api::UniverseSnapshot,
        index: usize,
    ) -> RuntimeCommand {
        RuntimeCommand::CreatePhenomenon {
            type_id: "point-mass".into(),
            properties: snapshot
                .phenomena
                .iter()
                .filter(|p| p.type_id.as_deref() == Some("point-mass"))
                .nth(index)
                .unwrap()
                .properties
                .iter()
                .map(|p| PhenomenonPropertyValue {
                    id: p.id.clone(),
                    value: p.value.clone(),
                })
                .collect(),
        }
    }

    #[test]
    fn exhausted_identity_space_rejects_creation_without_mutation() {
        let mut state = GravityState::new(1, definition::GravityDefinition::default());
        state.next_phenomenon_id = u64::MAX;
        let context = ObservationContext::default();
        let before = state.observe(&context);
        assert!(state
            .apply(duplicate_command(&before, 0))
            .unwrap_err()
            .0
            .contains("ID space exhausted"));
        assert_eq!(state.observe(&context), before);
        assert_eq!(state.next_phenomenon_id, u64::MAX);
    }

    #[test]
    fn failed_host_step_preserves_phenomena_semantics_time_and_history() {
        let mut state = GravityState::new(
            1,
            definition::GravityDefinition {
                settings: GravitySettings {
                    dt: 0.0,
                    ..Default::default()
                },
                ..Default::default()
            },
        );
        let context = ObservationContext::default();
        let before = state.observe(&context);
        assert!(state.step().is_err());
        let after = state.observe(&context);
        assert_eq!(after.phenomena, before.phenomena);
        assert_eq!(after.semantic_states, before.semantic_states);
        assert_eq!(after.update_count, before.update_count);
        assert_eq!(after.trajectories, before.trajectories);
    }

    #[test]
    fn radial_fallback_reason_reaches_the_snapshot_status_consumer() {
        let definition = definition::GravityDefinition {
            initial_masses: crate::gravity::radial_fall_masses(),
            ..definition::GravityDefinition::default()
        };
        let mut state = GravityState::new(73, definition);
        state.step().unwrap();

        let snapshot = state.observe(&ObservationContext::default());
        assert!(
            snapshot.status.contains("RadialDegeneracy"),
            "{}",
            snapshot.status
        );
        assert!(!snapshot.status.contains("Simulation step failed"));
        let InspectableValue::Record { fields, .. } = &snapshot.semantic_states[0].value else {
            panic!("semantic record expected");
        };
        assert_eq!(fields.len(), 5);
        assert!(!fields.iter().any(|(name, _)| name == "reason"));
    }

    #[test]
    fn failed_step_status_takes_precedence_over_classifier_diagnostics_until_reset() {
        let mut definition = definition::GravityDefinition::default();
        definition.settings.dt = 0.0;
        let mut state = GravityState::new(73, definition);
        let error = state.step().unwrap_err();
        assert!(error.0.contains("InvalidSettings"));
        assert_eq!(
            state.observe(&ObservationContext::default()).status,
            format!("Simulation step failed: {error}")
        );

        state.reset();
        let status = state.observe(&ObservationContext::default()).status;
        assert!(status.starts_with("Ready"));
        assert!(!status.contains("Simulation step failed"));
    }

    #[test]
    fn observation_separates_semantic_state_from_stored_and_computed_fields() {
        let state = gravity_poc().instantiate(73);
        let snapshot = state.observe(&ObservationContext {
            location: vec![0.0, 0.0, 0.0],
            ..ObservationContext::default()
        });

        assert!(snapshot.fields.is_empty());
        assert_eq!(snapshot.computed_field_samples.len(), 2);
        assert_eq!(
            snapshot.computed_field_samples[0].field_id,
            definition::GRAVITY_ACCELERATION_ID
        );
        assert!(snapshot.computed_field_samples[0].result.is_ok());
        assert_eq!(snapshot.semantic_states.len(), 1);
        let semantic = &snapshot.semantic_states[0];
        assert_eq!(semantic.definition_id, definition::ORBITAL_STATE_ID);
        assert!(semantic.subject_ids.is_empty());
        let InspectableValue::Record { type_name, fields } = &semantic.value else {
            panic!("semantic record expected");
        };
        assert_eq!(type_name, "OrbitalSemanticState");
        assert_eq!(
            fields
                .iter()
                .map(|(name, _)| name.as_str())
                .collect::<Vec<_>>(),
            [
                "active_model",
                "pair",
                "elements",
                "barycenter",
                "barycenter_velocity"
            ]
        );
        assert!(fields.iter().any(|(name, value)| name == "active_model"
            && value == &InspectableValue::Text("softened-n-body".into())));
        assert!(fields
            .iter()
            .any(|(name, value)| name == "pair" && value == &InspectableValue::Sequence(vec![])));
        assert!(fields.iter().any(|(name, value)| name == "elements"
            && matches!(value, InspectableValue::Record { fields, .. } if fields.is_empty())));
    }

    #[test]
    fn third_body_fallback_observation_has_no_pair_or_fabricated_elements() {
        let mut state = gravity_poc().instantiate(1);
        for _ in 0..4 {
            state.step().unwrap();
        }
        assert_eq!(
            state
                .observe(&ObservationContext::default())
                .semantic_states[0]
                .subject_ids
                .len(),
            2
        );
        state
            .apply(duplicate_command(
                &state.observe(&ObservationContext::default()),
                0,
            ))
            .unwrap();
        state.step().unwrap();

        let snapshot = state.observe(&ObservationContext::default());
        let semantic = &snapshot.semantic_states[0];
        assert!(semantic.subject_ids.is_empty());
        let InspectableValue::Record { fields, .. } = &semantic.value else {
            panic!("semantic record expected");
        };
        assert!(fields.iter().any(|(name, value)| name == "active_model"
            && value == &InspectableValue::Text("softened-n-body".into())));
        assert!(fields
            .iter()
            .any(|(name, value)| name == "pair" && value == &InspectableValue::Sequence(vec![])));
        assert!(fields.iter().any(|(name, value)| name == "elements"
            && matches!(value, InspectableValue::Record { fields, .. } if fields.is_empty())));
        assert!(snapshot
            .trajectories
            .iter()
            .all(|path| path.kind != TrajectoryKind::Geometry));
    }

    #[test]
    fn observation_evaluates_requested_probes_and_preserves_their_ids_and_locations() {
        let state = gravity_poc().instantiate(73);
        let first = FieldProbe {
            id: 41,
            location: vec![0.0, 0.0, 0.0],
        };
        let second = FieldProbe {
            id: 42,
            location: vec![2.0, 3.0, -1.0],
        };
        let duplicate_location = FieldProbe {
            id: 43,
            location: second.location.clone(),
        };
        let snapshot = state.observe(&ObservationContext {
            field_probes: vec![first.clone(), second.clone(), duplicate_location.clone()],
            ..ObservationContext::default()
        });
        let masses = initial_masses();
        let field = GravitationalField::new(&masses, GravitySettings::default()).unwrap();

        assert_eq!(snapshot.computed_field_samples.len(), 8);
        assert_eq!(snapshot.computed_field_samples[0].probe_id, None);
        for probe in [&first, &second, &duplicate_location] {
            let sample = snapshot
                .computed_field_samples
                .iter()
                .find(|sample| sample.probe_id == Some(probe.id))
                .expect("each requested probe should have a response");
            assert_eq!(sample.location, probe.location);
            let position = Vec3(probe.location.clone().try_into().unwrap());
            let expected = field.sample(position).unwrap();
            assert_eq!(
                sample.result,
                Ok(InspectableValue::Vector(expected.0.to_vec()))
            );
        }
        assert_ne!(
            snapshot.computed_field_samples[2].probe_id,
            snapshot.computed_field_samples[3].probe_id
        );
    }

    #[test]
    fn invalid_probe_is_reported_without_hiding_successful_samples() {
        let state = gravity_poc().instantiate(73);
        let snapshot = state.observe(&ObservationContext {
            field_probes: vec![
                FieldProbe {
                    id: 7,
                    location: vec![0.0, 1.0, 0.0],
                },
                FieldProbe {
                    id: 8,
                    location: vec![f64::NAN, 1.0, 0.0],
                },
            ],
            ..ObservationContext::default()
        });

        let successful = snapshot
            .computed_field_samples
            .iter()
            .find(|sample| sample.probe_id == Some(7))
            .expect("valid probe should have a response");
        assert!(matches!(successful.result, Ok(InspectableValue::Vector(_))));
        let failed = snapshot
            .computed_field_samples
            .iter()
            .find(|sample| sample.probe_id == Some(8))
            .expect("invalid probe should also have a response");
        assert_eq!(failed.result, Err("InvalidSamplePosition".into()));
        assert!(snapshot.status.starts_with("Ready"));
        assert!(!snapshot.status.contains("Simulation step failed"));
    }

    #[test]
    fn unavailable_scale_returns_an_error_for_each_requested_probe() {
        let state = gravity_poc().instantiate(73);
        let snapshot = state.observe(&ObservationContext {
            scale: Some("not-a-scale".into()),
            field_probes: vec![FieldProbe {
                id: 21,
                location: vec![1.0, 2.0, 3.0],
            }],
            ..ObservationContext::default()
        });

        assert_eq!(snapshot.computed_field_samples.len(), 4);
        assert_eq!(snapshot.computed_field_samples[0].probe_id, None);
        assert_eq!(snapshot.computed_field_samples[1].probe_id, Some(21));
        assert_eq!(snapshot.computed_field_samples[1].location, [1.0, 2.0, 3.0]);
        assert!(snapshot
            .computed_field_samples
            .iter()
            .all(|sample| sample.result.is_err()));
    }

    #[test]
    fn malformed_probe_dimensions_are_errors_and_keep_the_requested_location() {
        let state = gravity_poc().instantiate(73);
        let short = FieldProbe {
            id: 31,
            location: vec![1.0, 2.0],
        };
        let long = FieldProbe {
            id: 32,
            location: vec![1.0, 2.0, 3.0, 4.0],
        };
        let snapshot = state.observe(&ObservationContext {
            field_probes: vec![short.clone(), long.clone()],
            ..ObservationContext::default()
        });

        for requested in [&short, &long] {
            let sample = snapshot
                .computed_field_samples
                .iter()
                .find(|sample| sample.probe_id == Some(requested.id))
                .expect("each malformed request should still receive a response");
            assert_eq!(sample.location, requested.location);
            assert_eq!(sample.result, Err("InvalidSamplePosition".into()));
        }
    }

    #[test]
    fn malformed_center_dimensions_are_reported_consistently_with_probes() {
        let state = gravity_poc().instantiate(73);
        let snapshot = state.observe(&ObservationContext {
            location: vec![1.0, 2.0],
            ..ObservationContext::default()
        });
        let center = snapshot
            .computed_field_samples
            .iter()
            .find(|sample| sample.probe_id.is_none())
            .expect("the ordinary center sample is always present");
        assert_eq!(center.location, [1.0, 2.0]);
        assert_eq!(center.result, Err("InvalidSamplePosition".into()));
    }

    #[test]
    fn gravity_definition_exposes_runtime_content_only_through_core_snapshot() {
        let definition: GravityPoc = gravity_poc();
        let mut state = definition.instantiate(73);
        let context = ObservationContext {
            scale: Some("0".into()),
            location: vec![0.0, 0.0, 0.0],
            ..ObservationContext::default()
        };
        let before = state.observe(&context);

        assert_eq!(before.seed, 73);
        assert_eq!(before.scales.len(), 36);
        assert!(before.fields.is_empty());
        assert_eq!(before.semantic_states.len(), 1);
        assert_eq!(before.phenomena.len(), 3);
        assert_eq!(before.computed_field_samples.len(), 2);
        assert_eq!(before.phenomena[1].properties.len(), 3);

        state.step().unwrap();
        let after = state.observe(&context);
        assert_eq!(after.update_count, 1);
        assert_ne!(after.phenomena, before.phenomena);

        state.reset();
        let reset = state.observe(&context);
        assert_eq!(reset.update_count, 0);
        assert_eq!(reset.phenomena, before.phenomena);
        assert!(reset
            .trajectories
            .iter()
            .all(|path| path.kind != TrajectoryKind::History));
    }

    #[test]
    fn phenomenon_hierarchy_is_projected_from_authoritative_point_mass_state() {
        let mut state = GravityState::new(1, definition::GravityDefinition::default());
        let initial_ids: Vec<_> = state
            .point_masses(definition::POINT_MASS_SCALE)
            .unwrap()
            .iter()
            .map(|body| body.phenomenon)
            .collect();
        let initial = state.observe(&ObservationContext::default());
        assert_eq!(initial.phenomena.len(), initial_ids.len() + 1);
        assert_eq!(initial.phenomena[0].id, UNIVERSE_ID);
        assert!(initial.phenomena[1..]
            .iter()
            .zip(&initial_ids)
            .all(|(item, id)| item.id == *id
                && item.type_id.as_deref() == Some(POINT_MASS_TYPE_ID)
                && item.parent_id == Some(UNIVERSE_ID)));

        let mut candidate = state
            .point_masses(definition::POINT_MASS_SCALE)
            .unwrap()
            .to_vec();
        candidate.push(PointMass {
            phenomenon: crate::phenomena::PhenomenonId::new(3),
            mass: 1.0,
            position: Vec3([0.0, 3.0, 0.0]),
            velocity: Vec3([0.0; 3]),
        });
        state.validate_and_replace(candidate).unwrap();
        let after = state.observe(&ObservationContext::default());
        assert_eq!(after.phenomena.len(), initial.phenomena.len() + 1);
        assert_eq!(after.phenomena.last().unwrap().id.get(), 3);

        let candidate: Vec<_> = state
            .point_masses(definition::POINT_MASS_SCALE)
            .unwrap()
            .iter()
            .copied()
            .filter(|body| body.phenomenon.get() != 3)
            .collect();
        state.validate_and_replace(candidate).unwrap();
        assert_eq!(
            state.observe(&ObservationContext::default()).phenomena,
            initial.phenomena
        );
    }

    #[test]
    fn stable_binary_enters_orbit_mode_and_exposes_distinct_world_space_paths() {
        let mut state = gravity_poc().instantiate(1);
        for _ in 0..4 {
            state.step().unwrap();
        }
        let snapshot = state.observe(&ObservationContext::default());
        let semantics = snapshot
            .semantic_states
            .iter()
            .find(|state| state.definition_id == definition::ORBITAL_STATE_ID)
            .unwrap();
        let InspectableValue::Record { fields, .. } = &semantics.value else {
            panic!("semantic record expected");
        };
        assert!(fields.iter().any(|(name, value)| name == "active_model"
            && value == &InspectableValue::Text("kepler-two-body".into())));
        assert!(fields.iter().any(|(name, value)| name == "barycenter"
            && matches!(value, InspectableValue::Vector(position) if position.len() == 3)));
        assert_eq!(
            semantics.subject_ids,
            vec![PhenomenonId::new(1), PhenomenonId::new(2)]
        );
        assert!(snapshot
            .trajectories
            .iter()
            .any(|path| path.kind == TrajectoryKind::History));
        assert!(snapshot
            .trajectories
            .iter()
            .any(|path| path.kind == TrajectoryKind::Prediction));
        assert_eq!(
            snapshot
                .trajectories
                .iter()
                .filter(|path| path.kind == TrajectoryKind::Geometry)
                .count(),
            2
        );
        assert!(snapshot
            .trajectories
            .iter()
            .any(|path| path.kind == TrajectoryKind::History
                && path.segment_id == 0
                && path.model == "softened-n-body"));
        assert!(snapshot
            .trajectories
            .iter()
            .any(|path| path.kind == TrajectoryKind::History
                && path.segment_id == 1
                && path.model == "kepler-two-body"));

        let InspectableValue::Vector(position) = &snapshot.phenomena[1]
            .properties
            .iter()
            .find(|p| p.id == "position")
            .unwrap()
            .value
        else {
            panic!()
        };
        let exact_sample = state.observe(&ObservationContext {
            field_probes: vec![FieldProbe {
                id: 99,
                location: position.clone(),
            }],
            ..ObservationContext::default()
        });
        assert_eq!(
            exact_sample
                .computed_field_samples
                .iter()
                .find(|sample| sample.probe_id == Some(99))
                .unwrap()
                .result,
            Err("SingularUnsoftenedSample".into())
        );
    }

    #[test]
    fn live_element_edit_updates_physical_state_and_failed_edit_is_atomic() {
        let mut state = gravity_poc().instantiate(1);
        for _ in 0..4 {
            state.step().unwrap();
        }
        let before = state.observe(&ObservationContext::default());
        let probe_context = ObservationContext {
            field_probes: vec![FieldProbe {
                id: 77,
                location: vec![0.0, 4.0, 0.0],
            }],
            ..ObservationContext::default()
        };
        let before_field = state
            .observe(&probe_context)
            .computed_field_samples
            .into_iter()
            .find(|sample| sample.probe_id == Some(77))
            .unwrap();
        let initial_phenomena = &before.phenomena;
        let semantic_state = before
            .semantic_states
            .iter()
            .find(|state| state.definition_id == definition::ORBITAL_STATE_ID)
            .unwrap();
        let InspectableValue::Record {
            fields: semantic_fields,
            ..
        } = &semantic_state.value
        else {
            panic!()
        };
        let InspectableValue::Record {
            fields: element_fields,
            ..
        } = semantic_fields
            .iter()
            .find(|(name, _)| name == "elements")
            .unwrap()
            .1
            .clone()
        else {
            panic!()
        };
        let mut changed = element_fields.clone();
        for (name, value) in &mut changed {
            if name == "semi_major_axis" {
                *value = InspectableValue::Scalar(3.0);
            }
        }
        let value = InspectableValue::Record {
            type_name: "OrbitalElements".into(),
            fields: changed,
        };
        state
            .apply(RuntimeCommand::SetSemanticStateValue {
                semantic_state_id: definition::ORBITAL_STATE_ID.into(),
                subject_ids: before.semantic_states[0].subject_ids.clone(),
                value: value.clone(),
            })
            .unwrap();
        let after = state.observe(&ObservationContext::default());
        assert_ne!(&after.phenomena, initial_phenomena);
        let after_field = state
            .observe(&probe_context)
            .computed_field_samples
            .into_iter()
            .find(|sample| sample.probe_id == Some(77));
        assert_ne!(after_field.unwrap().result, before_field.result);
        assert!(after
            .trajectories
            .iter()
            .any(|path| { path.kind == TrajectoryKind::History && path.segment_id == 2 }));

        let stable = after.clone();
        assert!(state
            .apply(RuntimeCommand::SetSemanticStateValue {
                semantic_state_id: definition::ORBITAL_STATE_ID.into(),
                subject_ids: vec![crate::phenomena::MASS_A_ID],
                value: value.clone(),
            })
            .is_err());
        assert!(state
            .apply(RuntimeCommand::SetFieldValue {
                field_id: definition::ORBITAL_STATE_ID.into(),
                address: "0".into(),
                value: value.clone(),
            })
            .is_err());
        assert_eq!(state.observe(&ObservationContext::default()), stable);

        let invalid = InspectableValue::Record {
            type_name: "OrbitalElements".into(),
            fields: vec![
                ("semi_major_axis".into(), InspectableValue::Scalar(-1.0)),
                ("eccentricity".into(), InspectableValue::Scalar(0.0)),
                ("inclination".into(), InspectableValue::Scalar(0.0)),
                (
                    "longitude_ascending_node".into(),
                    InspectableValue::Scalar(0.0),
                ),
                ("argument_periapsis".into(), InspectableValue::Scalar(0.0)),
                ("mean_anomaly".into(), InspectableValue::Scalar(0.0)),
            ],
        };
        assert!(state
            .apply(RuntimeCommand::SetSemanticStateValue {
                semantic_state_id: definition::ORBITAL_STATE_ID.into(),
                subject_ids: stable.semantic_states[0].subject_ids.clone(),
                value: invalid,
            })
            .is_err());
        assert_eq!(state.observe(&ObservationContext::default()), stable);
    }
}
