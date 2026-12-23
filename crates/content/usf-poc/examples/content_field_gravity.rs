use usf_core::{field::FieldRead, kernel::Kernel, FieldId, FieldInstance};
use usf_poc::{
    definition::GravityDefinition,
    fields::mass::{MassField, MassSource},
    gravity::{step_masses_from_sources, GravityError, Vec3},
    kernels::gravity::{GravityFieldInputs, GravityKernel},
};

fn main() -> Result<(), String> {
    let definition = GravityDefinition::default();
    let mass_field_id = FieldId::new(MassField::DEFINITION_ID);
    let contributors = definition
        .field_contributors(&mass_field_id)
        .ok_or("the authored mass Field has no Phenomenon contributors")?;

    let masses = definition.initial_masses().to_vec();
    let sources = masses
        .iter()
        .filter(|mass| contributors.contains(&mass.id()))
        .cloned()
        .collect::<Vec<_>>();

    let mass = FieldInstance::new(
        mass_field_id,
        MassField::new(
            sources
                .iter()
                .map(|source| MassSource {
                    position: source.state().position,
                    mass: source.state().mass,
                })
                .collect(),
        )
        .map_err(|error| format!("mass Field construction failed: {error:?}"))?,
    );
    let mut kernel = GravityKernel;
    let gravity = kernel
        .evaluate(&GravityFieldInputs {
            mass: &mass,
            gravitational_constant: definition.settings().gravitational_constant,
            softening: Some(definition.settings().softening),
        })
        .map_err(|error| format!("gravity Kernel evaluation failed: {error:?}"))?;

    let probe = Vec3([0.0, 0.0, 1.0]);
    let mass_value = mass
        .sample(&probe)
        .map_err(|error| format!("mass Field sample failed: {error:?}"))?
        .ok_or_else(|| {
            format!(
                "mass Field sample failed: {:?}",
                GravityError::MissingMassSample
            )
        })?;
    let acceleration = gravity
        .sample(&probe)
        .map_err(|error| format!("gravity Field sample failed: {error:?}"))?
        .ok_or_else(|| {
            format!(
                "gravity Field sample failed: {:?}",
                GravityError::MissingMassSample
            )
        })?;
    let next = step_masses_from_sources(&masses, &sources, definition.settings())
        .map_err(|error| format!("one POC gravity step failed: {error:?}"))?;

    println!(
        "POC content: {} source Phenomena in {}",
        sources.len(),
        mass.id().as_str()
    );
    println!("Mass Field at {:?}: {mass_value}", probe.0);
    println!("Gravity Field at {:?}: {:?}", probe.0, acceleration.0);
    for mass in next {
        println!(
            "Phenomenon {} after one content step: position {:?}, velocity {:?}",
            mass.id().get(),
            mass.state().position.0,
            mass.state().velocity.0
        );
    }
    Ok(())
}
