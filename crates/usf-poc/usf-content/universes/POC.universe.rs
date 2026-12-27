use crate::{
    fields::integration::{mass_field_contributions, mass_field_from_contributions},
    math::Vec3,
    usf_content::{
        classifiers::orbit::OrbitalClassifierDefinition,
        kernels::gravity::{self, GravityError, GravitySettings},
        phenomena::point_mass::{PointMass, PointMassBody, PointMassState, MASS_A_ID, MASS_B_ID},
        relations::mass_field_sources::MassFieldSources,
        semantic_states::orbit::{
            initial_orbital_semantic_state, OrbitalClassification, OrbitalSemanticStateInstance,
        },
    },
};
use std::collections::BTreeSet;
use usf_core::definition::DefinitionInventory;
use usf_core::{field::FieldRead, kernel::Kernel, phenomenon::PhenomenonId};
use usf_ecs::semantic::UniverseComposition;
use usf_ecs::WorldMut;

/// The POC's single declared scale. Core gives this identity no spatial or
/// scheduling interpretation; the current content chooses the integer label.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PocScale(i32);

impl PocScale {
    pub const fn new(label: i32) -> Self {
        Self(label)
    }

    pub const fn label(self) -> i32 {
        self.0
    }
}

pub const POINT_MASS_SCALE: PocScale = PocScale::new(0);

/// Authored categories that make up this POC Universe.
///
/// The fields are typed by simulation domain. Executable Field and mechanism
/// implementations remain the Rust modules named by those domains; this
/// value contains the POC-specific initial state and configuration they use.
#[derive(Clone, Debug, PartialEq)]
pub struct PocContent {
    pub phenomena: PocPhenomena,
    pub relations: PocRelations,
    pub kernels: PocKernels,
    pub classifiers: PocClassifiers,
    pub semantic_states: PocSemanticStates,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PocPhenomena {
    pub point_masses: Vec<PointMassBody>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PocRelations {
    /// POC-authored relation selecting the Mass Field's Phenomenon inputs.
    pub mass_field_sources: MassFieldSources,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PocKernels {
    /// Settings consumed by the authored Gravity Kernel and its evolution.
    pub gravity: GravitySettings,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PocClassifiers {
    /// The stateful Orbital Classifier's persistence configuration.
    pub orbital: OrbitalClassifierDefinition,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PocSemanticStates {
    /// Initial accepted classification. The POC starts in its trajectory mode.
    pub orbital: OrbitalClassification,
}

/// Validated authored configuration for one POC Universe.
#[derive(Clone, Debug, PartialEq)]
pub struct PocUniverseDefinition {
    scale_domains: [PocScale; 1],
    content: PocContent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PocUniverseError {
    InvalidGravitySettings,
    InvalidInitialSemanticState,
    DuplicatePhenomenon(PhenomenonId),
    InvalidPhenomenonState(PhenomenonId),
    UnknownSourcePhenomenon(PhenomenonId),
    InvalidFieldConfiguration(GravityError),
}

impl std::fmt::Display for PocUniverseError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidGravitySettings => formatter.write_str("invalid gravity settings"),
            Self::InvalidInitialSemanticState => {
                formatter.write_str("invalid initial orbital Semantic State")
            }
            Self::DuplicatePhenomenon(id) => {
                write!(formatter, "duplicate Phenomenon ID {}", id.get())
            }
            Self::InvalidPhenomenonState(id) => {
                write!(
                    formatter,
                    "invalid mass Phenomenon state for ID {}",
                    id.get()
                )
            }
            Self::UnknownSourcePhenomenon(id) => {
                write!(
                    formatter,
                    "unknown Mass Field source Phenomenon ID {}",
                    id.get()
                )
            }
            Self::InvalidFieldConfiguration(error) => {
                write!(formatter, "invalid initial mass/gravity Field: {error:?}")
            }
        }
    }
}

impl std::error::Error for PocUniverseError {}

impl PocUniverseDefinition {
    /// The POC's deliberately small, two-body gravity and orbit scene.
    pub fn two_mass_demo() -> Self {
        Self::new(
            GravitySettings::default(),
            vec![
                PointMassBody::new(
                    MASS_A_ID,
                    PointMassState {
                        radius: 0.1,
                        average_density: 3.0 / (4.0 * std::f64::consts::PI * 0.1_f64.powi(3)),
                        position: Vec3([-1.0, 0.0, 0.0]),
                        velocity: Vec3([0.0, -0.5, 0.0]),
                    },
                ),
                PointMassBody::new(
                    MASS_B_ID,
                    PointMassState {
                        radius: 0.1,
                        average_density: 3.0 / (4.0 * std::f64::consts::PI * 0.1_f64.powi(3)),
                        position: Vec3([1.0, 0.0, 0.0]),
                        velocity: Vec3([0.0, 0.5, 0.0]),
                    },
                ),
            ],
        )
        .expect("the authored two-mass POC scene is valid")
    }

    pub fn new(
        settings: GravitySettings,
        initial_masses: Vec<PointMassBody>,
    ) -> Result<Self, PocUniverseError> {
        let mass_sources = MassFieldSources::new(initial_masses.iter().map(PointMassBody::id));
        Self::from_content(PocContent {
            phenomena: PocPhenomena {
                point_masses: initial_masses,
            },
            relations: PocRelations {
                mass_field_sources: mass_sources,
            },
            kernels: PocKernels { gravity: settings },
            classifiers: PocClassifiers {
                orbital: OrbitalClassifierDefinition::default(),
            },
            semantic_states: PocSemanticStates {
                orbital: OrbitalClassification::GravitationalTrajectory,
            },
        })
    }

    /// Build a POC Universe from its typed content categories.
    pub fn from_content(content: PocContent) -> Result<Self, PocUniverseError> {
        validate_initial_configuration(&content)?;
        Ok(Self {
            scale_domains: [POINT_MASS_SCALE],
            content,
        })
    }

    pub fn content(&self) -> &PocContent {
        &self.content
    }

    pub fn scale_domains(&self) -> &[PocScale] {
        &self.scale_domains
    }

    pub fn settings(&self) -> GravitySettings {
        self.content.kernels.gravity
    }

    /// Definition of the POC's orbital classification evidence threshold.
    pub fn orbital_classifier(&self) -> OrbitalClassifierDefinition {
        self.content.classifiers.orbital
    }

    pub fn initial_masses(&self) -> &[PointMassBody] {
        &self.content.phenomena.point_masses
    }

    pub fn initial_semantic_state(&self) -> OrbitalSemanticStateInstance {
        initial_orbital_semantic_state(self.content.semantic_states.orbital.clone())
    }

    /// Replace settings only if the existing authored scene and its initial
    /// Field samples remain valid under them.
    pub fn with_settings(mut self, settings: GravitySettings) -> Result<Self, PocUniverseError> {
        self.content.kernels.gravity = settings;
        validate_initial_configuration(&self.content)?;
        Ok(self)
    }

    /// Replace the classifier configuration authored by this gravity POC.
    pub fn with_orbital_classifier(mut self, classifier: OrbitalClassifierDefinition) -> Self {
        self.content.classifiers.orbital = classifier;
        self
    }

    /// Replace the source Phenomena selected for the POC's Mass Field.
    pub fn with_mass_sources(
        mut self,
        source_phenomena: impl IntoIterator<Item = PhenomenonId>,
    ) -> Result<Self, PocUniverseError> {
        let source_phenomena = source_phenomena.into_iter().collect::<BTreeSet<_>>();
        let next_sources = MassFieldSources::new(source_phenomena);
        self.content.relations.mass_field_sources = next_sources;
        validate_initial_configuration(&self.content)?;
        Ok(self)
    }

    /// Include or exclude one Phenomenon-derived procedure in the Mass Field.
    ///
    /// The candidate relation is validated against both initial Fields before
    /// it replaces the currently authored relation.
    pub fn set_mass_source(
        &mut self,
        phenomenon: PhenomenonId,
        contributes: bool,
    ) -> Result<bool, PocUniverseError> {
        if !self
            .content
            .phenomena
            .point_masses
            .iter()
            .any(|candidate| candidate.id() == phenomenon)
        {
            return Err(PocUniverseError::UnknownSourcePhenomenon(phenomenon));
        }
        let mut next_sources = self.content.relations.mass_field_sources.clone();
        let changed = next_sources.set(phenomenon, contributes);
        if changed {
            let mut candidate = self.content.clone();
            candidate.relations.mass_field_sources = next_sources;
            validate_initial_configuration(&candidate)?;
            self.content = candidate;
        }
        Ok(changed)
    }

    /// Return the Phenomena that contribute to the POC's mass Field.
    pub fn mass_sources(&self) -> &MassFieldSources {
        &self.content.relations.mass_field_sources
    }

    /// Descriptions selected by this Universe Definition for runtime
    /// inspection. Bevy installation remains an explicit host integration;
    /// these descriptions do not discover or install executable content.
    pub fn inventory(&self) -> DefinitionInventory {
        DefinitionInventory {
            phenomenon_types: vec![PointMass::definition()],
            fields: vec![
                crate::usf_content::fields::mass::MassField::definition(),
                crate::usf_content::fields::gravity::GravitationalField::definition(),
            ],
            kernels: vec![crate::usf_content::kernels::gravity::definition()],
            classifiers: vec![
                crate::usf_content::classifiers::mass::definition(),
                crate::usf_content::classifiers::orbit::OrbitalClassifier::definition(),
            ],
            semantic_states: vec![
                crate::usf_content::semantic_states::orbit::OrbitalClassification::definition(),
            ],
        }
    }
}

impl UniverseComposition for PocUniverseDefinition {
    type Scale = PocScale;
    type InstallError = PocUniverseError;

    fn scale_domains(&self) -> &[Self::Scale] {
        self.scale_domains()
    }

    fn install(&self, seed: u64, world: &mut WorldMut<'_>) -> Result<(), Self::InstallError> {
        crate::execution::install(world, self, seed)
    }
}

fn validate_initial_configuration(content: &PocContent) -> Result<(), PocUniverseError> {
    let settings = content.kernels.gravity;
    let initial_masses = &content.phenomena.point_masses;
    let mass_sources = &content.relations.mass_field_sources;
    if !settings.is_valid() {
        return Err(PocUniverseError::InvalidGravitySettings);
    }
    match gravity::validate_point_masses(initial_masses) {
        Ok(()) => {}
        Err(GravityError::DuplicatePhenomenonId(id)) => {
            return Err(PocUniverseError::DuplicatePhenomenon(id));
        }
        Err(GravityError::InvalidBody(id)) => {
            return Err(PocUniverseError::InvalidPhenomenonState(id));
        }
        Err(_) => unreachable!("PointMassBody validation only returns identity/state errors"),
    }
    if let Some(unknown) = mass_sources.ids().iter().find(|id| {
        !initial_masses
            .iter()
            .any(|phenomenon| phenomenon.id() == **id)
    }) {
        return Err(PocUniverseError::UnknownSourcePhenomenon(*unknown));
    }
    let sources = mass_field_contributions(initial_masses, mass_sources);
    let mass_field = mass_field_from_contributions(sources.iter().copied())
        .map_err(|error| PocUniverseError::InvalidFieldConfiguration(error.into()))?;
    let gravity_field = gravity::GravityKernel
        .evaluate(&gravity::GravityFieldInputs {
            mass: &mass_field,
            gravitational_constant: settings.gravitational_constant,
            softening: Some(settings.softening),
        })
        .map_err(PocUniverseError::InvalidFieldConfiguration)?;
    for phenomenon in initial_masses {
        gravity_field
            .sample(&phenomenon.state().position)
            .map_err(PocUniverseError::InvalidFieldConfiguration)?
            .ok_or(PocUniverseError::InvalidFieldConfiguration(
                GravityError::MissingMassSample,
            ))?;
    }
    if !matches!(
        &content.semantic_states.orbital,
        OrbitalClassification::GravitationalTrajectory
    ) {
        return Err(PocUniverseError::InvalidInitialSemanticState);
    }
    Ok(())
}

impl Default for PocUniverseDefinition {
    fn default() -> Self {
        Self::two_mass_demo()
    }
}
