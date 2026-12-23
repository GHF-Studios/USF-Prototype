use crate::{
    fields::mass::{MassField, MassSource},
    fields::relations::FieldPhenomenonRelations,
    gravity::{GravitationalField, GravityError, GravitySettings, PointMass, Vec3},
    kernels::gravity::{GravityFieldInputs, GravityKernel},
    phenomena::AnchoredMassPhenomenon,
};
use usf_core::{
    field::{FieldId, FieldInstance, FieldRead},
    kernel::Kernel,
};

/// Project the authored mass-Field membership relation onto live PointMasses.
/// Non-members remain valid evolution targets; this only chooses Field sources.
pub fn mass_field_sources(
    masses: &[PointMass],
    relations: &FieldPhenomenonRelations,
) -> Vec<PointMass> {
    let field_id = FieldId::new(MassField::DEFINITION_ID);
    let Some(contributors) = relations.contributors(&field_id) else {
        return Vec::new();
    };
    masses
        .iter()
        .filter(|mass| contributors.contains(&mass.id()))
        .cloned()
        .collect()
}

/// Project every authored mass Field contributor into the PointMass value
/// accepted by the current orbital integration. Anchored Phenomena receive
/// zero velocity and remain source-only when the target set advances.
pub fn mass_field_point_mass_sources(
    moving: &[PointMass],
    anchored: &[AnchoredMassPhenomenon],
    relations: &FieldPhenomenonRelations,
) -> Vec<PointMass> {
    let mut sources = mass_field_sources(moving, relations);
    let field_id = FieldId::new(MassField::DEFINITION_ID);
    if let Some(contributors) = relations.contributors(&field_id) {
        sources.extend(
            anchored
                .iter()
                .filter(|mass| contributors.contains(&mass.id()))
                .map(|mass| {
                    PointMass::new(
                        mass.id(),
                        crate::phenomena::PointMassState {
                            mass: mass.state().mass,
                            position: mass.state().position,
                            velocity: Vec3([0.0; 3]),
                        },
                    )
                }),
        );
    }
    sources
}

/// Project the authored membership relation from independently typed moving
/// and anchored Phenomena into the shared mass Field input. The output is a
/// representation-neutral Field contribution; it carries no Phenomenon state.
pub fn mass_field_contributions(
    moving: &[PointMass],
    anchored: &[AnchoredMassPhenomenon],
    relations: &FieldPhenomenonRelations,
) -> Vec<MassSource> {
    let field_id = FieldId::new(MassField::DEFINITION_ID);
    let Some(contributors) = relations.contributors(&field_id) else {
        return Vec::new();
    };
    moving
        .iter()
        .filter(|mass| contributors.contains(&mass.id()))
        .map(|mass| MassSource {
            position: mass.state().position,
            mass: mass.state().mass,
        })
        .chain(
            anchored
                .iter()
                .filter(|mass| contributors.contains(&mass.id()))
                .map(|mass| MassSource {
                    position: mass.state().position,
                    mass: mass.state().mass,
                }),
        )
        .collect()
}

/// Build the authored mass Field from the selected PointMass contributions.
pub fn mass_field_from_point_masses(
    sources: &[PointMass],
) -> Result<FieldInstance<MassField>, GravityError> {
    mass_field_from_sources(sources.iter().map(|source| MassSource {
        position: source.state().position,
        mass: source.state().mass,
    }))
}

/// Build one mass Field from projected values supplied by any POC Phenomenon
/// integration. The Kernel consumes this Field and does not know those types.
pub fn mass_field_from_sources(
    contributions: impl IntoIterator<Item = MassSource>,
) -> Result<FieldInstance<MassField>, GravityError> {
    let contributions = contributions.into_iter().collect();
    MassField::new(contributions)
        .map(|field| FieldInstance::new(FieldId::new(MassField::DEFINITION_ID), field))
}

/// Evaluate the ordinary gravity Kernel over projected mass-bearing Phenomena.
pub fn gravity_field_from_sources(
    sources: &[MassSource],
    settings: GravitySettings,
) -> Result<FieldInstance<GravitationalField>, GravityError> {
    let mass_field = mass_field_from_sources(sources.iter().copied())?;
    GravityKernel.evaluate(&GravityFieldInputs {
        mass: &mass_field,
        gravitational_constant: settings.gravitational_constant,
        softening: Some(settings.softening),
    })
}

/// POC integration from PointMass Phenomena into the mass and gravity Fields.
/// Evaluate the gravity Kernel over the selected PointMass mass Field.
pub fn point_mass_gravity_field(
    sources: &[PointMass],
    settings: GravitySettings,
) -> Result<FieldInstance<GravitationalField>, GravityError> {
    let mass_field = mass_field_from_point_masses(sources)?;
    GravityKernel.evaluate(&GravityFieldInputs {
        mass: &mass_field,
        gravitational_constant: settings.gravitational_constant,
        softening: Some(settings.softening),
    })
}

/// Sample the exact pair model through the same typed Field/Kernel path.
pub fn sample_unsoftened_field(
    sources: &[PointMass],
    gravitational_constant: f64,
    position: Vec3,
) -> Result<Vec3, GravityError> {
    unsoftened_gravity_field_from_point_masses(sources, gravitational_constant)?
        .sample(&position)
        .and_then(|sample| sample.ok_or(GravityError::MissingMassSample))
}

/// Evaluate the exact two-body gravity representation from its authored mass
/// Field. The resulting Field can be retained or sampled independently.
pub fn unsoftened_point_mass_gravity_field(
    sources: &[PointMass],
    gravitational_constant: f64,
) -> Result<FieldInstance<GravitationalField>, GravityError> {
    unsoftened_gravity_field_from_point_masses(sources, gravitational_constant)
}

pub(crate) fn unsoftened_gravity_field_from_point_masses(
    sources: &[PointMass],
    gravitational_constant: f64,
) -> Result<FieldInstance<GravitationalField>, GravityError> {
    let mass = mass_field_from_point_masses(sources)?;
    GravityKernel.evaluate(&GravityFieldInputs {
        mass: &mass,
        gravitational_constant,
        softening: None,
    })
}
