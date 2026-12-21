use std::{collections::{BTreeMap, VecDeque}, sync::{Arc, Mutex}};

use usf::runtime::{
    ComputedFieldSample, FieldEntrySnapshot, FieldSnapshot, InspectableValue, ObservationContext,
    PhenomenonSnapshot, RuntimeCommand, RuntimeError, UniverseDefinition, UniverseSnapshot,
    UniverseState, TrajectoryKind, TrajectoryPoint, TrajectorySnapshot, SemanticStateSnapshot,
};

use crate::{
    definition,
    gravity::{GravitationalField, GravityError, GravitySettings, PointMass, PointMasses, Vec3, sample_unsoftened_field},
    orbital::{OrbitalClassifier, orbital_semantic_state_value},
    orbit::OrbitalElements,
    phenomena::{Phenomenon, initial_hierarchy},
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
        Box::new(GravityState::new(seed, definition::GravityDefinition::default()))
    }
}

struct GravityState {
    seed: u64,
    settings: GravitySettings,
    definition: definition::GravityDefinition,
    phenomena: Vec<Phenomenon>,
    universe: Universe,
    update_count: u64,
    next_phenomenon_id: u64,
    step_error: Arc<Mutex<Option<String>>>,
    orbital_classifier: Arc<Mutex<OrbitalClassifier>>,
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
        let orbital_classifier = Arc::new(Mutex::new(OrbitalClassifier::new()));
        let universe = create_universe(
            seed,
            settings,
            initial_masses.clone(),
            Arc::clone(&step_error),
            Arc::clone(&orbital_classifier),
        );
        Self {
            seed,
            settings,
            phenomena: definition.phenomena.clone(),
            definition,
            universe,
            update_count: 0,
            next_phenomenon_id,
            step_error,
            orbital_classifier,
            history: VecDeque::new(),
        }
    }

    fn restart(&mut self) {
        if let Ok(mut error) = self.step_error.lock() {
            *error = None;
        }
        self.orbital_classifier = Arc::new(Mutex::new(OrbitalClassifier::new()));
        self.universe = create_universe(
            self.seed,
            self.settings,
            self.definition.initial_masses.clone(),
            Arc::clone(&self.step_error),
            Arc::clone(&self.orbital_classifier),
        );
        self.update_count = 0;
        self.phenomena = self.definition.phenomena.clone();
        self.history.clear();
    }

    fn selected_scale(context: &ObservationContext) -> Option<SpatialScale> {
        context
            .scale
            .as_deref()
            .unwrap_or("0")
            .parse::<i32>()
            .ok()
            .map(SpatialScale::new)
    }

    fn point_masses(&self, scale: SpatialScale) -> Option<&[PointMass]> {
        self.universe
            .field::<PointMasses>()
            .read(&scale)
            .map(Vec::as_slice)
    }

    fn trajectory_snapshots(&self, semantic: &OrbitalClassifier) -> Vec<TrajectorySnapshot> {
        let mut output = Vec::new();
        let mut history: BTreeMap<_, Vec<_>> = BTreeMap::new();
        for (time, segment, model, masses) in &self.history {
            for mass in masses {
                history.entry((mass.phenomenon, *segment, model.clone())).or_default().push(TrajectoryPoint {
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

        if let Some(current) = self.point_masses(SpatialScale::new(0)) {
            let mut simulation = semantic.clone();
            let prediction_model = simulation.model_label();
            let prediction_segment = simulation.provenance.segment_id;
            let mut prediction_state = current.to_vec();
            let mut future: BTreeMap<_, Vec<_>> = BTreeMap::new();
            for step in 1..=64 {
                let Ok(next) = simulation.step(&prediction_state, self.settings) else { break; };
                // A predicted path is valid only under the model that produced
                // it. Stop at a handoff instead of labeling N-body points as
                // Kepler (or vice versa).
                if simulation.model_label() != prediction_model
                    || simulation.provenance.segment_id != prediction_segment
                {
                    break;
                }
                prediction_state = next;
                let time = semantic.provenance.simulation_time + step as f64 * self.settings.dt;
                for mass in &prediction_state {
                    future.entry(mass.phenomenon).or_default().push(TrajectoryPoint {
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
                let mu = self.settings.gravitational_constant * current.iter().map(|body| body.mass).sum::<f64>();
                let period = std::f64::consts::TAU * (elements.semi_major_axis.powi(3) / mu).sqrt();
                if period.is_finite() && period > 0.0 {
                    for index in 0..=96 {
                        let time = period * index as f64 / 96.0;
                        if let Ok(state) = crate::orbit::pair_state_at(
                            pair, current, elements, semantic.state.barycenter, semantic.state.barycenter_velocity,
                            self.settings.gravitational_constant, time,
                        ) {
                            for body in state {
                                let points = output.iter_mut().find(|path| path.kind == TrajectoryKind::Geometry && path.phenomenon_id == body.phenomenon);
                                if let Some(path) = points {
                                    path.points.push(TrajectoryPoint { simulation_time: time, position: body.position.0.to_vec() });
                                } else {
                                    output.push(TrajectorySnapshot {
                                        phenomenon_id: body.phenomenon,
                                        segment_id: semantic.provenance.segment_id,
                                        model: "one-period ideal Kepler geometry".into(),
                                        kind: TrajectoryKind::Geometry,
                                        points: vec![TrajectoryPoint { simulation_time: time, position: body.position.0.to_vec() }],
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
        let entries = scale_range
            .filter_map(|scale| {
                self.point_masses(SpatialScale::new(scale))
                    .map(|masses| FieldEntrySnapshot {
                        address: scale.to_string(),
                        value: InspectableValue::Sequence(
                            masses.iter().map(point_mass_value).collect(),
                        ),
                    })
            })
            .collect();
        let semantic = self.orbital_classifier.lock().map(|semantic| semantic.clone()).unwrap_or_else(|_| OrbitalClassifier::new());
        let fields = vec![FieldSnapshot {
            id: definition::POINT_MASSES_ID.into(),
            name: "PointMasses".into(),
            address_type: "SpatialScale".into(),
            value_type: "Vec<PointMass>".into(),
            entries,
        }];
        let semantic_states = vec![SemanticStateSnapshot {
            definition_id: definition::ORBITAL_STATE_ID.into(),
            subject_ids: semantic.state.pair.map(|pair| vec![pair.first, pair.second]).unwrap_or_default(),
            value: orbital_semantic_state_value(&semantic.state),
        }];
        let phenomena = self
            .phenomena
            .iter()
            .map(phenomenon_snapshot)
            .collect();
        let address = scale_address(context);
        let selected_masses = selected_scale.and_then(|scale| self.point_masses(scale));
        let exact_pair = selected_scale.is_some_and(|scale| scale.index() == 0)
            && semantic.state.active_model == crate::orbital::ActiveModel::KeplerTwoBody;
        let field = selected_masses
            .ok_or_else(|| format!("no PointMasses value at scale `{address}`"))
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

    fn apply(&mut self, command: RuntimeCommand) -> Result<(), RuntimeError> {
        match command {
            RuntimeCommand::SetFieldValue {
                field_id,
                address,
                value,
            } => {
                if field_id == definition::ORBITAL_STATE_ID {
                    if address != "0" { return Err(RuntimeError("Orbital semantic state is observed only at Scale 0".into())); }
                    let elements = parse_orbital_elements(value)?;
                    let masses = self.point_masses(SpatialScale::new(0))
                        .ok_or_else(|| RuntimeError("PointMasses has no value at Scale 0".into()))?.to_vec();
                    let mut candidate = self.orbital_classifier.lock()
                        .map_err(|_| RuntimeError("orbital semantic state lock poisoned".into()))?.clone();
                    let next = candidate.apply_elements(&masses, self.settings, elements).map_err(RuntimeError)?;
                    self.universe.field_mut::<PointMasses>().write(SpatialScale::new(0), next);
                    *self.orbital_classifier.lock()
                        .map_err(|_| RuntimeError("orbital semantic state lock poisoned".into()))? = candidate;
                    self.record_current_state();
                    return Ok(());
                }
                if field_id != definition::POINT_MASSES_ID {
                    return Err(RuntimeError(format!("unknown POC field `{field_id}`")));
                }
                let scale = address
                    .parse::<i32>()
                    .map(SpatialScale::new)
                    .map_err(|_| RuntimeError(format!("invalid SpatialScale address `{address}`")))?;
                if scale.index() != 0 {
                    return Err(RuntimeError(
                        "the gravity POC stores PointMasses only at Scale 0".into(),
                    ));
                }
                let candidate = parse_point_masses(value)?;
                if !candidate
                    .iter()
                    .any(|body| body.phenomenon == crate::phenomena::MASS_A_ID)
                    || !candidate
                        .iter()
                        .any(|body| body.phenomenon == crate::phenomena::MASS_B_ID)
                {
                    return Err(RuntimeError(
                        "the permanent Mass A and Mass B Phenomena must remain in PointMasses".into(),
                    ));
                }
                crate::gravity::step_masses(&candidate, self.settings)
                    .map_err(|error| RuntimeError(format!("invalid PointMasses: {error:?}")))?;
                self.replace_point_masses(candidate);
                Ok(())
            }
            RuntimeCommand::DuplicateSequenceItem {
                field_id,
                address,
                path,
            } => {
                if field_id != definition::POINT_MASSES_ID || address != "0" {
                    return Err(RuntimeError("only PointMasses at Scale 0 can be duplicated".into()));
                }
                let [index] = path.as_slice() else {
                    return Err(RuntimeError("PointMasses duplication requires one sequence index".into()));
                };
                let mut candidate = self
                    .point_masses(SpatialScale::new(0))
                    .ok_or_else(|| RuntimeError("PointMasses has no value at Scale 0".into()))?
                    .to_vec();
                let mut duplicate = candidate
                    .get(*index)
                    .cloned()
                    .ok_or_else(|| RuntimeError(format!("PointMasses item {index} does not exist")))?;
                while candidate
                    .iter()
                    .any(|body| body.phenomenon.get() == self.next_phenomenon_id)
                {
                    self.next_phenomenon_id = self
                        .next_phenomenon_id
                        .checked_add(1)
                        .ok_or_else(|| RuntimeError("Phenomenon ID space exhausted".into()))?;
                }
                let id = self.next_phenomenon_id;
                self.next_phenomenon_id = id
                    .checked_add(1)
                    .ok_or_else(|| RuntimeError("Phenomenon ID space exhausted".into()))?;
                duplicate.phenomenon = usf::phenomenon::PhenomenonId::new(id);
                candidate.push(duplicate);
                self.replace_point_masses(candidate);
                Ok(())
            }
        }
    }

    fn reset(&mut self) {
        self.restart();
    }
}

impl GravityState {
    fn record_current_state(&mut self) {
        let Some(masses) = self
            .point_masses(SpatialScale::new(0))
            .map(<[PointMass]>::to_vec)
        else {
            return;
        };
        if let Ok(semantic) = self.orbital_classifier.lock() {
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

    fn replace_point_masses(&mut self, candidate: Vec<PointMass>) {
        self.universe
            .field_mut::<PointMasses>()
            .write(SpatialScale::new(0), candidate.clone());

        let mut next_phenomena = Vec::with_capacity(candidate.len() + 1);
        if let Some(root) = self
            .phenomena
            .iter()
            .find(|phenomenon| phenomenon.id == crate::phenomena::UNIVERSE_ID)
            .cloned()
        {
            next_phenomena.push(root);
        } else {
            next_phenomena.extend(initial_hierarchy().into_iter().take(1));
        }
        for body in &candidate {
            let mut phenomenon = self
                .phenomena
                .iter()
                .find(|phenomenon| phenomenon.id == body.phenomenon)
                .cloned()
                .unwrap_or_else(|| Phenomenon {
                    id: body.phenomenon,
                    type_id: Some(crate::phenomena::POINT_MASS_TYPE_ID),
                    name: format!("Mass {}", body.phenomenon.get()),
                    kind: "Point mass".into(),
                    parent: Some(crate::phenomena::UNIVERSE_ID),
                });
            phenomenon.parent = Some(crate::phenomena::UNIVERSE_ID);
            next_phenomena.push(phenomenon);
        }
        self.phenomena = next_phenomena;
        if let Ok(mut semantic) = self.orbital_classifier.lock() {
            let retained_orbit = semantic.state.active_model == crate::orbital::ActiveModel::KeplerTwoBody
                && candidate.len() > 2
                && semantic.state.pair.is_some_and(|pair| candidate.iter().any(|body| body.phenomenon == pair.first)
                    && candidate.iter().any(|body| body.phenomenon == pair.second));
            if retained_orbit {
                semantic.note_external_bodies_added(
                    &candidate,
                    self.settings.gravitational_constant,
                );
            }
            else { semantic.reset_for_discontinuity("PointMasses edited"); }
        }
        self.record_current_state();
    }
}

fn parse_point_masses(value: InspectableValue) -> Result<Vec<PointMass>, RuntimeError> {
    let InspectableValue::Sequence(values) = value else {
        return Err(RuntimeError("PointMasses requires a sequence of PointMass records".into()));
    };
    values.into_iter().map(parse_point_mass).collect()
}

fn parse_orbital_elements(value: InspectableValue) -> Result<OrbitalElements, RuntimeError> {
    let InspectableValue::Record { type_name, fields } = value else {
        return Err(RuntimeError("Orbital semantic state edits require an OrbitalElements record".into()));
    };
    if type_name != "OrbitalElements" { return Err(RuntimeError(format!("expected OrbitalElements, found `{type_name}`"))); }
    let mut values = BTreeMap::new();
    for (name, value) in fields {
        let InspectableValue::Scalar(value) = value else { return Err(RuntimeError(format!("orbital element `{name}` must be scalar"))); };
        if values.insert(name, value).is_some() { return Err(RuntimeError("duplicate orbital element field".into())); }
    }
    let mut take = |name: &str| values.remove(name).ok_or_else(|| RuntimeError(format!("missing orbital element `{name}`")));
    let elements = OrbitalElements {
        semi_major_axis: take("semi_major_axis")?,
        eccentricity: take("eccentricity")?,
        inclination: take("inclination")?,
        longitude_ascending_node: take("longitude_ascending_node")?,
        argument_periapsis: take("argument_periapsis")?,
        mean_anomaly: take("mean_anomaly")?,
    };
    if !values.is_empty() { return Err(RuntimeError("unknown orbital element field".into())); }
    elements.is_valid().then_some(elements)
        .ok_or_else(|| RuntimeError("orbital elements must be finite and define an elliptic orbit".into()))
}

fn parse_point_mass(value: InspectableValue) -> Result<PointMass, RuntimeError> {
    let InspectableValue::Record { type_name, fields } = value else {
        return Err(RuntimeError("each PointMass value must be a record".into()));
    };
    if type_name != "PointMass" {
        return Err(RuntimeError(format!("expected a PointMass record, found `{type_name}`")));
    }
    let mut phenomenon = None;
    let mut mass = None;
    let mut position = None;
    let mut velocity = None;
    for (name, value) in fields {
        match (name.as_str(), value) {
            ("phenomenon", InspectableValue::PhenomenonRef(id)) => {
                if phenomenon.replace(id).is_some() {
                    return Err(RuntimeError("duplicate PointMass field `phenomenon`".into()));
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
        let values = values.ok_or_else(|| RuntimeError(format!("missing PointMass field `{name}`")))?;
        let axes: [f64; 3] = values.try_into().map_err(|_| {
            RuntimeError(format!("PointMass `{name}` must have exactly three coordinates"))
        })?;
        if !axes.iter().all(|axis| axis.is_finite()) {
            return Err(RuntimeError(format!("PointMass `{name}` coordinates must be finite")));
        }
        Ok(Vec3(axes))
    };
    let mass = mass.ok_or_else(|| RuntimeError("missing PointMass field `mass`".into()))?;
    if !mass.is_finite() || mass <= 0.0 {
        return Err(RuntimeError("PointMass mass must be finite and positive".into()));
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
    orbital_classifier: Arc<Mutex<OrbitalClassifier>>,
) -> Universe {
    Universe::create(
        move |definition| definition::define(definition, settings, initial_masses, step_error, orbital_classifier),
        UniverseSeed(seed),
    )
}

fn phenomenon_snapshot(phenomenon: &Phenomenon) -> PhenomenonSnapshot {
    PhenomenonSnapshot {
        id: phenomenon.id,
        name: phenomenon.name.clone(),
        kind: phenomenon.kind.clone(),
        parent_id: phenomenon.parent,
    }
}

fn point_mass_value(body: &PointMass) -> InspectableValue {
    InspectableValue::Record {
        type_name: "PointMass".into(),
        fields: vec![
            (
                "phenomenon".into(),
                InspectableValue::PhenomenonRef(body.phenomenon),
            ),
            ("mass".into(), InspectableValue::Scalar(body.mass)),
            (
                "position".into(),
                InspectableValue::Vector(body.position.0.to_vec()),
            ),
            (
                "velocity".into(),
                InspectableValue::Vector(body.velocity.0.to_vec()),
            ),
        ],
    }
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
    field: &Result<GravitationalField<'_>, String>,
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
                sample_unsoftened_field(sources.ok_or_else(|| "no masses available".to_string())?, gravitational_constant, position)
                    .map_err(|error| format!("{error:?}"))
            } else {
                field.as_ref().map_err(Clone::clone)?.sample(position).map_err(|error| format!("{error:?}"))
            }
        })
        .map(|sample| InspectableValue::Vector(sample.0.to_vec()));

    ComputedFieldSample {
        field_id: definition::GRAVITY_ACCELERATION_ID.into(),
        source_field_id: definition::POINT_MASSES_ID.into(),
        field_name: "Gravitational acceleration".into(),
        description: "Sampled from the computed 3D gravitational interaction field using the current PointMasses at this scale.".into(),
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
    use crate::gravity::{GravitationalField, GravitySettings, Vec3, initial_masses};
    use usf::{
        phenomenon::PhenomenonId,
        runtime::{
            FieldProbe, InspectableValue, ObservationContext, RuntimeCommand, TrajectoryKind,
            UniverseDefinition, UniverseState,
        },
    };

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

        assert_eq!(snapshot.fields.len(), 1);
        assert_eq!(snapshot.fields[0].id, definition::POINT_MASSES_ID);
        assert_eq!(snapshot.computed_field_samples.len(), 1);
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
        assert!(
            fields
                .iter()
                .any(|(name, value)| name == "pair" && value == &InspectableValue::Sequence(vec![]))
        );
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
            .apply(RuntimeCommand::DuplicateSequenceItem {
                field_id: definition::POINT_MASSES_ID.into(),
                address: "0".into(),
                path: vec![0],
            })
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
        assert!(
            fields
                .iter()
                .any(|(name, value)| name == "pair" && value == &InspectableValue::Sequence(vec![]))
        );
        assert!(fields.iter().any(|(name, value)| name == "elements"
            && matches!(value, InspectableValue::Record { fields, .. } if fields.is_empty())));
        assert!(
            snapshot
                .trajectories
                .iter()
                .all(|path| path.kind != TrajectoryKind::Geometry)
        );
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

        assert_eq!(snapshot.computed_field_samples.len(), 4);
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

        assert_eq!(snapshot.computed_field_samples.len(), 2);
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
        assert_eq!(before.fields.len(), 1);
        assert_eq!(before.semantic_states.len(), 1);
        assert_eq!(before.fields[0].entries.len(), 1);
        assert_eq!(before.phenomena.len(), 3);
        assert_eq!(before.computed_field_samples.len(), 1);
        assert!(matches!(
            &before.fields[0].entries[0].value,
            InspectableValue::Sequence(bodies) if bodies.len() == 2
        ));

        state.step().unwrap();
        let after = state.observe(&context);
        assert_eq!(after.update_count, 1);
        assert_ne!(after.fields, before.fields);

        state.reset();
        let reset = state.observe(&context);
        assert_eq!(reset.update_count, 0);
        assert_eq!(reset.fields, before.fields);
        assert!(reset
            .trajectories
            .iter()
            .all(|path| path.kind != TrajectoryKind::History));
    }

    #[test]
    fn stable_binary_enters_orbit_mode_and_exposes_distinct_world_space_paths() {
        let mut state = gravity_poc().instantiate(1);
        for _ in 0..4 { state.step().unwrap(); }
        let snapshot = state.observe(&ObservationContext::default());
        let semantics = snapshot.semantic_states.iter().find(|state| state.definition_id == definition::ORBITAL_STATE_ID).unwrap();
        let InspectableValue::Record { fields, .. } = &semantics.value else { panic!("semantic record expected"); };
        assert!(fields.iter().any(|(name, value)| name == "active_model" && value == &InspectableValue::Text("kepler-two-body".into())));
        assert!(fields.iter().any(|(name, value)| name == "barycenter" && matches!(value, InspectableValue::Vector(position) if position.len() == 3)));
        assert_eq!(semantics.subject_ids, vec![PhenomenonId::new(1), PhenomenonId::new(2)]);
        assert!(snapshot.trajectories.iter().any(|path| path.kind == TrajectoryKind::History));
        assert!(snapshot.trajectories.iter().any(|path| path.kind == TrajectoryKind::Prediction));
        assert_eq!(snapshot.trajectories.iter().filter(|path| path.kind == TrajectoryKind::Geometry).count(), 2);
        assert!(snapshot.trajectories.iter().any(|path| path.kind == TrajectoryKind::History && path.segment_id == 0 && path.model == "softened-n-body"));
        assert!(snapshot.trajectories.iter().any(|path| path.kind == TrajectoryKind::History && path.segment_id == 1 && path.model == "kepler-two-body"));

        let InspectableValue::Sequence(masses) = &snapshot.fields.iter().find(|field| field.id == definition::POINT_MASSES_ID).unwrap().entries[0].value else { panic!() };
        let InspectableValue::Record { fields, .. } = &masses[0] else { panic!() };
        let InspectableValue::Vector(position) = &fields.iter().find(|(name, _)| name == "position").unwrap().1 else { panic!() };
        let exact_sample = state.observe(&ObservationContext {
            field_probes: vec![FieldProbe { id: 99, location: position.clone() }],
            ..ObservationContext::default()
        });
        assert_eq!(exact_sample.computed_field_samples.iter().find(|sample| sample.probe_id == Some(99)).unwrap().result, Err("SingularUnsoftenedSample".into()));
    }

    #[test]
    fn live_element_edit_updates_physical_state_and_failed_edit_is_atomic() {
        let mut state = gravity_poc().instantiate(1);
        for _ in 0..4 { state.step().unwrap(); }
        let before = state.observe(&ObservationContext::default());
        let probe_context = ObservationContext {
            field_probes: vec![FieldProbe { id: 77, location: vec![0.0, 4.0, 0.0] }],
            ..ObservationContext::default()
        };
        let before_field = state.observe(&probe_context).computed_field_samples.into_iter().find(|sample| sample.probe_id == Some(77)).unwrap();
        let mass_field = before.fields.iter().find(|field| field.id == definition::POINT_MASSES_ID).unwrap();
        let semantic_state = before.semantic_states.iter().find(|state| state.definition_id == definition::ORBITAL_STATE_ID).unwrap();
        let InspectableValue::Record { fields: semantic_fields, .. } = &semantic_state.value else { panic!() };
        let InspectableValue::Record { fields: element_fields, .. } = semantic_fields.iter().find(|(name, _)| name == "elements").unwrap().1.clone() else { panic!() };
        let mut changed = element_fields.clone();
        for (name, value) in &mut changed {
            if name == "semi_major_axis" { *value = InspectableValue::Scalar(3.0); }
        }
        let value = InspectableValue::Record { type_name: "OrbitalElements".into(), fields: changed };
        state.apply(RuntimeCommand::SetFieldValue {
            field_id: definition::ORBITAL_STATE_ID.into(), address: "0".into(), value: value.clone(),
        }).unwrap();
        let after = state.observe(&ObservationContext::default());
        assert_ne!(after.fields.iter().find(|field| field.id == definition::POINT_MASSES_ID).unwrap(), mass_field);
        let after_field = state.observe(&probe_context).computed_field_samples.into_iter().find(|sample| sample.probe_id == Some(77));
        assert_ne!(after_field.unwrap().result, before_field.result);
        assert!(after.trajectories.iter().any(|path| {
            path.kind == TrajectoryKind::History && path.segment_id == 2
        }));

        let stable = after.clone();
        let invalid = InspectableValue::Record { type_name: "OrbitalElements".into(), fields: vec![
            ("semi_major_axis".into(), InspectableValue::Scalar(-1.0)),
            ("eccentricity".into(), InspectableValue::Scalar(0.0)),
            ("inclination".into(), InspectableValue::Scalar(0.0)),
            ("longitude_ascending_node".into(), InspectableValue::Scalar(0.0)),
            ("argument_periapsis".into(), InspectableValue::Scalar(0.0)),
            ("mean_anomaly".into(), InspectableValue::Scalar(0.0)),
        ]};
        assert!(state.apply(RuntimeCommand::SetFieldValue {
            field_id: definition::ORBITAL_STATE_ID.into(), address: "0".into(), value: invalid,
        }).is_err());
        assert_eq!(state.observe(&ObservationContext::default()), stable);
    }

    #[test]
    fn replacing_point_masses_updates_live_hierarchy_but_reset_restores_authored_scene() {
        let mut state = gravity_poc().instantiate(73);
        let context = ObservationContext {
            scale: Some("0".into()),
            ..ObservationContext::default()
        };
        let initial = state.observe(&context);
        let InspectableValue::Sequence(mut bodies) = initial.fields[0].entries[0].value.clone()
        else {
            panic!("PointMasses should be projected as a sequence");
        };
        bodies.push(InspectableValue::Record {
            type_name: "PointMass".into(),
            fields: vec![
                (
                    "phenomenon".into(),
                    InspectableValue::PhenomenonRef(PhenomenonId::new(3)),
                ),
                ("mass".into(), InspectableValue::Scalar(2.0)),
                (
                    "position".into(),
                    InspectableValue::Vector(vec![0.0, 3.0, 0.0]),
                ),
                (
                    "velocity".into(),
                    InspectableValue::Vector(vec![0.0, 0.0, 0.0]),
                ),
            ],
        });
        state
            .apply(RuntimeCommand::SetFieldValue {
                field_id: definition::POINT_MASSES_ID.into(),
                address: "0".into(),
                value: InspectableValue::Sequence(bodies),
            })
            .unwrap();
        let added = state.observe(&context);
        assert_eq!(added.phenomena.len(), 4);
        assert!(matches!(
            &added.fields[0].entries[0].value,
            InspectableValue::Sequence(bodies) if bodies.len() == 3
        ));

        state.reset();
        assert_eq!(state.observe(&context).phenomena.len(), 3);

        state
            .apply(RuntimeCommand::SetFieldValue {
                field_id: definition::POINT_MASSES_ID.into(),
                address: "0".into(),
                value: initial.fields[0].entries[0].value.clone(),
            })
            .unwrap();
        let removed = state.observe(&context);
        assert_eq!(removed.phenomena.len(), 3);

        state.reset();
        assert_eq!(state.observe(&context).phenomena.len(), 3);
    }

    #[test]
    fn runtime_duplicate_allocates_fresh_identity_but_reset_restores_authored_scene() {
        let mut state = gravity_poc().instantiate(73);
        let context = ObservationContext {
            scale: Some("0".into()),
            ..ObservationContext::default()
        };
        state
            .apply(RuntimeCommand::DuplicateSequenceItem {
                field_id: definition::POINT_MASSES_ID.into(),
                address: "0".into(),
                path: vec![0],
            })
            .unwrap();
        let added = state.observe(&context);
        let ids: Vec<_> = added.phenomena.iter().map(|item| item.id.get()).collect();
        assert_eq!(added.phenomena.len(), 4);
        assert_eq!(ids, vec![0, 1, 2, 3]);

        state.reset();
        assert_eq!(state.observe(&context).phenomena.len(), 3);
    }
}
