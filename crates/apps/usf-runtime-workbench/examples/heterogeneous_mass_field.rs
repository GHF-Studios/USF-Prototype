//! Run the production GravityDefinition with moving and anchored Phenomena
//! contributing to one Mass Field, then observe their shared Gravity Field.

use usf_core::phenomenon::PhenomenonId;
use usf_poc::{
    definition::GravityDefinition,
    gravity::{GravitySettings, Vec3},
    phenomena::{AnchoredMassPhenomenon, AnchoredMassState, PointMassPhenomenon, PointMassState},
};
use usf_runtime_workbench::poc_runtime::GravityPoc;
use usf_runtime_workbench::runtime_api::{
    InspectableValue, ObservationContext, RuntimeCommand, RuntimeError, UniverseDefinition,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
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
    let moving = vec![
        PointMassPhenomenon::new(
            PhenomenonId::new(12),
            PointMassState {
                mass: 2.0,
                position: Vec3([0.0, -2.0, 0.0]),
                velocity: Vec3([0.0; 3]),
            },
        ),
        PointMassPhenomenon::new(
            PhenomenonId::new(20),
            PointMassState {
                mass: 1.0,
                position: Vec3([0.0, 1.5, 0.0]),
                velocity: Vec3([0.45, 0.0, 0.0]),
            },
        ),
    ];
    let definition =
        GravityDefinition::with_anchored_masses(GravitySettings::default(), moving, anchors)?;
    let mut universe = GravityPoc::new(definition).instantiate(0);
    let observation = ObservationContext {
        location: vec![0.0, 0.0, 0.0],
        ..ObservationContext::default()
    };

    println!("tick | point mass 20 position | velocity | gravity at origin");
    for tick in 1..=240 {
        universe
            .step()
            .map_err(|RuntimeError(message)| std::io::Error::other(message))?;
        if tick == 96 {
            println!("runtime creation: add an AnchoredMass contributor as Phenomenon 21");
            universe
                .apply(RuntimeCommand::CreatePhenomenon {
                    type_id: "anchored-mass".into(),
                    properties: vec![
                        usf_runtime_workbench::runtime_api::PhenomenonPropertyValue {
                            id: "mass".into(),
                            value: InspectableValue::Scalar(4.0),
                        },
                        usf_runtime_workbench::runtime_api::PhenomenonPropertyValue {
                            id: "position".into(),
                            value: InspectableValue::Vector(vec![3.0, -2.0, 0.0]),
                        },
                    ],
                })
                .map_err(|RuntimeError(message)| std::io::Error::other(message))?;
        }
        if tick == 108 {
            println!("runtime removal: remove AnchoredMass Phenomenon 21");
            universe
                .apply(RuntimeCommand::RemovePhenomenon {
                    phenomenon_id: PhenomenonId::new(21),
                })
                .map_err(|RuntimeError(message)| std::io::Error::other(message))?;
        }
        if tick == 120 {
            println!("runtime edit: set anchored mass 10 from 8 to 12");
            universe
                .apply(RuntimeCommand::SetPhenomenonProperty {
                    phenomenon_id: PhenomenonId::new(10),
                    property_id: "mass".into(),
                    value: InspectableValue::Scalar(12.0),
                })
                .map_err(|RuntimeError(message)| std::io::Error::other(message))?;
        }
        if tick == 180 {
            println!(
                "runtime representation change: keep Phenomenon 10's identity, make it movable"
            );
            universe
                .apply(RuntimeCommand::ReplacePhenomenonRepresentation {
                    phenomenon_id: PhenomenonId::new(10),
                    type_id: "point-mass".into(),
                })
                .map_err(|RuntimeError(message)| std::io::Error::other(message))?;
        }
        if tick == 1 || tick % 24 == 0 {
            let snapshot = universe.observe(&observation);
            if tick == 1 || tick == 96 || tick == 120 || tick == 192 {
                let mass_field = snapshot
                    .fields
                    .iter()
                    .find(|field| field.id == "mass")
                    .ok_or("mass Field missing from observation")?;
                println!("mass Field source-address samples:");
                for entry in &mass_field.entries {
                    println!("  {} -> {:?}", entry.address, entry.value);
                }
            }
            let target = snapshot
                .phenomena
                .iter()
                .find(|phenomenon| phenomenon.id == PhenomenonId::new(20))
                .ok_or("target Phenomenon missing from observation")?;
            if tick == 192 {
                let converted = snapshot
                    .phenomena
                    .iter()
                    .find(|phenomenon| phenomenon.id == PhenomenonId::new(10))
                    .ok_or("converted Phenomenon missing from observation")?;
                println!(
                    "Phenomenon 10 remains #10 and is now type `{}`",
                    converted.type_id.as_deref().unwrap_or("unknown")
                );
            }
            let position = target
                .properties
                .iter()
                .find(|property| property.id == "position")
                .and_then(|property| match &property.value {
                    InspectableValue::Vector(value) => Some(value),
                    _ => None,
                })
                .ok_or("target position missing from observation")?;
            let velocity = target
                .properties
                .iter()
                .find(|property| property.id == "velocity")
                .and_then(|property| match &property.value {
                    InspectableValue::Vector(value) => Some(value),
                    _ => None,
                })
                .ok_or("target velocity missing from observation")?;
            let gravity = snapshot
                .computed_field_samples
                .first()
                .and_then(|sample| sample.result.as_ref().ok())
                .and_then(|value| match value {
                    InspectableValue::Vector(value) => Some(value),
                    _ => None,
                })
                .ok_or("gravity Field sample unavailable")?;
            println!("{tick:>4} | {position:?} | {velocity:?} | {gravity:?}");
        }
    }
    Ok(())
}
