use std::sync::{Arc, Mutex};

use usf::runtime::{
    ComputedFieldSample, FieldEntrySnapshot, FieldSnapshot, InspectableValue, ObservationContext,
    PhenomenonSnapshot, RuntimeCommand, RuntimeError, UniverseDefinition, UniverseSnapshot,
    UniverseState,
};

use crate::{
    definition,
    gravity::{GravitationalField, GravityError, GravitySettings, PointMass, PointMasses, Vec3},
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
    fn instantiate(&self, seed: u64) -> Box<dyn UniverseState> {
        Box::new(GravityState::new(seed))
    }
}

struct GravityState {
    seed: u64,
    settings: GravitySettings,
    initial_masses: Vec<PointMass>,
    phenomena: Vec<Phenomenon>,
    universe: Universe,
    update_count: u64,
    next_phenomenon_id: u64,
    step_error: Arc<Mutex<Option<GravityError>>>,
}

impl GravityState {
    fn new(seed: u64) -> Self {
        let settings = GravitySettings::default();
        let initial_masses = crate::gravity::initial_masses();
        let next_phenomenon_id = initial_masses
            .iter()
            .map(|body| body.phenomenon.get())
            .max()
            .unwrap_or(0)
            .saturating_add(1);
        let step_error = Arc::new(Mutex::new(None));
        let universe = create_universe(
            seed,
            settings,
            initial_masses.clone(),
            Arc::clone(&step_error),
        );
        Self {
            seed,
            settings,
            initial_masses,
            phenomena: initial_hierarchy(),
            universe,
            update_count: 0,
            next_phenomenon_id,
            step_error,
        }
    }

    fn restart(&mut self) {
        if let Ok(mut error) = self.step_error.lock() {
            *error = None;
        }
        self.universe = create_universe(
            self.seed,
            self.settings,
            self.initial_masses.clone(),
            Arc::clone(&self.step_error),
        );
        self.update_count = 0;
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
        let fields = vec![FieldSnapshot {
            id: "point-masses".into(),
            name: "PointMasses".into(),
            address_type: "SpatialScale".into(),
            value_type: "Vec<PointMass>".into(),
            entries,
        }];
        let phenomena = self
            .phenomena
            .iter()
            .map(phenomenon_snapshot)
            .collect();
        let address = scale_address(context);
        let field = selected_scale
            .and_then(|scale| self.point_masses(scale))
            .ok_or_else(|| format!("no PointMasses value at scale `{address}`"))
            .and_then(|masses| {
                GravitationalField::new(masses, self.settings).map_err(|error| format!("{error:?}"))
            });
        let center = probe_position(&context.location);
        let mut computed_field_samples = Vec::with_capacity(context.field_probes.len() + 1);
        computed_field_samples.push(computed_field_sample(
            &field,
            &address,
            context.location.clone(),
            center,
            None,
        ));
        computed_field_samples.extend(context.field_probes.iter().map(|probe| {
            computed_field_sample(
                &field,
                &address,
                probe.location.clone(),
                probe_position(&probe.location),
                Some(probe.id),
            )
        }));
        let status = self
            .step_error
            .lock()
            .map(|error| error.as_ref().map_or_else(|| "Ready".into(), |error| format!("Gravity step failed: {error:?}")))
            .unwrap_or_else(|_| "Gravity step status unavailable".into());

        UniverseSnapshot {
            seed: self.seed,
            update_count: self.update_count,
            status,
            scales,
            fields,
            phenomena,
            computed_field_samples,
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
            .take()
        {
            return Err(RuntimeError(format!("{error:?}")));
        }
        self.update_count += 1;
        Ok(())
    }

    fn apply(&mut self, command: RuntimeCommand) -> Result<(), RuntimeError> {
        match command {
            RuntimeCommand::SetFieldValue {
                field_id,
                address,
                value,
            } => {
                if field_id != "point-masses" {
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
                if field_id != "point-masses" || address != "0" {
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
                    name: format!("Mass {}", body.phenomenon.get()),
                    kind: "Point mass".into(),
                    parent: Some(crate::phenomena::UNIVERSE_ID),
                });
            phenomenon.parent = Some(crate::phenomena::UNIVERSE_ID);
            next_phenomena.push(phenomenon);
        }
        self.phenomena = next_phenomena;
        self.initial_masses = candidate;
    }
}

fn parse_point_masses(value: InspectableValue) -> Result<Vec<PointMass>, RuntimeError> {
    let InspectableValue::Sequence(values) = value else {
        return Err(RuntimeError("PointMasses requires a sequence of PointMass records".into()));
    };
    values.into_iter().map(parse_point_mass).collect()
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
    step_error: Arc<Mutex<Option<GravityError>>>,
) -> Universe {
    Universe::create(
        move |definition| definition::define(definition, settings, initial_masses, step_error),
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
    address: &str,
    location: Vec<f64>,
    position: Result<Vec3, GravityError>,
    probe_id: Option<u64>,
) -> ComputedFieldSample {
    let result = position
        .map_err(|error| format!("{error:?}"))
        .and_then(|position| {
            field
                .as_ref()
                .map_err(Clone::clone)?
                .sample(position)
                .map_err(|error| format!("{error:?}"))
        })
        .map(|sample| InspectableValue::Vector(sample.0.to_vec()));

    ComputedFieldSample {
        field_id: "gravity-acceleration".into(),
        source_field_id: "point-masses".into(),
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
    use super::{gravity_poc, GravityPoc};
    use crate::gravity::{GravitationalField, GravitySettings, Vec3, initial_masses};
    use usf::{
        phenomenon::PhenomenonId,
        runtime::{FieldProbe, InspectableValue, ObservationContext, RuntimeCommand, UniverseDefinition},
    };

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
        assert_eq!(snapshot.status, "Ready");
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
    }

    #[test]
    fn replacing_point_masses_updates_hierarchy_and_reset_inputs() {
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
                field_id: "point-masses".into(),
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
        assert_eq!(state.observe(&context).phenomena.len(), 4);

        state
            .apply(RuntimeCommand::SetFieldValue {
                field_id: "point-masses".into(),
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
    fn runtime_duplicate_allocates_fresh_identity_and_persists_through_reset() {
        let mut state = gravity_poc().instantiate(73);
        let context = ObservationContext {
            scale: Some("0".into()),
            ..ObservationContext::default()
        };
        state
            .apply(RuntimeCommand::DuplicateSequenceItem {
                field_id: "point-masses".into(),
                address: "0".into(),
                path: vec![0],
            })
            .unwrap();
        let added = state.observe(&context);
        let ids: Vec<_> = added.phenomena.iter().map(|item| item.id.get()).collect();
        assert_eq!(added.phenomena.len(), 4);
        assert_eq!(ids, vec![0, 1, 2, 3]);

        state.reset();
        assert_eq!(state.observe(&context).phenomena, added.phenomena);
    }
}
