use crate::{
    math::Vec3,
    usf_content::{
        classifiers::orbit::OrbitalClassifierDefinition,
        fields::mass::{MassContribution, MassField},
        kernels::gravity::{self, GravityError, GravitySettings},
        phenomena::point_mass::{MASS_A_ID, MASS_B_ID, PointMass},
        semantic_states::{
            orbit::{
                OrbitalClassification, OrbitalSemanticStateInstance, initial_orbital_semantic_state,
            },
            spherical_mass,
        },
    },
};
use std::collections::BTreeSet;
use usf_core::definition::DefinitionInventory;
use usf_core::{
    classifier::Classifier, field::FieldRead, kernel::Kernel, phenomenon::PhenomenonId,
};
use usf_ecs::WorldMut;
use usf_ecs::semantic::UniverseComposition;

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

pub const MASS_SCALE: PocScale = PocScale::new(0);

/// Homogeneous authored categories for the POC Universe.
#[derive(Clone, Debug, PartialEq)]
pub struct PocContent {
    pub fields: PocFields,
    pub phenomena: PocPhenomena,
    pub kernels: PocKernels,
    pub classifiers: PocClassifiers,
    pub semantic_states: PocSemanticStates,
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

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PocKernels {
    pub gravity: GravitySettings,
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

/// Validated content definition for one POC Universe.
#[derive(Clone, Debug, PartialEq)]
pub struct PocUniverseDefinition {
    scale_domains: [PocScale; 1],
    content: PocContent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PocUniverseError {
    InvalidGravitySettings,
    InvalidInitialSemanticState,
    DuplicateMassProcedure(PhenomenonId),
    InvalidMassProcedure(PhenomenonId),
    EmptyPhenomenonName(PhenomenonId),
    InvalidFieldConfiguration(GravityError),
}

impl std::fmt::Display for PocUniverseError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidGravitySettings => formatter.write_str("invalid gravity settings"),
            Self::InvalidInitialSemanticState => {
                formatter.write_str("invalid initial orbital Semantic State")
            }
            Self::DuplicateMassProcedure(id) => {
                write!(formatter, "duplicate mass procedure identity {}", id.get())
            }
            Self::InvalidMassProcedure(id) => {
                write!(formatter, "invalid initial mass procedure {}", id.get())
            }
            Self::EmptyPhenomenonName(id) => {
                write!(formatter, "empty authored Phenomenon name for {}", id.get())
            }
            Self::InvalidFieldConfiguration(error) => {
                write!(formatter, "invalid initial mass/gravity Field: {error:?}")
            }
        }
    }
}

impl std::error::Error for PocUniverseError {}

impl PocUniverseDefinition {
    /// Two explicit rich creations initialize the same identity in all three
    /// layers. Their Mass Field procedures are still classified at install.
    pub fn two_mass_demo() -> Self {
        let density = 3.0 / (4.0 * std::f64::consts::PI * 0.1_f64.powi(3));
        Self::from_content(PocContent {
            fields: PocFields {
                mass_baseline_density: 0.0,
                gravity_baseline_acceleration: Vec3([0.0; 3]),
                mass: Vec::new(),
            },
            phenomena: PocPhenomena {
                spherical_mass_creations: vec![
                    SphericalMassCreation {
                        name: "Mass A".into(),
                        procedure: MassContribution {
                            identity: MASS_A_ID,
                            position: Vec3([-1.0, 0.0, 0.0]),
                            velocity: Vec3([0.0, -0.5, 0.0]),
                            radius: 0.1,
                            average_density: density,
                        },
                    },
                    SphericalMassCreation {
                        name: "Mass B".into(),
                        procedure: MassContribution {
                            identity: MASS_B_ID,
                            position: Vec3([1.0, 0.0, 0.0]),
                            velocity: Vec3([0.0, 0.5, 0.0]),
                            radius: 0.1,
                            average_density: density,
                        },
                    },
                ],
            },
            kernels: PocKernels {
                gravity: GravitySettings::default(),
            },
            classifiers: PocClassifiers {
                mass: Default::default(),
                orbital: OrbitalClassifierDefinition::default(),
            },
            semantic_states: PocSemanticStates {
                orbital: OrbitalClassification::GravitationalTrajectory,
            },
        })
        .expect("the authored two-creation POC scene is valid")
    }

    pub fn new(
        settings: GravitySettings,
        mass_procedures: Vec<MassContribution>,
    ) -> Result<Self, PocUniverseError> {
        Self::from_content(PocContent {
            fields: PocFields {
                mass_baseline_density: 0.0,
                gravity_baseline_acceleration: Vec3([0.0; 3]),
                mass: mass_procedures,
            },
            phenomena: PocPhenomena::default(),
            kernels: PocKernels { gravity: settings },
            classifiers: PocClassifiers {
                mass: Default::default(),
                orbital: OrbitalClassifierDefinition::default(),
            },
            semantic_states: PocSemanticStates {
                orbital: OrbitalClassification::GravitationalTrajectory,
            },
        })
    }

    pub fn from_content(content: PocContent) -> Result<Self, PocUniverseError> {
        validate_initial_configuration(&content)?;
        Ok(Self {
            scale_domains: [MASS_SCALE],
            content,
        })
    }

    pub fn content(&self) -> &PocContent {
        &self.content
    }

    pub fn scale_domains(&self) -> &[PocScale] {
        &self.scale_domains
    }

    pub fn initial_mass_procedures(&self) -> Vec<MassContribution> {
        self.content
            .fields
            .mass
            .iter()
            .copied()
            .chain(
                self.content
                    .phenomena
                    .spherical_mass_creations
                    .iter()
                    .map(|creation| creation.procedure),
            )
            .collect()
    }

    pub fn initial_phenomenon_name(&self, id: PhenomenonId) -> Option<&str> {
        self.content
            .phenomena
            .spherical_mass_creations
            .iter()
            .find(|creation| creation.procedure.identity == id)
            .map(|creation| creation.name.as_str())
    }

    pub fn settings(&self) -> GravitySettings {
        self.content.kernels.gravity
    }

    pub fn mass_classifier(&self) -> crate::usf_content::classifiers::mass::MassClassifier {
        self.content.classifiers.mass.clone()
    }

    pub fn orbital_classifier(&self) -> OrbitalClassifierDefinition {
        self.content.classifiers.orbital
    }

    pub fn initial_semantic_state(&self) -> OrbitalSemanticStateInstance {
        initial_orbital_semantic_state(self.content.semantic_states.orbital.clone())
    }

    pub fn with_settings(mut self, settings: GravitySettings) -> Result<Self, PocUniverseError> {
        self.content.kernels.gravity = settings;
        validate_initial_configuration(&self.content)?;
        Ok(self)
    }

    pub fn with_orbital_classifier(mut self, classifier: OrbitalClassifierDefinition) -> Self {
        self.content.classifiers.orbital = classifier;
        self
    }

    /// Descriptions and install behavior both derive from these same named
    /// POC content categories.
    pub fn inventory(&self) -> DefinitionInventory {
        DefinitionInventory {
            phenomenon_types: vec![PointMass::definition()],
            fields: vec![
                MassField::definition(),
                crate::usf_content::fields::gravity::GravitationalField::definition(),
            ],
            kernels: vec![crate::usf_content::kernels::gravity::definition()],
            classifiers: vec![
                crate::usf_content::classifiers::mass::definition(),
                crate::usf_content::classifiers::orbit::OrbitalClassifier::definition(),
            ],
            semantic_states: vec![
                spherical_mass::definition(),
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
        crate::ecs_integration::install(world, self, seed)
    }
}

fn validate_initial_configuration(content: &PocContent) -> Result<(), PocUniverseError> {
    let settings = content.kernels.gravity;
    if !settings.is_valid() {
        return Err(PocUniverseError::InvalidGravitySettings);
    }

    let mass_procedures = content
        .fields
        .mass
        .iter()
        .copied()
        .chain(
            content
                .phenomena
                .spherical_mass_creations
                .iter()
                .map(|creation| creation.procedure),
        )
        .collect::<Vec<_>>();
    let mut ids = BTreeSet::new();
    let mut classifier = content.classifiers.mass.clone();
    for procedure in &mass_procedures {
        if !ids.insert(procedure.identity) {
            return Err(PocUniverseError::DuplicateMassProcedure(procedure.identity));
        }
        if !procedure.is_valid() || classifier.classify(procedure).is_none() {
            return Err(PocUniverseError::InvalidMassProcedure(procedure.identity));
        }
    }
    for creation in &content.phenomena.spherical_mass_creations {
        if creation.name.trim().is_empty() {
            return Err(PocUniverseError::EmptyPhenomenonName(
                creation.procedure.identity,
            ));
        }
    }

    let mass_field = MassField::with_baseline(
        content.fields.mass_baseline_density,
        mass_procedures.clone(),
    )
    .map_err(|error| PocUniverseError::InvalidFieldConfiguration(error.into()))?;
    let mass = usf_core::field::FieldInstance::new(
        usf_core::field::FieldId::new(MassField::DEFINITION_ID),
        mass_field,
    );
    let gravity_field = gravity::GravityKernel
        .evaluate(&gravity::GravityFieldInputs {
            mass: &mass,
            baseline_acceleration: content.fields.gravity_baseline_acceleration,
            gravitational_constant: settings.gravitational_constant,
            softening: Some(settings.softening),
        })
        .map_err(PocUniverseError::InvalidFieldConfiguration)?;

    for procedure in &mass_procedures {
        gravity_field
            .sample(&procedure.position)
            .map_err(PocUniverseError::InvalidFieldConfiguration)?
            .ok_or(PocUniverseError::InvalidFieldConfiguration(
                GravityError::MissingMassSample,
            ))?;
    }

    if content.semantic_states.orbital != OrbitalClassification::GravitationalTrajectory {
        return Err(PocUniverseError::InvalidInitialSemanticState);
    }
    Ok(())
}

impl Default for PocUniverseDefinition {
    fn default() -> Self {
        Self::two_mass_demo()
    }
}
