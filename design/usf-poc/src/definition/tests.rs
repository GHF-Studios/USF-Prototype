use super::define;
use crate::gravity::{step_masses, GravitySettings, PointMass, PointMasses, Vec3};
use usf::{
    domain::PerScale,
    field::{Field, FieldKey},
    runtime::{Universe, UniverseSeed},
    scale::SpatialScale,
};

fn equal_masses() -> [PointMass; 2] {
    [
        PointMass {
            mass: 1.0,
            position: Vec3([-1.0, 0.0, 0.0]),
            velocity: Vec3([0.0; 3]),
        },
        PointMass {
            mass: 1.0,
            position: Vec3([1.0, 0.0, 0.0]),
            velocity: Vec3([0.0; 3]),
        },
    ]
}

#[test]
fn gravity_moves_equal_masses_together_symmetrically() {
    let next = step_masses(&equal_masses(), 0.01, 1.0, 0.1);

    assert_eq!(next.len(), 2);
    assert!(next[0].position.0[0] > -1.0);
    assert!(next[1].position.0[0] < 1.0);
    assert!(next[0].velocity.0[0] > 0.0);
    assert!(next[1].velocity.0[0] < 0.0);
    assert!((next[0].position.0[0] + next[1].position.0[0]).abs() < 1e-12);
    assert!((next[0].velocity.0[0] + next[1].velocity.0[0]).abs() < 1e-12);
    assert_eq!(next[0].position.0[1..], [0.0, 0.0]);
    assert_eq!(next[1].position.0[1..], [0.0, 0.0]);
}

#[test]
fn softened_gravity_stays_finite_when_bodies_overlap() {
    let masses = [
        PointMass {
            mass: 1.0,
            position: Vec3([0.0; 3]),
            velocity: Vec3([0.0; 3]),
        },
        PointMass {
            mass: 1.0,
            position: Vec3([0.0; 3]),
            velocity: Vec3([0.0; 3]),
        },
    ];
    let next = step_masses(&masses, 0.01, 1.0, 0.1);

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
    let masses = [
        PointMass {
            mass: 1.0,
            position: Vec3([0.0; 3]),
            velocity: Vec3([0.0; 3]),
        },
        PointMass {
            mass: 1.0,
            position: Vec3([1.0, 2.0, 3.0]),
            velocity: Vec3([0.0; 3]),
        },
    ];
    let next = step_masses(&masses, 0.01, 1.0, 0.1);

    assert!(next[0].velocity.0.iter().all(|axis| *axis > 0.0));
    assert!(next[1].velocity.0.iter().all(|axis| *axis < 0.0));
}

#[test]
fn host_update_moves_bodies_only_at_scale_zero() {
    let mut universe = Universe::create(
        |definition| define(definition, GravitySettings::default(), equal_masses()),
        UniverseSeed(42),
    );
    let scale_zero = SpatialScale::new(0);
    let scale_one = SpatialScale::new(1);
    let scale_thirty_five = SpatialScale::new(35);
    let initial = universe
        .field::<PointMasses>()
        .read(scale_zero)
        .unwrap()
        .clone();

    assert_eq!(initial, equal_masses());
    assert_eq!(universe.field::<PointMasses>().read(scale_one), None);
    assert_eq!(
        universe.field::<PointMasses>().read(scale_thirty_five),
        None
    );

    universe.update();

    let after = universe.field::<PointMasses>().read(scale_zero).unwrap();
    assert_ne!(after, &initial);
    assert_eq!(universe.field::<PointMasses>().read(scale_one), None);
    assert_eq!(
        universe.field::<PointMasses>().read(scale_thirty_five),
        None
    );
}

#[test]
fn independently_declared_fields_keep_distinct_state() {
    struct OtherMass;
    impl FieldKey for OtherMass {
        type Value = f64;
        type Domain = PerScale;
    }

    let scale = SpatialScale::new(0);
    let mut universe = Universe::create(
        |definition| {
            define(definition, GravitySettings::default(), equal_masses());
            definition.add_field(Field::<OtherMass>::default());
            definition.add_scale_system::<OtherMass>(scale..=scale, |context, mass| {
                mass.write(context.scale, 2.0);
            });
        },
        UniverseSeed(42),
    );

    universe.update();
    assert_eq!(universe.field::<OtherMass>().read(scale), Some(&2.0));
    let point_masses = universe.field::<PointMasses>().read(scale).unwrap();
    assert_eq!(point_masses.len(), 2);
    assert_ne!(point_masses, &equal_masses());
}
