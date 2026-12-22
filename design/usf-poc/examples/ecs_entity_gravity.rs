//! Small ECS comparison for the USF consolidation work.
//!
//! The ECS stores identity, physical state, and Field membership separately.
//! The existing POC algorithm receives one coherent source snapshot and stays
//! independent of Bevy.

use bevy_app::{App, Update};
use bevy_ecs::{
    component::Component,
    entity::Entity,
    query::With,
    resource::Resource,
    system::{Query, Res},
};
use usf::phenomenon::PhenomenonId;
use usf_poc::{
    gravity::{initial_masses, step_masses, GravitySettings, Vec3},
    phenomena::{PointMass, MASS_A_ID, MASS_B_ID},
};

#[derive(Component, Clone, Copy, Debug)]
struct StablePhenomenonId(PhenomenonId);

#[derive(Component, Clone, Copy, Debug)]
struct PhysicalState {
    mass: f64,
    position: Vec3,
    velocity: Vec3,
}

#[derive(Component)]
struct DisplayName(&'static str);

#[derive(Component, Clone, Copy, Debug)]
struct FieldId(u64);

#[derive(Component)]
struct MassField;

#[derive(Component)]
#[relationship(relationship_target = MassFieldContributors)]
struct ContributesToMassField(Entity);

#[derive(Component)]
#[relationship_target(relationship = ContributesToMassField)]
struct MassFieldContributors(Vec<Entity>);

#[derive(Resource)]
struct GravityConfig(GravitySettings);

fn advance_gravity(
    fields: Query<(&FieldId, &MassFieldContributors), With<MassField>>,
    mut phenomena: Query<(
        Entity,
        &StablePhenomenonId,
        &mut PhysicalState,
        &DisplayName,
    )>,
    config: Res<GravityConfig>,
) {
    let (field_id, contributors) = fields
        .single()
        .expect("the example requires exactly one mass Field");
    println!(
        "mass Field {:?} (stable id {}, ECS relationships):",
        field_id, field_id.0
    );
    let mut snapshot: Vec<_> = phenomena
        .iter_mut()
        .filter(|(entity, ..)| contributors.0.contains(entity))
        .map(|(_, id, state, _)| PointMass {
            phenomenon: id.0,
            mass: state.mass,
            position: state.position,
            velocity: state.velocity,
        })
        .collect();
    snapshot.sort_by_key(|body| body.phenomenon);

    println!("before tick:");
    for (entity, id, state, name) in &mut phenomena {
        println!(
            "  {} ({:?}, ECS {entity:?}): position {:?}, velocity {:?}",
            name.0, id.0, state.position.0, state.velocity.0
        );
    }

    let next = step_masses(&snapshot, config.0).expect("gravity update should succeed");
    for body in next {
        let (_, _, mut state, _) = phenomena
            .iter_mut()
            .find(|(_, id, _, _)| id.0 == body.phenomenon)
            .expect("each updated body must map to a stable Phenomenon identity");
        state.position = body.position;
        state.velocity = body.velocity;
    }

    println!("after tick:");
    for (_, id, state, name) in &mut phenomena {
        println!(
            "  {} ({:?}): position {:?}, velocity {:?}",
            name.0, id.0, state.position.0, state.velocity.0
        );
    }
}

fn main() {
    let initial = initial_masses();
    let settings = GravitySettings::default();
    let expected =
        step_masses(&initial, settings).expect("reference gravity update should succeed");
    let mut app = App::new();
    app.insert_resource(GravityConfig(settings));
    let field = app
        .world_mut()
        .spawn((FieldId(1), MassField, MassFieldContributors(Vec::new())))
        .id();
    for (index, body) in initial.into_iter().enumerate() {
        let name = if index == 0 { "Mass A" } else { "Mass B" };
        app.world_mut().spawn((
            StablePhenomenonId(body.phenomenon),
            PhysicalState {
                mass: body.mass,
                position: body.position,
                velocity: body.velocity,
            },
            DisplayName(name),
            ContributesToMassField(field),
        ));
    }
    // This valid zero-mass Phenomenon would accelerate if the Mass Field
    // relation included it. Its unchanged state proves membership is active.
    app.world_mut().spawn((
        StablePhenomenonId(PhenomenonId::new(3)),
        PhysicalState {
            mass: 0.0,
            // Off the symmetry axis: entering the gravity input must change
            // this body's position and velocity under the two masses.
            position: Vec3([0.0, 1.0, 0.0]),
            velocity: Vec3([0.0; 3]),
        },
        DisplayName("Unconnected test body"),
    ));
    app.add_systems(Update, advance_gravity);
    app.update();

    let states: Vec<_> = {
        let world = app.world_mut();
        let mut query = world.query::<(&StablePhenomenonId, &PhysicalState)>();
        query
            .iter(world)
            .map(|(id, state)| (id.0, state.position, state.velocity))
            .collect()
    };
    assert_eq!(states.len(), 3);
    assert!(states.iter().all(
        |(_, position, velocity): &(PhenomenonId, Vec3, Vec3)| position
            .0
            .iter()
            .chain(velocity.0.iter())
            .all(|axis| axis.is_finite())
    ));
    let mass_a = states.iter().find(|(id, _, _)| *id == MASS_A_ID).unwrap().1;
    let mass_b = states.iter().find(|(id, _, _)| *id == MASS_B_ID).unwrap().1;
    for expected_body in &expected {
        let actual = states
            .iter()
            .find(|(id, _, _)| *id == expected_body.phenomenon)
            .expect("each reference body retains its stable identity");
        assert_eq!(actual.1, expected_body.position);
        assert_eq!(actual.2, expected_body.velocity);
    }
    let unconnected = states
        .iter()
        .find(|(id, _, _)| *id == PhenomenonId::new(3))
        .unwrap()
        .1;
    let unconnected_velocity = states
        .iter()
        .find(|(id, _, _)| *id == PhenomenonId::new(3))
        .unwrap()
        .2;
    let separation = (mass_a.0[0] - mass_b.0[0]).abs();
    assert!(
        separation < 2.0,
        "the masses should move toward one another"
    );
    assert_eq!(
        unconnected,
        Vec3([0.0, 1.0, 0.0]),
        "unconnected body position is unchanged"
    );
    assert_eq!(
        unconnected_velocity,
        Vec3([0.0; 3]),
        "unconnected body velocity is unchanged"
    );
}
