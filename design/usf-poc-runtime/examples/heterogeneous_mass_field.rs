//! A second POC Phenomenon state type contributes to the same scalar mass
//! Field and gravity Kernel while a PointMass target evolves through it.

use usf::{field::FieldId, phenomenon::PhenomenonId};
use usf_poc::{
    fields::mass::{MassField, MassSource},
    fields::relations::FieldPhenomenonRelations,
    gravity::{step_targets_from_field, GravitySettings, PointMass, Vec3},
    gravity_field_integration::{
        anchored_mass_field_sources, gravity_field_from_sources, mass_field_sources,
    },
    phenomena::{AnchoredMassPhenomenon, AnchoredMassState, PointMassPhenomenon, PointMassState},
};

fn main() -> Result<(), String> {
    let anchors = vec![
        AnchoredMassPhenomenon::new(
            PhenomenonId::new(10),
            AnchoredMassState {
                mass: 8.0,
                position: Vec3([-2.0, 0.0, 0.0]),
            },
        ),
        AnchoredMassPhenomenon::new(
            PhenomenonId::new(11),
            AnchoredMassState {
                mass: 8.0,
                position: Vec3([2.0, 0.0, 0.0]),
            },
        ),
    ];
    let moving_source = PointMassPhenomenon::new(
        PhenomenonId::new(12),
        PointMassState {
            mass: 2.0,
            position: Vec3([0.0, -2.0, 0.0]),
            velocity: Vec3([0.0; 3]),
        },
    );
    let relations = FieldPhenomenonRelations::from_contributors(
        FieldId::new(MassField::DEFINITION_ID),
        anchors
            .iter()
            .map(AnchoredMassPhenomenon::id)
            .chain([moving_source.id()]),
    );
    let mut contributions = anchored_mass_field_sources(&anchors, &relations);
    contributions.extend(
        mass_field_sources(&[moving_source], &relations)
            .iter()
            .map(|source| MassSource {
                position: source.state().position,
                mass: source.state().mass,
            }),
    );
    let settings = GravitySettings::default();
    let gravity = gravity_field_from_sources(&contributions, settings)
        .map_err(|error| format!("gravity Field: {error:?}"))?;
    let mut targets = vec![PointMass::new(
        PhenomenonId::new(20),
        PointMassState {
            mass: 1.0,
            position: Vec3([0.0, 1.5, 0.0]),
            velocity: Vec3([0.45, 0.0, 0.0]),
        },
    )];

    println!("tick | target position | target velocity");
    for tick in 1..=240 {
        targets = step_targets_from_field(&targets, &gravity, settings.dt)
            .map_err(|error| format!("target evolution: {error:?}"))?;
        if tick == 1 || tick % 24 == 0 {
            let state = targets[0].state();
            println!(
                "{tick:>4} | {:?} | {:?}",
                state.position.0, state.velocity.0
            );
        }
    }
    Ok(())
}
