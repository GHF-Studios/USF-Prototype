//! Homogeneous gravity-domain content buckets composed by the POC Universe.

use crate::{
    Vec3,
    usf_content::{
        classifiers::orbit::OrbitalClassifierDefinition,
        fields::{
            gravity::GravitationalField,
            mass::{MassContribution, MassField},
        },
        gravity_model::{GravityError, GravitySettings},
        kernels::{
            gravity::{GravityFieldInputs, GravityKernel},
            kepler_pair_evolution::KeplerPairEvolutionKernel,
            n_body_gravity::NBodyGravityKernel,
            scale_gravity::{ScaleGravityEnvironment, ScaleGravityInputs, ScaleGravityKernel},
        },
        relations::gravity_scale::PocGravityScaleRelation,
        scales::PocScale,
        semantic_states::{orbit::OrbitalClassification, spherical_mass::SphericalMass},
        universes::poc::ScaleSpacetime,
    },
};
use usf_core::phenomenon::PhenomenonId;
use usf_core::{definition::DefinitionInventory, field::FieldInstance, kernel::Kernel};

/// Authored participants and mechanisms interpreted within one scale domain.
#[derive(Clone, Debug, PartialEq)]
pub struct PocGravityScaleContent {
    pub scale: PocScale,
    pub fields: PocFields,
    pub phenomena: PocPhenomena,
    pub gravity: GravitySettings,
    pub classifiers: PocClassifiers,
    pub semantic_states: PocSemanticStates,
    /// The concrete gravity mechanisms available at this scale. The POC
    /// coordinator chooses between the declared evolution kernels according
    /// to the accepted classification and source set.
    pub kernels: PocGravityKernels,
}

/// Bind accepted spherical-mass semantics to the same-scale Mass Field
/// procedure used by the POC's gravity content.
pub(crate) fn mass_procedure_from_semantic(
    identity: PhenomenonId,
    state: &SphericalMass,
) -> MassContribution {
    MassContribution {
        identity,
        position: state.position,
        velocity: state.velocity,
        radius: state.radius,
        average_density: state.average_density,
    }
}

impl PocGravityScaleContent {
    /// Procedures that currently enter the POC's shared initial mass
    /// classification path. This preserves the existing Field/bootstrap
    /// semantics; the two authored sources remain distinct in this content.
    pub(crate) fn initial_mass_procedures(&self) -> impl Iterator<Item = MassContribution> + '_ {
        self.fields.mass.iter().copied().chain(
            self.phenomena
                .spherical_mass_creations
                .iter()
                .map(|creation| creation.procedure),
        )
    }

    /// Definition metadata for the gravity content this scale composes.
    /// Runtime selection and retained mechanism state are observed separately.
    pub(crate) fn inventory(&self) -> DefinitionInventory {
        let mut inventory = DefinitionInventory::default();
        inventory
            .phenomenon_types
            .push(crate::usf_content::phenomena::point_mass::PointMass::definition());
        inventory.fields.extend([
            crate::usf_content::fields::mass::MassField::definition(),
            crate::usf_content::fields::gravity::GravitationalField::definition(),
        ]);
        inventory.kernels.extend([
            crate::usf_content::kernels::gravity::definition(),
            crate::usf_content::kernels::n_body_gravity::definition(),
            crate::usf_content::kernels::kepler_pair_evolution::definition(),
        ]);
        if self.kernels.relate_scale.is_some() {
            inventory
                .kernels
                .push(crate::usf_content::kernels::scale_gravity::ScaleGravityKernel::definition());
        }
        inventory.classifiers.extend([
            crate::usf_content::classifiers::mass::definition(),
            crate::usf_content::classifiers::orbit::OrbitalClassifier::definition(),
        ]);
        inventory.semantic_states.extend([
            crate::usf_content::semantic_states::spherical_mass::definition(),
            crate::usf_content::semantic_states::orbit::OrbitalClassification::definition(),
        ]);
        inventory
    }
}

/// Concrete mechanisms composed into one gravity scale. This is intentionally
/// a typed content group, not a registry of arbitrary executable descriptors.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PocGravityKernels {
    pub derive_field: GravityKernel,
    pub evolve_n_body: NBodyGravityKernel,
    pub evolve_elliptic_pair: KeplerPairEvolutionKernel,
    /// Present only on a scale that participates in a composed cross-scale
    /// gravity relation.
    pub relate_scale: Option<ScaleGravityKernel>,
}

/// Inputs for translating parent Mass procedures into a detail-scale frame.
#[derive(Clone, Copy)]
pub(crate) struct RelatedScaleGravityInput<'a> {
    pub relation: &'a PocGravityScaleRelation,
    pub parent_procedures: &'a [MassContribution],
    pub parent_mapping: ScaleSpacetime,
    pub detail_mapping: ScaleSpacetime,
    pub canonical_epoch: f64,
}

/// Evaluate the composed detail-scale relation Kernel from authored content.
pub(crate) fn prepare_related_scale_environment(
    kernels: PocGravityKernels,
    input: RelatedScaleGravityInput<'_>,
    detail_procedures: &[MassContribution],
    settings: GravitySettings,
    authored_baseline: Vec3,
) -> Result<ScaleGravityEnvironment, GravityError> {
    kernels
        .relate_scale
        .expect("POC validation requires the detail scale's relation Kernel")
        .evaluate(&ScaleGravityInputs {
            relation: input.relation,
            parent_contributions: input.parent_procedures,
            detail_contributions: detail_procedures,
            parent_mapping: input.parent_mapping,
            detail_mapping: input.detail_mapping,
            canonical_epoch: input.canonical_epoch,
            settings,
            authored_baseline,
        })
}

/// Compose the Mass and Gravity Field candidates for one authored scale.
/// Runtime installation and definition validation use this same field path.
pub(crate) fn prepare_scale_fields(
    kernels: PocGravityKernels,
    procedures: &[MassContribution],
    related_scale: Option<RelatedScaleGravityInput<'_>>,
    mass_baseline_density: f64,
    gravity_baseline_acceleration: Vec3,
    settings: GravitySettings,
    softening: Option<f64>,
) -> Result<(FieldInstance<MassField>, FieldInstance<GravitationalField>), GravityError> {
    let environment = related_scale
        .map(|input| {
            prepare_related_scale_environment(
                kernels,
                input,
                procedures,
                settings,
                gravity_baseline_acceleration,
            )
        })
        .transpose()?;
    let mass = MassField::instance(mass_baseline_density, procedures.to_vec())?;
    let mut derive_field = kernels.derive_field;
    let gravity = derive_field.evaluate(&GravityFieldInputs {
        mass: &mass,
        baseline_acceleration: environment
            .as_ref()
            .map_or(gravity_baseline_acceleration, |value| {
                value.baseline_acceleration
            }),
        gravitational_constant: settings.gravitational_constant,
        softening,
        related_scale_mass: environment
            .as_ref()
            .map_or(&[][..], |value| value.procedures.as_slice()),
    })?;
    Ok((mass, gravity))
}

/// Initial Field-originating procedures without explicit rich creation data.
#[derive(Clone, Debug, PartialEq)]
pub struct PocFields {
    pub mass_baseline_density: f64,
    pub gravity_baseline_acceleration: Vec3,
    pub mass: Vec<MassContribution>,
}

/// Explicit cross-layer creation inputs. Each entry supplies authored
/// Phenomenon metadata and the procedure from which its initial Semantic State
/// is classified. Their accepted runtime representations remain separate.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PocPhenomena {
    pub spherical_mass_creations: Vec<SphericalMassCreation>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SphericalMassCreation {
    pub name: String,
    pub procedure: MassContribution,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PocClassifiers {
    pub mass: crate::usf_content::classifiers::mass::MassClassifier,
    pub orbital: OrbitalClassifierDefinition,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PocSemanticStates {
    /// Initial orbital classification; spherical-mass states are classified
    /// from their corresponding procedures.
    pub orbital: OrbitalClassification,
}
