#![cfg(feature = "runtime")]
use usf::field::FieldRead;
use usf_poc::{
    fields::mass::{MassField, MassSource},
    gravity::{GravityError, GravitySettings, Vec3},
    kernels::gravity::GravityKernel,
    phenomena::{PhenomenonId, PointMass},
};
use usf_runtime_api::{
    InspectableValue, ObservationContext, PhenomenonPropertyValue, RuntimeCommand,
    RuntimeCommandOutcome, UniverseDefinition,
};

#[test]
fn exact_mass_measure_sums_coincident_sources_and_is_zero_elsewhere() {
    let sources = [
        MassSource {
            mass: 2.0,
            position: Vec3([0.0; 3]),
        },
        MassSource {
            mass: 3.0,
            position: Vec3([0.0; 3]),
        },
    ];
    let field = MassField::new(sources.to_vec()).unwrap();
    assert_eq!(field.sample(&Vec3([0.0; 3])), Ok(Some(5.0)));
    assert_eq!(field.sample(&Vec3([1.0; 3])), Ok(Some(0.0)));
    assert_eq!(
        field.sample(&Vec3([f64::NAN, 0.0, 0.0])),
        Err(GravityError::InvalidSamplePosition)
    );
}

#[test]
fn mass_field_source_contract_contains_only_mass_and_position() {
    let body = PointMass {
        phenomenon: PhenomenonId::new(1),
        mass: 4.0,
        position: Vec3([2.0, 0.0, 0.0]),
        velocity: Vec3([f64::NAN; 3]),
    };
    let source = MassSource {
        mass: body.mass,
        position: body.position,
    };
    let field = MassField::new(vec![source]).unwrap();

    assert_eq!(field.sample(&body.position), Ok(Some(4.0)));
}

#[test]
fn mass_field_rejects_invalid_contribution_values() {
    for mass in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -1.0] {
        assert!(matches!(
            MassField::new(vec![MassSource {
                mass,
                position: Vec3([0.0; 3]),
            }]),
            Err(GravityError::InvalidMassSource)
        ));
    }

    for position in [Vec3([f64::NAN, 0.0, 0.0]), Vec3([0.0, f64::INFINITY, 0.0])] {
        assert!(matches!(
            MassField::new(vec![MassSource {
                mass: 1.0,
                position,
            }]),
            Err(GravityError::InvalidMassSource)
        ));
    }

    let zero_mass = MassField::new(vec![MassSource {
        mass: 0.0,
        position: Vec3([0.0; 3]),
    }])
    .unwrap();
    assert_eq!(zero_mass.sample(&Vec3([0.0; 3])), Ok(Some(0.0)));
}
#[test]
fn typed_kernel_reads_unique_positions_from_a_non_map_field() {
    struct Scalar(std::cell::Cell<usize>);
    impl FieldRead for Scalar {
        type Address = Vec3;
        type Value = f64;
        type Error = GravityError;
        fn sample(&self, _: &Vec3) -> Result<Option<f64>, GravityError> {
            self.0.set(self.0.get() + 1);
            Ok(Some(5.0))
        }
    }
    let scalar = Scalar(std::cell::Cell::new(0));
    let output = GravityKernel::evaluate(
        &scalar,
        vec![Vec3([0.0; 3]), Vec3([0.0; 3])],
        GravitySettings {
            softening: 1.0,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(scalar.0.get(), 1);
    let value = FieldRead::sample(&output, &Vec3([1.0, 0.0, 0.0]))
        .unwrap()
        .unwrap();
    assert!((value.0[0] + 5.0 / 2.0_f64.powf(1.5)).abs() < 1e-12);
    assert_eq!(value.0[1..], [0.0, 0.0]);
}
#[test]
fn kernel_distinguishes_absent_mass_sample_from_failed_sample() {
    struct Scalar(bool);
    impl FieldRead for Scalar {
        type Address = Vec3;
        type Value = f64;
        type Error = GravityError;
        fn sample(&self, _: &Vec3) -> Result<Option<f64>, GravityError> {
            if self.0 {
                Ok(None)
            } else {
                Err(GravityError::NumericalOverflow)
            }
        }
    }
    assert!(matches!(
        GravityKernel::evaluate(
            &Scalar(true),
            vec![Vec3([0.0; 3])],
            GravitySettings::default()
        ),
        Err(GravityError::MissingMassSample)
    ));
    assert!(matches!(
        GravityKernel::evaluate(
            &Scalar(false),
            vec![Vec3([0.0; 3])],
            GravitySettings::default()
        ),
        Err(GravityError::NumericalOverflow)
    ));
}

#[test]
fn kernel_does_not_report_invalid_mass_values_as_arithmetic_overflow() {
    struct Scalar(f64);
    impl FieldRead for Scalar {
        type Address = Vec3;
        type Value = f64;
        type Error = GravityError;
        fn sample(&self, _: &Vec3) -> Result<Option<f64>, GravityError> {
            Ok(Some(self.0))
        }
    }

    for mass in [-1.0, f64::NAN, f64::INFINITY] {
        let result = GravityKernel::evaluate(
            &Scalar(mass),
            vec![Vec3([0.0; 3])],
            GravitySettings::default(),
        );
        assert_eq!(result.err(), Some(GravityError::InvalidMassSample));
    }
}
fn props() -> Vec<PhenomenonPropertyValue> {
    vec![
        PhenomenonPropertyValue {
            id: "mass".into(),
            value: InspectableValue::Scalar(2.0),
        },
        PhenomenonPropertyValue {
            id: "position".into(),
            value: InspectableValue::Vector(vec![0.0, 3.0, 0.0]),
        },
        PhenomenonPropertyValue {
            id: "velocity".into(),
            value: InspectableValue::Vector(vec![0.0; 3]),
        },
    ]
}
#[test]
fn runtime_properties_create_remove_and_reset_preserve_identity_and_atomicity() {
    let mut state = usf_poc::gravity_poc().instantiate(7);
    let context = ObservationContext {
        location: vec![-1.0, 0.0, 0.0],
        ..Default::default()
    };
    let initial = state.observe(&context);
    assert!(initial.fields.is_empty());
    let first = &initial.phenomena[1];
    assert_eq!(first.type_id.as_deref(), Some("point-mass"));
    assert_eq!(first.properties.len(), 3);
    state
        .apply(RuntimeCommand::SetPhenomenonProperty {
            phenomenon_id: first.id,
            property_id: "mass".into(),
            value: InspectableValue::Scalar(4.0),
        })
        .unwrap();
    assert_eq!(
        state
            .observe(&context)
            .computed_field_samples
            .iter()
            .find(|s| s.field_id == "mass")
            .unwrap()
            .result,
        Ok(InspectableValue::Scalar(4.0))
    );
    let stable = state.observe(&context);
    for command in [
        RuntimeCommand::SetPhenomenonProperty {
            phenomenon_id: first.id,
            property_id: "mass".into(),
            value: InspectableValue::Scalar(-1.0),
        },
        RuntimeCommand::RemovePhenomenon {
            phenomenon_id: first.id,
        },
        RuntimeCommand::CreatePhenomenon {
            type_id: "unknown".into(),
            properties: props(),
        },
    ] {
        assert!(state.apply(command).is_err());
        assert_eq!(state.observe(&context), stable);
    }
    let RuntimeCommandOutcome::PhenomenonCreated(id) = state
        .apply(RuntimeCommand::CreatePhenomenon {
            type_id: "point-mass".into(),
            properties: props(),
        })
        .unwrap()
    else {
        panic!()
    };
    assert_eq!(id.get(), 3);
    let added = state.observe(&context);
    assert_eq!(added.phenomena.len(), stable.phenomena.len() + 1);
    let created = added.phenomena.iter().find(|p| p.id == id).unwrap();
    assert_eq!(created.type_id.as_deref(), Some("point-mass"));
    for property in props() {
        assert_eq!(
            created
                .properties
                .iter()
                .find(|p| p.id == property.id)
                .unwrap()
                .value,
            property.value
        );
    }
    state
        .apply(RuntimeCommand::RemovePhenomenon { phenomenon_id: id })
        .unwrap();
    assert_eq!(state.observe(&context).phenomena, stable.phenomena);
    state.reset();
    assert_eq!(state.observe(&context).phenomena, initial.phenomena);
    assert_eq!(
        state
            .apply(RuntimeCommand::CreatePhenomenon {
                type_id: "point-mass".into(),
                properties: props()
            })
            .unwrap(),
        RuntimeCommandOutcome::PhenomenonCreated(PhenomenonId::new(4))
    );
}

#[test]
fn malformed_actor_commands_leave_state_and_next_identity_unchanged() {
    let mut state = usf_poc::gravity_poc().instantiate(7);
    let context = ObservationContext {
        location: vec![0.0, 2.0, 0.0],
        ..Default::default()
    };
    let stable = state.observe(&context);
    let mut duplicate_property = props();
    duplicate_property.push(duplicate_property[0].clone());
    let mut wrong_shape = props();
    wrong_shape[1].value = InspectableValue::Vector(vec![0.0; 2]);
    let mut overflow = props();
    overflow[1].value = InspectableValue::Vector(vec![f64::MAX; 3]);
    let mut invalid_mass = props();
    invalid_mass[0].value = InspectableValue::Scalar(f64::INFINITY);
    let mut identity = props();
    identity.push(PhenomenonPropertyValue {
        id: "phenomenon".into(),
        value: InspectableValue::PhenomenonRef(PhenomenonId::new(1)),
    });
    for properties in [
        vec![],
        duplicate_property,
        wrong_shape,
        overflow,
        invalid_mass,
        identity,
    ] {
        assert!(state
            .apply(RuntimeCommand::CreatePhenomenon {
                type_id: "point-mass".into(),
                properties
            })
            .is_err());
        assert_eq!(state.observe(&context), stable);
    }
    for command in [
        RuntimeCommand::SetPhenomenonProperty {
            phenomenon_id: PhenomenonId::new(1),
            property_id: "id".into(),
            value: InspectableValue::Scalar(3.0),
        },
        RuntimeCommand::SetPhenomenonProperty {
            phenomenon_id: PhenomenonId::new(0),
            property_id: "mass".into(),
            value: InspectableValue::Scalar(3.0),
        },
        RuntimeCommand::SetPhenomenonProperty {
            phenomenon_id: PhenomenonId::new(99),
            property_id: "mass".into(),
            value: InspectableValue::Scalar(3.0),
        },
        RuntimeCommand::RemovePhenomenon {
            phenomenon_id: PhenomenonId::new(2),
        },
        RuntimeCommand::RemovePhenomenon {
            phenomenon_id: PhenomenonId::new(99),
        },
        RuntimeCommand::SetFieldValue {
            field_id: "point-masses".into(),
            address: "0".into(),
            value: InspectableValue::Sequence(vec![]),
        },
        RuntimeCommand::DuplicateSequenceItem {
            field_id: "point-masses".into(),
            address: "0".into(),
            path: vec![0],
        },
    ] {
        assert!(state.apply(command).is_err());
        assert_eq!(state.observe(&context), stable);
    }
    assert_eq!(
        state
            .apply(RuntimeCommand::CreatePhenomenon {
                type_id: "point-mass".into(),
                properties: props()
            })
            .unwrap(),
        RuntimeCommandOutcome::PhenomenonCreated(PhenomenonId::new(3))
    );
}
#[test]
fn every_probe_has_distinct_scalar_and_vector_results_with_local_errors() {
    use usf_runtime_api::FieldProbe;
    let state = usf_poc::gravity_poc().instantiate(7);
    let probes = vec![
        FieldProbe {
            id: 11,
            location: vec![-1.0, 0.0, 0.0],
        },
        FieldProbe {
            id: 12,
            location: vec![-1.0, 0.0, 0.0],
        },
        FieldProbe {
            id: 13,
            location: vec![1.0, 2.0],
        },
    ];
    let snapshot = state.observe(&ObservationContext {
        location: vec![0.0; 3],
        field_probes: probes.clone(),
        ..Default::default()
    });
    assert_eq!(snapshot.computed_field_samples.len(), 8);
    for field in ["mass", "gravity-acceleration"] {
        for probe in &probes {
            let matching: Vec<_> = snapshot
                .computed_field_samples
                .iter()
                .filter(|s| s.field_id == field && s.probe_id == Some(probe.id))
                .collect();
            assert_eq!(matching.len(), 1);
            let sample = matching[0];
            assert_eq!(sample.location, probe.location);
            if probe.id == 13 {
                assert_eq!(sample.result, Err("InvalidSamplePosition".into()));
            } else if field == "mass" {
                assert_eq!(sample.result, Ok(InspectableValue::Scalar(1.0)));
            } else {
                assert!(matches!(sample.result, Ok(InspectableValue::Vector(_))));
            }
            assert_eq!(
                sample.source_field_id.as_deref(),
                if field == "mass" { None } else { Some("mass") }
            );
        }
    }
}
#[test]
fn mass_field_reports_overflow_and_kernel_propagates_it() {
    let sources = [
        MassSource {
            mass: f64::MAX,
            position: Vec3([0.0; 3]),
        },
        MassSource {
            mass: f64::MAX,
            position: Vec3([0.0; 3]),
        },
    ];
    let field = MassField::new(sources.to_vec()).unwrap();
    assert_eq!(
        field.sample(&Vec3([0.0; 3])),
        Err(GravityError::NumericalOverflow)
    );
    assert!(matches!(
        GravityKernel::evaluate(
            &field,
            sources.iter().map(|source| source.position),
            GravitySettings::default()
        ),
        Err(GravityError::NumericalOverflow)
    ));
}
