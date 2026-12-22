use super::define;
use crate::{
    gravity::{initial_masses, step_masses, GravitySettings, PointMass, Vec3},
    phenomena::{MASS_A_ID, MASS_B_ID},
    runtime::{SpatialScale, Universe, UniverseSeed},
};
use usf::field::{Field, FieldKey};

fn equal_masses() -> Vec<PointMass> {
    initial_masses()
}

#[test]
fn inventory_declares_exact_content_categories_and_resolves_all_references() {
    use std::collections::BTreeSet;
    use usf_runtime_api::definition::FieldDefinitionKind;
    use usf_runtime_api::UniverseDefinition;

    let inventory = crate::gravity_poc().inventory();
    assert_eq!(
        inventory
            .phenomenon_types
            .iter()
            .map(|item| item.id.as_str())
            .collect::<Vec<_>>(),
        ["point-mass"]
    );
    assert_eq!(
        inventory
            .fields
            .iter()
            .map(|item| item.id.as_str())
            .collect::<Vec<_>>(),
        ["mass", "gravity-acceleration"]
    );
    assert_eq!(inventory.kernels.len(), 1);
    assert_eq!(inventory.kernels[0].id, "gravity-interaction");
    assert_eq!(
        inventory.phenomenon_types[0].rust_type,
        std::any::type_name::<PointMass>()
    );
    assert_eq!(
        inventory.phenomenon_types[0]
            .properties
            .iter()
            .map(|property| property.name.as_str())
            .collect::<Vec<_>>(),
        ["mass", "position", "velocity"]
    );
    assert_eq!(
        inventory.kernels[0].rust_type,
        std::any::type_name::<crate::kernels::gravity::GravityKernel>()
    );
    assert_eq!(
        inventory.fields[0].rust_type,
        std::any::type_name::<crate::fields::mass::MassField<'_>>()
    );
    assert_eq!(
        inventory.fields[1].rust_type,
        std::any::type_name::<crate::fields::gravity::GravitationalField>()
    );
    assert_eq!(
        inventory.classifiers[0].rust_type,
        std::any::type_name::<crate::orbital_classifier::OrbitalClassifier>()
    );
    assert_eq!(
        inventory.semantic_states[0].rust_type,
        std::any::type_name::<crate::orbital::OrbitalSemanticState>()
    );
    assert_eq!(
        inventory.phenomenon_types[0].properties[1].rust_type,
        std::any::type_name::<crate::gravity::Vec3>()
    );
    assert_eq!(inventory.kernels[0].input_field_ids, ["mass"]);
    assert_eq!(
        inventory.kernels[0].input_phenomenon_type_ids,
        ["point-mass"]
    );
    assert_eq!(
        inventory.kernels[0].output_field_ids,
        ["gravity-acceleration"]
    );
    assert_eq!(
        inventory
            .classifiers
            .iter()
            .map(|item| item.id.as_str())
            .collect::<Vec<_>>(),
        ["orbital-classifier"]
    );
    assert_eq!(
        inventory
            .semantic_states
            .iter()
            .map(|item| item.id.as_str())
            .collect::<Vec<_>>(),
        ["orbital-semantics"]
    );
    let all_ids: Vec<_> = inventory
        .phenomenon_types
        .iter()
        .map(|item| &item.id)
        .chain(inventory.fields.iter().map(|item| &item.id))
        .chain(inventory.kernels.iter().map(|item| &item.id))
        .chain(inventory.classifiers.iter().map(|item| &item.id))
        .chain(inventory.semantic_states.iter().map(|item| &item.id))
        .collect();
    assert_eq!(
        all_ids.iter().copied().collect::<BTreeSet<_>>().len(),
        all_ids.len(),
        "definition IDs must be unique"
    );
    let field_ids: BTreeSet<_> = inventory.fields.iter().map(|item| &item.id).collect();
    for id in inventory
        .phenomenon_types
        .iter()
        .flat_map(|item| &item.manifested_by_fields)
        .chain(
            inventory
                .fields
                .iter()
                .flat_map(|item| &item.source_field_ids),
        )
        .chain(
            inventory
                .classifiers
                .iter()
                .flat_map(|item| &item.input_field_ids),
        )
    {
        assert!(field_ids.contains(id), "dangling field reference: {id}");
    }
    let type_ids: BTreeSet<_> = inventory
        .phenomenon_types
        .iter()
        .map(|item| &item.id)
        .collect();
    for kernel in &inventory.kernels {
        for id in kernel
            .input_field_ids
            .iter()
            .chain(&kernel.output_field_ids)
        {
            assert!(field_ids.contains(id));
        }
        for id in &kernel.input_phenomenon_type_ids {
            assert!(type_ids.contains(id));
        }
    }
    for classifier in &inventory.classifiers {
        for id in &classifier.input_phenomenon_type_ids {
            assert!(type_ids.contains(id));
        }
    }
    let states: BTreeSet<_> = inventory
        .semantic_states
        .iter()
        .map(|item| &item.id)
        .collect();
    for classifier in &inventory.classifiers {
        assert!(states.contains(&classifier.output_semantic_state_id));
    }
    assert_eq!(inventory.phenomenon_types[0].manifested_by_fields, ["mass"]);
    assert_eq!(inventory.fields[0].kind, FieldDefinitionKind::Computed);
    assert!(inventory.fields[0].source_field_ids.is_empty());
    assert_eq!(inventory.fields[1].kind, FieldDefinitionKind::Computed);
    assert_eq!(inventory.fields[1].source_field_ids, ["mass"]);
    assert!(inventory.classifiers[0].input_field_ids.is_empty());
    assert_eq!(
        inventory.classifiers[0].input_phenomenon_type_ids,
        ["point-mass"]
    );
    assert_eq!(
        inventory.classifiers[0].output_semantic_state_id,
        "orbital-semantics"
    );
    assert_eq!(
        inventory.semantic_states[0].rust_type,
        "usf_poc::orbital::OrbitalSemanticState"
    );
    assert_eq!(
        inventory.semantic_states[0]
            .properties
            .iter()
            .map(|property| property.name.as_str())
            .collect::<Vec<_>>(),
        [
            "active_model",
            "pair",
            "elements",
            "barycenter",
            "barycenter_velocity"
        ]
    );
    let authored = super::GravityDefinition::default();
    let ids: std::collections::BTreeSet<_> = authored
        .initial_masses
        .iter()
        .map(|mass| mass.phenomenon)
        .collect();
    assert_eq!(ids.len(), authored.initial_masses.len());
}

#[test]
fn authored_definition_drives_initial_state_and_survives_runtime_edits_and_reset() {
    use usf_runtime_api::{ObservationContext, RuntimeCommand, UniverseDefinition};
    let definition = crate::gravity_poc();
    let inventory = definition.inventory();
    let mut state = definition.instantiate(42);
    let initial = state.observe(&ObservationContext::default());
    assert!(initial.fields.is_empty());
    assert!(inventory
        .fields
        .iter()
        .all(|field| field.kind == usf_runtime_api::definition::FieldDefinitionKind::Computed));
    assert!(initial
        .computed_field_samples
        .iter()
        .any(|sample| sample.field_id == "mass" && sample.source_field_id.is_none()));
    state
        .apply(RuntimeCommand::CreatePhenomenon {
            type_id: "point-mass".into(),
            properties: initial.phenomena[1]
                .properties
                .iter()
                .map(|p| usf_runtime_api::PhenomenonPropertyValue {
                    id: p.id.clone(),
                    value: p.value.clone(),
                })
                .collect(),
        })
        .unwrap();
    state.step().unwrap();
    assert_eq!(definition.inventory(), inventory);
    state.reset();
    let reset = state.observe(&ObservationContext::default());
    assert_eq!(reset.fields, initial.fields);
    assert_eq!(reset.phenomena, initial.phenomena);
    assert_eq!(definition.inventory(), inventory);
}

#[test]
fn gravity_moves_equal_masses_together_symmetrically() {
    let next = step_masses(&equal_masses(), GravitySettings::default()).unwrap();

    assert_eq!(next.len(), 2);
    assert!(next[0].position.0[0] > -1.0);
    assert!(next[1].position.0[0] < 1.0);
    assert!(next[0].velocity.0[0] > 0.0);
    assert!(next[1].velocity.0[0] < 0.0);
    assert!((next[0].position.0[0] + next[1].position.0[0]).abs() < 1e-12);
    assert!((next[0].velocity.0[0] + next[1].velocity.0[0]).abs() < 1e-12);
    assert!(next[0].position.0[1] < 0.0);
    assert!(next[1].position.0[1] > 0.0);
    assert!((next[0].position.0[1] + next[1].position.0[1]).abs() < 1e-12);
}

#[test]
fn softened_gravity_stays_finite_when_bodies_overlap() {
    let masses = vec![
        PointMass {
            phenomenon: MASS_A_ID,
            mass: 1.0,
            position: Vec3([0.0; 3]),
            velocity: Vec3([0.0; 3]),
        },
        PointMass {
            phenomenon: MASS_B_ID,
            mass: 1.0,
            position: Vec3([0.0; 3]),
            velocity: Vec3([0.0; 3]),
        },
    ];
    let next = step_masses(&masses, GravitySettings::default()).unwrap();

    assert!(next.iter().all(|body| {
        body.position
            .0
            .iter()
            .chain(body.velocity.0.iter())
            .all(|value| value.is_finite())
    }));
}

#[test]
fn gravity_pulls_along_all_three_axes() {
    let masses = vec![
        PointMass {
            phenomenon: MASS_A_ID,
            mass: 1.0,
            position: Vec3([0.0; 3]),
            velocity: Vec3([0.0; 3]),
        },
        PointMass {
            phenomenon: MASS_B_ID,
            mass: 1.0,
            position: Vec3([1.0, 2.0, 3.0]),
            velocity: Vec3([0.0; 3]),
        },
    ];
    let next = step_masses(&masses, GravitySettings::default()).unwrap();

    assert!(next[0].velocity.0.iter().all(|axis| *axis > 0.0));
    assert!(next[1].velocity.0.iter().all(|axis| *axis < 0.0));
}

#[test]
fn host_update_moves_bodies_only_at_scale_zero() {
    let mut universe = Universe::create(
        |definition| {
            define(
                definition,
                GravitySettings::default(),
                equal_masses(),
                std::sync::Arc::new(std::sync::Mutex::new(None)),
                std::sync::Arc::new(std::sync::Mutex::new(
                    crate::orbital::OrbitalCoordinator::new(),
                )),
            )
        },
        UniverseSeed(42),
    );
    let scale_zero = SpatialScale::new(0);
    let scale_one = SpatialScale::new(1);
    let scale_thirty_five = SpatialScale::new(35);
    let initial = universe
        .phenomena::<PointMass>(scale_zero)
        .unwrap()
        .to_vec();

    assert_eq!(initial, equal_masses());
    assert_eq!(universe.phenomena::<PointMass>(scale_one), None);
    assert_eq!(universe.phenomena::<PointMass>(scale_thirty_five), None);

    let expected = step_masses(&initial, GravitySettings::default()).unwrap();
    universe.update();

    let after = universe.phenomena::<PointMass>(scale_zero).unwrap();
    assert_eq!(after, &expected);
    assert_eq!(universe.phenomena::<PointMass>(scale_one), None);
    assert_eq!(universe.phenomena::<PointMass>(scale_thirty_five), None);
}

#[test]
fn independently_declared_fields_keep_distinct_state() {
    struct OtherMass;
    impl FieldKey for OtherMass {
        type Value = f64;
        type Address = SpatialScale;
    }

    let scale = SpatialScale::new(0);
    let mut universe = Universe::create(
        |definition| {
            define(
                definition,
                GravitySettings::default(),
                equal_masses(),
                std::sync::Arc::new(std::sync::Mutex::new(None)),
                std::sync::Arc::new(std::sync::Mutex::new(
                    crate::orbital::OrbitalCoordinator::new(),
                )),
            );
            definition.add_field(Field::<OtherMass>::default());
            definition.add_scale_system::<OtherMass>(scale..=scale, |context, mass| {
                mass.write(context.scale, 2.0);
            });
        },
        UniverseSeed(42),
    );

    universe.update();
    assert_eq!(universe.field::<OtherMass>().read(&scale), Some(&2.0));
    let point_masses = universe.phenomena::<PointMass>(scale).unwrap();
    assert_eq!(point_masses.len(), 2);
    assert_ne!(point_masses, &equal_masses());
}
