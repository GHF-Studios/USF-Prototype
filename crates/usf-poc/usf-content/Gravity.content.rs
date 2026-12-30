//! Homogeneous gravity-domain content buckets composed by the POC Universe.

use crate::{
    math::Vec3,
    usf_content::{
        classifiers::orbit::OrbitalClassifierDefinition,
        fields::mass::MassContribution,
        gravity_model::GravitySettings,
        kernels::{
            gravity::GravityKernel, kepler_pair_evolution::KeplerPairEvolutionKernel,
            n_body_gravity::NBodyGravityKernel, scale_gravity::ScaleGravityKernel,
        },
        scales::PocScale,
        semantic_states::{orbit::OrbitalClassification, spherical_mass::SphericalMass},
    },
};
use usf_core::definition::DefinitionInventory;
use usf_core::phenomenon::PhenomenonId;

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
