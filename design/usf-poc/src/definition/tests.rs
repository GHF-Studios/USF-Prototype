use super::define;
use crate::{
    gravity::{GravitySettings, PointMass, PointMasses, Vec3, initial_masses, step_masses},
    phenomena::{MASS_A_ID, MASS_B_ID},
    runtime::{SpatialScale, Universe, UniverseSeed},
};
use usf::field::{Field, FieldKey};

fn equal_masses() -> Vec<PointMass> {
    initial_masses()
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
                std::sync::Arc::new(std::sync::Mutex::new(crate::orbital::OrbitalSemantics::new())),
            )
        },
        UniverseSeed(42),
    );
    let scale_zero = SpatialScale::new(0);
    let scale_one = SpatialScale::new(1);
    let scale_thirty_five = SpatialScale::new(35);
    let initial = universe
        .field::<PointMasses>()
        .read(&scale_zero)
        .unwrap()
        .clone();

    assert_eq!(initial, equal_masses());
    assert_eq!(universe.field::<PointMasses>().read(&scale_one), None);
    assert_eq!(
        universe.field::<PointMasses>().read(&scale_thirty_five),
        None
    );

    let expected = step_masses(&initial, GravitySettings::default()).unwrap();
    universe.update();

    let after = universe.field::<PointMasses>().read(&scale_zero).unwrap();
    assert_eq!(after, &expected);
    assert_eq!(universe.field::<PointMasses>().read(&scale_one), None);
    assert_eq!(
        universe.field::<PointMasses>().read(&scale_thirty_five),
        None
    );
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
                std::sync::Arc::new(std::sync::Mutex::new(crate::orbital::OrbitalSemantics::new())),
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
    let point_masses = universe.field::<PointMasses>().read(&scale).unwrap();
    assert_eq!(point_masses.len(), 2);
    assert_ne!(point_masses, &equal_masses());
}
