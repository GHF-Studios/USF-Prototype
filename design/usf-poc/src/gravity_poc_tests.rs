use super::{gravity_poc, GravityPoc, GravityState};
use crate::definition;
use crate::gravity::{initial_masses, GravityError, GravitySettings, PointMass, Vec3};
use crate::gravity_field_integration::{point_mass_gravity_field, sample_unsoftened_field};
use crate::gravity_poc_phenomenon_integration::{point_mass_phenomenon, point_mass_snapshot};
use crate::orbital::{orbital_semantic_state_value, ActiveModel, OrbitalCoordinator};
use crate::phenomena::{
    POINT_MASS_MASS_PROPERTY_ID, POINT_MASS_POSITION_PROPERTY_ID, POINT_MASS_TYPE_ID,
    POINT_MASS_VELOCITY_PROPERTY_ID, UNIVERSE_ID,
};
use crate::transition_error::OrbitalTransitionError;
use usf::{field::FieldRead, phenomenon::PhenomenonId, SemanticStateId};
use usf_runtime_api::{
    FieldProbe, InspectableValue, ObservationContext, PhenomenonPropertyValue, RuntimeCommand,
    TrajectoryKind, UniverseDefinition, UniverseState,
};

fn duplicate_command(snapshot: &usf_runtime_api::UniverseSnapshot, index: usize) -> RuntimeCommand {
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
        initial_masses: crate::gravity::radial_fall_masses()
            .into_iter()
            .map(point_mass_phenomenon)
            .collect(),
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
    assert_eq!(
        state
            .universe
            .with_resource::<definition::gravity::GravityTransitionState, _>(|transition| {
                transition.step_error
            }),
        Some(OrbitalTransitionError::Gravity(
            GravityError::InvalidSettings
        ))
    );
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
    let definition = gravity_poc();
    let inventory = definition.inventory();
    let state = definition.instantiate(73);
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
    assert_eq!(
        snapshot.computed_field_samples[0]
            .source_field_id
            .as_deref(),
        Some(definition::MASS_ID)
    );
    assert_eq!(
        snapshot.computed_field_samples[1].field_id,
        definition::MASS_ID
    );
    assert!(snapshot.computed_field_samples[0].result.is_ok());
    assert_eq!(snapshot.semantic_states.len(), 1);
    let semantic = &snapshot.semantic_states[0];
    assert_eq!(
        semantic.definition_id,
        crate::orbital::ORBITAL_STATE_DEFINITION_ID
    );
    assert_ne!(semantic.id.as_str(), semantic.definition_id);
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
        inventory.semantic_states[0]
            .properties
            .iter()
            .map(|property| property.name.as_str())
            .collect::<Vec<_>>(),
        "Semantic State inventory must describe the fields the POC actually projects"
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
    let field = point_mass_gravity_field(&masses, GravitySettings::default()).unwrap();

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
        let expected = field.sample(&position).unwrap().unwrap();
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
fn gravity_definition_exposes_runtime_content_only_through_runtime_snapshot() {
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
        .find(|state| state.definition_id == crate::orbital::ORBITAL_STATE_DEFINITION_ID)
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
        .find(|state| state.definition_id == crate::orbital::ORBITAL_STATE_DEFINITION_ID)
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
            semantic_state_id: before.semantic_states[0].id.clone(),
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
            semantic_state_id: SemanticStateId::new(crate::orbital::ORBITAL_STATE_DEFINITION_ID),
            subject_ids: stable.semantic_states[0].subject_ids.clone(),
            value: value.clone(),
        })
        .is_err());
    assert!(state
        .apply(RuntimeCommand::SetSemanticStateValue {
            semantic_state_id: before.semantic_states[0].id.clone(),
            subject_ids: vec![crate::phenomena::MASS_A_ID],
            value: value.clone(),
        })
        .is_err());
    assert!(state
        .apply(RuntimeCommand::SetFieldValue {
            field_id: crate::orbital::ORBITAL_STATE_DEFINITION_ID.into(),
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
            semantic_state_id: stable.semantic_states[0].id.clone(),
            subject_ids: stable.semantic_states[0].subject_ids.clone(),
            value: invalid,
        })
        .is_err());
    assert_eq!(state.observe(&ObservationContext::default()), stable);
}

#[test]
fn bevy_gravity_host_matches_reference_for_phenomena_semantics_and_field_samples() {
    let authored = definition::GravityDefinition::default();
    let settings = authored.settings;
    let mut reference_masses = authored
        .initial_masses
        .iter()
        .map(point_mass_snapshot)
        .collect::<Vec<_>>();
    let mut reference_coordinator = OrbitalCoordinator::new();
    let mut bevy_state = GravityState::new(73, authored);
    let probe = Vec3([0.7, -0.4, 0.3]);
    let context = ObservationContext {
        location: probe.0.to_vec(),
        ..ObservationContext::default()
    };

    for expected_update in 1..=8 {
        let prepared = reference_coordinator
            .prepare_step(&reference_masses, settings)
            .expect("the authored reference step should succeed");
        reference_masses = prepared.masses;
        reference_coordinator = prepared.coordinator;

        bevy_state
            .step()
            .expect("the Bevy host step should succeed");
        let snapshot = bevy_state.observe(&context);
        assert_eq!(snapshot.update_count, expected_update);
        let mut observed_ids: Vec<_> = snapshot
            .phenomena
            .iter()
            .filter(|phenomenon| phenomenon.type_id.as_deref() == Some(POINT_MASS_TYPE_ID))
            .map(|phenomenon| phenomenon.id)
            .collect();
        let mut expected_ids: Vec<_> = reference_masses
            .iter()
            .map(|phenomenon| phenomenon.phenomenon)
            .collect();
        observed_ids.sort_unstable();
        expected_ids.sort_unstable();
        assert_eq!(observed_ids, expected_ids);
        assert_eq!(
            snapshot.semantic_states,
            vec![usf_runtime_api::SemanticStateSnapshot {
                id: reference_coordinator.state.id().clone(),
                definition_id: crate::orbital::ORBITAL_STATE_DEFINITION_ID.into(),
                subject_ids: reference_coordinator
                    .state
                    .state()
                    .pair
                    .map(|pair| vec![pair.first, pair.second])
                    .unwrap_or_default(),
                value: orbital_semantic_state_value(&reference_coordinator.state),
            }]
        );

        for expected in &reference_masses {
            let phenomenon = snapshot
                .phenomena
                .iter()
                .find(|phenomenon| phenomenon.id == expected.phenomenon)
                .expect("the stable Phenomenon identity should remain observable");
            assert_eq!(phenomenon.type_id.as_deref(), Some(POINT_MASS_TYPE_ID));
            assert_eq!(
                phenomenon.properties,
                vec![
                    usf_runtime_api::PhenomenonPropertySnapshot {
                        id: POINT_MASS_MASS_PROPERTY_ID.into(),
                        value: InspectableValue::Scalar(expected.mass),
                    },
                    usf_runtime_api::PhenomenonPropertySnapshot {
                        id: POINT_MASS_POSITION_PROPERTY_ID.into(),
                        value: InspectableValue::Vector(expected.position.0.to_vec()),
                    },
                    usf_runtime_api::PhenomenonPropertySnapshot {
                        id: POINT_MASS_VELOCITY_PROPERTY_ID.into(),
                        value: InspectableValue::Vector(expected.velocity.0.to_vec()),
                    },
                ]
            );
        }

        let reference_acceleration =
            if reference_coordinator.state.state().active_model == ActiveModel::KeplerTwoBody {
                sample_unsoftened_field(&reference_masses, settings.gravitational_constant, probe)
                    .expect("the probe should be valid in the Kepler regime")
            } else {
                point_mass_gravity_field(&reference_masses, settings)
                    .and_then(|field| field.sample(&probe))
                    .and_then(|sample| sample.ok_or(GravityError::MissingMassSample))
                    .expect("the probe should be valid in the N-body regime")
            };
        let sampled_gravity = snapshot
            .computed_field_samples
            .iter()
            .find(|sample| {
                sample.field_id == definition::GRAVITY_ACCELERATION_ID && sample.probe_id.is_none()
            })
            .expect("the requested center sample should name the gravity Field");
        assert_eq!(
            sampled_gravity.result,
            Ok(InspectableValue::Vector(reference_acceleration.0.to_vec()))
        );
    }

    assert_eq!(
        reference_coordinator.state.state().active_model,
        ActiveModel::KeplerTwoBody
    );
}
