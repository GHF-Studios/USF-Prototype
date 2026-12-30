//! Gravity procedures imported from a parent-scale Mass representation.

use crate::{
    spacetime::{CanonicalTime, LocalAcceleration, LocalPosition, LocalVelocity, SpacetimeMap},
    usf_content::fields::spherical_mass_index::direct_acceleration_samples,
    usf_content::{
        fields::mass::MassContribution,
        gravity_model::{GravityError, GravitySettings},
        phenomena::point_mass::PointMassBody,
        relations::gravity_scale::PocGravityScaleRelation,
        semantic_states::spherical_mass::SphericalMass,
        universes::poc::{PocScale, ScaleSpacetime},
    },
    Point3, Vec3,
};
use usf_core::{definition::KernelDefinition, kernel::Kernel};

/// Input to the child-scale external-gravity preparation Kernel.
pub struct ScaleGravityInputs<'a> {
    pub relation: &'a PocGravityScaleRelation,
    /// The accepted or prepared procedures of the parent Mass Field.
    pub parent_contributions: &'a [MassContribution],
    /// The accepted or prepared procedures of the child Mass Field. Their
    /// mass-weighted distribution determines the uniform tidal correction
    /// needed to keep the child chart's barycenter on its parent relation.
    pub detail_contributions: &'a [MassContribution],
    pub parent_mapping: ScaleSpacetime,
    pub detail_mapping: ScaleSpacetime,
    pub canonical_epoch: f64,
    pub settings: GravitySettings,
    pub authored_baseline: Vec3,
}

/// Parent Field procedures translated into one child Gravity Field frame.
pub struct ScaleGravityEnvironment {
    /// External sources remapped into the detail domain. They influence its
    /// Gravity Field without becoming detail-scale Phenomena or Mass Field
    /// procedures.
    pub sources: Vec<PointMassBody>,
    pub procedures: Vec<(PocScale, MassContribution)>,
    /// Parent acceleration and the mass-weighted mean differential tide are
    /// removed from this comoving chart. Local bodies retain differential tide
    /// around a zero-net-force baseline, keeping the aggregate relation valid.
    pub baseline_acceleration: Vec3,
}

/// Imports other parent-scale masses into a child Gravity Field and removes
/// bulk acceleration plus mean differential tide from its comoving chart.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ScaleGravityKernel;

impl ScaleGravityKernel {
    pub const DEFINITION_ID: &'static str = "related-scale-gravity";

    pub fn definition() -> KernelDefinition {
        KernelDefinition {
            id: Self::DEFINITION_ID.into(),
            name: "Related-scale gravity".into(),
            rust_type: std::any::type_name::<Self>().into(),
            description: "Maps external parent Mass procedures into a child frame and removes bulk acceleration plus mean differential tide, preserving the child barycenter while retaining differential gravity.".into(),
            input_field_ids: vec![crate::usf_content::fields::mass::MassField::DEFINITION_ID.into()],
            input_phenomenon_type_ids: vec![],
            output_field_ids: vec![crate::usf_content::fields::gravity::GravitationalField::DEFINITION_ID.into()],
        }
    }
}

impl Kernel<ScaleGravityInputs<'_>> for ScaleGravityKernel {
    type Output = ScaleGravityEnvironment;
    type Error = GravityError;

    fn evaluate(&mut self, inputs: &ScaleGravityInputs<'_>) -> Result<Self::Output, Self::Error> {
        if inputs
            .parent_contributions
            .iter()
            .any(|contribution| !contribution.is_valid())
        {
            return Err(GravityError::InvalidMassContribution);
        }
        let origin = inputs
            .parent_contributions
            .iter()
            .find(|contribution| contribution.identity == inputs.relation.aggregate)
            .copied()
            .ok_or(GravityError::InvalidBody(inputs.relation.aggregate))?;
        let parent_time = inputs
            .parent_mapping
            .map_time(CanonicalTime(inputs.canonical_epoch));
        let zero = Vec3([0.0; 3]);
        let canonical_origin = inputs
            .parent_mapping
            .map_kinematics(
                LocalPosition(origin.position),
                LocalVelocity(origin.velocity),
                LocalAcceleration(zero),
                parent_time,
            )
            .map_err(|_| GravityError::NumericalOverflow)?;

        let mut sources = Vec::new();
        let mut procedures = Vec::new();
        for parent_procedure in inputs.parent_contributions {
            if parent_procedure.identity == inputs.relation.aggregate {
                continue;
            }
            let parent_kinematics = inputs
                .parent_mapping
                .map_kinematics(
                    LocalPosition(parent_procedure.position),
                    LocalVelocity(parent_procedure.velocity),
                    LocalAcceleration(zero),
                    parent_time,
                )
                .map_err(|_| GravityError::NumericalOverflow)?;
            let position = inputs
                .relation
                .canonical_to_detail_vector(
                    parent_kinematics.position.0 - canonical_origin.position.0,
                )
                .scale(1.0 / inputs.detail_mapping.spatial_unit);
            let position = Point3(position.0);
            let velocity = inputs
                .relation
                .canonical_to_detail_vector(
                    parent_kinematics
                        .velocity
                        .0
                        .subtract(canonical_origin.velocity.0),
                )
                .scale(
                    1.0 / (inputs.detail_mapping.spatial_unit
                        * inputs
                            .detail_mapping
                            .local_time_rate_at(inputs.canonical_epoch)),
                );
            let radius = parent_procedure.radius * inputs.parent_mapping.spatial_unit
                / inputs.detail_mapping.spatial_unit;
            let mass = parent_procedure
                .total_mass()
                .ok_or(GravityError::InvalidBody(parent_procedure.identity))?;
            let average_density = mass / ((4.0 / 3.0) * std::f64::consts::PI * radius.powi(3));
            let contribution = MassContribution {
                identity: parent_procedure.identity,
                position,
                velocity,
                radius,
                average_density,
            };
            if !contribution.is_valid() {
                return Err(GravityError::InvalidMassContribution);
            }
            sources.push(PointMassBody::new(
                parent_procedure.identity,
                SphericalMass {
                    radius,
                    average_density,
                    position,
                    velocity,
                    total_mass: mass,
                },
            ));
            procedures.push((inputs.relation.aggregate_scale, contribution));
        }

        let baseline_acceleration = if procedures.is_empty() {
            inputs.authored_baseline
        } else {
            let contributions = procedures
                .iter()
                .map(|(_, procedure)| *procedure)
                .collect::<Vec<_>>();
            let detail_group = inputs
                .detail_contributions
                .iter()
                .filter(|contribution| inputs.relation.members.contains(&contribution.identity))
                .copied()
                .collect::<Vec<_>>();
            if detail_group.len() != inputs.relation.members.len()
                || detail_group
                    .iter()
                    .any(|contribution| !contribution.is_valid())
            {
                return Err(GravityError::InvalidMassContribution);
            }
            let origin_acceleration =
                external_acceleration_samples(
                    &contributions,
                    &[Point3::ORIGIN],
                    inputs.settings,
                )?
                    .into_iter()
                    .next()
                    .ok_or(GravityError::NumericalOverflow)?;
            let positions = detail_group
                .iter()
                .map(|contribution| contribution.position)
                .collect::<Vec<_>>();
            let accelerations =
                external_acceleration_samples(&contributions, &positions, inputs.settings)?;
            let internal_accelerations =
                external_acceleration_samples(&detail_group, &positions, inputs.settings)?;
            let mut total_mass = 0.0;
            let mut mean_tide = zero;
            let mut mean_internal_acceleration = zero;
            for ((detail, acceleration), internal_acceleration) in detail_group
                .iter()
                .zip(accelerations)
                .zip(internal_accelerations)
            {
                let mass = detail
                    .total_mass()
                    .ok_or(GravityError::InvalidBody(detail.identity))?;
                mean_tide = mean_tide.add(acceleration.subtract(origin_acceleration).scale(mass));
                mean_internal_acceleration =
                    mean_internal_acceleration.add(internal_acceleration.scale(mass));
                total_mass += mass;
            }
            if !total_mass.is_finite() || total_mass <= 0.0 {
                return Err(GravityError::InvalidSettings);
            }
            mean_tide = mean_tide.scale(1.0 / total_mass);
            mean_internal_acceleration = mean_internal_acceleration.scale(1.0 / total_mass);
            inputs
                .authored_baseline
                .subtract(origin_acceleration)
                .subtract(mean_tide)
                .subtract(mean_internal_acceleration)
        };
        if !baseline_acceleration.is_finite() {
            return Err(GravityError::NumericalOverflow);
        }
        Ok(ScaleGravityEnvironment {
            sources,
            procedures,
            baseline_acceleration,
        })
    }
}

/// Sample external Mass procedures for this scale-coupling Kernel's frame
/// correction. These sources belong to the parent scale, not the detail Field.
fn external_acceleration_samples(
    sources: &[MassContribution],
    positions: &[Point3],
    settings: GravitySettings,
) -> Result<Vec<Vec3>, GravityError> {
    if !settings.is_valid() {
        return Err(GravityError::InvalidSettings);
    }
    if sources.iter().any(|source| !source.is_valid()) {
        return Err(GravityError::InvalidMassContribution);
    }
    if positions.iter().any(|position| !position.is_finite()) {
        return Err(GravityError::InvalidSamplePosition);
    }
    direct_acceleration_samples(
        sources,
        positions,
        settings.gravitational_constant,
        Some(settings.softening),
        Vec3([0.0; 3]),
    )
    .map_err(|_| GravityError::NumericalOverflow)
}
