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
    system::{Query, Res, ResMut},
};
use usf_core::{
    field::{FieldId as UsfFieldId, FieldInstance, FieldRead},
    kernel::Kernel,
    phenomenon::PhenomenonId,
};
use usf_poc::{
    definition::GravityDefinition,
    fields::mass::{MassField as MassSamples, MassSource},
    gravity::{step_masses, GravityError, GravitySettings, PointMass, Vec3},
    kernels::gravity::{GravityFieldInputs, GravityKernel},
    phenomena::{PointMassState, MASS_A_ID, MASS_B_ID},
};

#[derive(Component, Clone, Copy, Debug)]
struct StablePhenomenonId(PhenomenonId);

#[derive(Component, Clone, Copy, Debug, PartialEq)]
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

#[derive(Resource, Default)]
struct StepFailure(Option<GravityError>);

fn advance_gravity(
    fields: Query<(&FieldId, &MassFieldContributors), With<MassField>>,
    mut phenomena: Query<(
        Entity,
        &StablePhenomenonId,
        &mut PhysicalState,
        &DisplayName,
    )>,
    config: Res<GravityConfig>,
    mut failure: ResMut<StepFailure>,
) {
    failure.0 = None;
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
        .map(|(_, id, state, _)| {
            PointMass::new(
                id.0,
                PointMassState {
                    mass: state.mass,
                    position: state.position,
                    velocity: state.velocity,
                },
            )
        })
        .collect();
    snapshot.sort_by_key(|body| body.id());

    println!("before tick:");
    for (entity, id, state, name) in &mut phenomena {
        println!(
            "  {} ({:?}, ECS {entity:?}): position {:?}, velocity {:?}",
            name.0, id.0, state.position.0, state.velocity.0
        );
    }

    let next = match step_masses(&snapshot, config.0) {
        Ok(next) => next,
        Err(error) => {
            failure.0 = Some(error);
            return;
        }
    };
    for body in next {
        let (_, _, mut state, _) = phenomena
            .iter_mut()
            .find(|(_, id, _, _)| id.0 == body.id())
            .expect("each updated body must map to a stable Phenomenon identity");
        state.position = body.state().position;
        state.velocity = body.state().velocity;
    }

    println!("after tick:");
    for (_, id, state, name) in &mut phenomena {
        println!(
            "  {} ({:?}): position {:?}, velocity {:?}",
            name.0, id.0, state.position.0, state.velocity.0
        );
    }
}

fn snapshot_states(app: &mut App) -> Vec<(PhenomenonId, PhysicalState)> {
    let world = app.world_mut();
    let mut query = world.query::<(&StablePhenomenonId, &PhysicalState)>();
    let mut states: Vec<_> = query
        .iter(world)
        .map(|(id, state)| (id.0, *state))
        .collect();
    states.sort_by_key(|(id, _)| *id);
    states
}

fn main() {
    let initial = GravityDefinition::default().initial_masses().to_vec();
    let mut reference = initial.clone();
    let settings = GravitySettings::default();
    let mut app = App::new();
    app.insert_resource(GravityConfig(settings));
    app.init_resource::<StepFailure>();
    let field = app
        .world_mut()
        .spawn((FieldId(1), MassField, MassFieldContributors(Vec::new())))
        .id();
    for (index, body) in initial.into_iter().enumerate() {
        let name = if index == 0 { "Mass A" } else { "Mass B" };
        app.world_mut().spawn((
            StablePhenomenonId(body.id()),
            PhysicalState {
                mass: body.state().mass,
                position: body.state().position,
                velocity: body.state().velocity,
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
    let probes = [Vec3([0.0; 3]), Vec3([0.0, 0.5, 0.0]), Vec3([0.0, 0.0, 2.0])];

    // An invalid update is rejected before any selected Phenomenon is
    // published. Include the unrelated actor in the snapshot to make the
    // no-partial-write claim cover the whole example world.
    let before_rejected_step = snapshot_states(&mut app);
    app.world_mut().resource_mut::<GravityConfig>().0 = GravitySettings {
        dt: 0.0,
        ..settings
    };
    app.update();
    assert_eq!(
        app.world().resource::<StepFailure>().0,
        Some(GravityError::InvalidSettings),
        "invalid gravity settings should be reported by the ECS update"
    );
    assert_eq!(
        snapshot_states(&mut app),
        before_rejected_step,
        "a rejected candidate must not partially publish entity state"
    );
    app.world_mut().resource_mut::<GravityConfig>().0 = settings;

    for tick in 1..=8 {
        reference =
            step_masses(&reference, settings).expect("reference gravity update should succeed");
        app.update();
        assert_eq!(
            app.world().resource::<StepFailure>().0,
            None,
            "tick {tick}: valid gravity update should succeed"
        );

        let states: Vec<_> = {
            let world = app.world_mut();
            let mut query = world.query::<(&StablePhenomenonId, &PhysicalState)>();
            query
                .iter(world)
                .map(|(id, state)| {
                    (
                        id.0,
                        PhysicalState {
                            mass: state.mass,
                            position: state.position,
                            velocity: state.velocity,
                        },
                    )
                })
                .collect()
        };
        assert_eq!(
            states.len(),
            3,
            "tick {tick}: unrelated Phenomenon remains present"
        );
        assert!(states.iter().all(|(_, state)| {
            state
                .position
                .0
                .iter()
                .chain(state.velocity.0.iter())
                .all(|axis| axis.is_finite())
        }));

        let mut actual_sources: Vec<_> = states
            .iter()
            .filter(|(id, _)| *id == MASS_A_ID || *id == MASS_B_ID)
            .map(|(id, state)| {
                PointMass::new(
                    *id,
                    PointMassState {
                        mass: state.mass,
                        position: state.position,
                        velocity: state.velocity,
                    },
                )
            })
            .collect();
        actual_sources.sort_by_key(|body| body.id());
        assert_eq!(
            actual_sources, reference,
            "tick {tick}: selected source state"
        );

        let unconnected = states
            .iter()
            .find(|(id, _)| *id == PhenomenonId::new(3))
            .unwrap()
            .1;
        assert_eq!(unconnected.position, Vec3([0.0, 1.0, 0.0]));
        assert_eq!(unconnected.velocity, Vec3([0.0; 3]));

        let field_samples = |sources: &[PointMass]| {
            let mass = MassSamples::new(
                sources
                    .iter()
                    .map(|body| MassSource {
                        position: body.state().position,
                        mass: body.state().mass,
                    })
                    .collect(),
            )
            .expect("selected mass contributions should be valid");
            let mass = FieldInstance::new(UsfFieldId::new(MassSamples::DEFINITION_ID), mass);
            let gravity = GravityKernel
                .evaluate(&GravityFieldInputs {
                    mass: &mass,
                    gravitational_constant: settings.gravitational_constant,
                    softening: Some(settings.softening),
                })
                .expect("the computed gravity Field should be valid");
            probes.map(|probe| {
                gravity
                    .sample(&probe)
                    .expect("gravity samples should be valid")
                    .expect("computed gravity is defined at every valid probe")
            })
        };
        assert_eq!(field_samples(&actual_sources), field_samples(&reference));
        let mass_a = actual_sources
            .iter()
            .find(|body| body.id() == MASS_A_ID)
            .unwrap()
            .state()
            .position;
        let mass_b = actual_sources
            .iter()
            .find(|body| body.id() == MASS_B_ID)
            .unwrap()
            .state()
            .position;
        assert!(
            (mass_a.0[0] - mass_b.0[0]).abs() < 2.0,
            "tick {tick}: the masses should move toward one another"
        );
    }
}
