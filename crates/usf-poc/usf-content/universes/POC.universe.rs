use crate::{
    math::Vec3,
    usf_content::relations::gravity_scale::PocGravityScaleRelation,
    usf_content::{
        classifiers::orbit::OrbitalClassifierDefinition,
        fields::mass::{MassContribution, MassField},
        gravity_model::{GravityError, GravitySettings},
        kernels::{
            gravity::GravityKernel, kepler_pair_evolution::KeplerPairEvolutionKernel,
            n_body_gravity::NBodyGravityKernel, scale_gravity::ScaleGravityKernel,
        },
        phenomena::point_mass::PointMass,
        semantic_states::{
            orbit::{OrbitalClassification, OrbitalSemanticStateInstance},
            spherical_mass,
        },
    },
};
use usf_core::definition::DefinitionInventory;
use usf_core::phenomenon::PhenomenonId;

#[path = "POC.validation.rs"]
mod validation;
pub use crate::usf_content::scales::{
    PocScale, PocScaleDomain, PocScaleMembership, ScaleSpacetime, POC_SCALE,
};

/// Homogeneous authored categories for the POC Universe.
#[derive(Clone, Debug, PartialEq)]
pub struct PocContent {
    /// Canonical host-time interval advanced by one accepted POC transition.
    /// Each scale maps this interval into its own local clock and may use a
    /// distinct solver substep count.
    pub canonical_step: f64,
    /// Unit used by the canonical host clock and `canonical_step`.
    pub canonical_time_unit: &'static str,
    /// Shared scale topology, independent of domain-specific content.
    pub scale_domains: Vec<PocScaleDomain>,
    /// Scale selected when a runtime observer asks for `Default`.
    pub default_scale: PocScale,
    /// Optional gravity-authored content buckets, keyed by their shared scale domain.
    pub gravity_scales: Vec<PocGravityScaleContent>,
    /// Optional geometry authored within this same POC Universe.
    pub geometry: Option<crate::usf_content::scenarios::cubes::CubeContent>,
    /// Gravity-specific aggregate/detail mappings. Geometry has its own relation types.
    pub gravity_scale_relations: Vec<PocGravityScaleRelation>,
}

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

/// Relative tolerance for preserving one aggregate/detail mass centre across
/// initial content and accepted runtime transitions.
pub(crate) const GRAVITY_SCALE_RELATION_RELATIVE_TOLERANCE: f64 = 1.0e-9;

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

/// Validated content definition for one POC Universe.
#[derive(Clone, Debug, PartialEq)]
pub struct PocUniverseDefinition {
    scale_domains: Vec<PocScale>,
    content: PocContent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PocUniverseError {
    InvalidGravitySettings,
    InvalidInitialSemanticState,
    DuplicateMassProcedure(PhenomenonId),
    DuplicatePhenomenonId(PhenomenonId),
    InvalidMassProcedure(PhenomenonId),
    EmptyPhenomenonName(PhenomenonId),
    InvalidFieldConfiguration(GravityError),
    EmptyScaleDomains,
    InvalidCanonicalStep,
    InvalidCanonicalTimeUnit,
    DuplicateScaleDomain(PocScale),
    UndeclaredDefaultScale(PocScale),
    MissingParentScale(PocScale),
    CyclicScaleHierarchy(PocScale),
    InvalidScaleSpacetime(PocScale),
    UndeclaredGravityScale(PocScale),
    DuplicateGravityScale(PocScale),
    MissingScaleGravityKernel(PocScale),
    InvalidGeometry(&'static str),
    InvalidScaleRelation,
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
            Self::DuplicatePhenomenonId(id) => {
                write!(formatter, "duplicate POC Phenomenon identity {}", id.get())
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
            Self::EmptyScaleDomains => formatter.write_str("Universe has no scale domains"),
            Self::InvalidCanonicalStep => {
                formatter.write_str("canonical host step must be finite and positive")
            }
            Self::InvalidCanonicalTimeUnit => {
                formatter.write_str("canonical time unit must not be empty")
            }
            Self::DuplicateScaleDomain(scale) => {
                write!(formatter, "duplicate POC scale domain {}", scale.label())
            }
            Self::UndeclaredDefaultScale(scale) => write!(
                formatter,
                "default POC scale {} is not declared in the Universe",
                scale.label()
            ),
            Self::MissingParentScale(scale) => {
                write!(
                    formatter,
                    "POC scale {} refers to a missing parent",
                    scale.label()
                )
            }
            Self::CyclicScaleHierarchy(scale) => {
                write!(
                    formatter,
                    "POC scale hierarchy contains a cycle at {}",
                    scale.label()
                )
            }
            Self::InvalidScaleSpacetime(scale) => {
                write!(
                    formatter,
                    "invalid spacetime mapping for POC scale {}",
                    scale.label()
                )
            }
            Self::UndeclaredGravityScale(scale) => write!(
                formatter,
                "gravity content refers to undeclared POC scale {}",
                scale.label()
            ),
            Self::DuplicateGravityScale(scale) => write!(
                formatter,
                "gravity content is duplicated for POC scale {}",
                scale.label()
            ),
            Self::MissingScaleGravityKernel(scale) => write!(
                formatter,
                "POC gravity relation targets scale {} without a composed ScaleGravityKernel",
                scale.label()
            ),
            Self::InvalidGeometry(reason) => {
                write!(formatter, "invalid geometry content: {reason}")
            }
            Self::InvalidScaleRelation => {
                formatter.write_str("invalid aggregate-to-detail scale relation")
            }
        }
    }
}

impl std::error::Error for PocUniverseError {}

impl PocUniverseDefinition {
    pub fn from_content(content: PocContent) -> Result<Self, PocUniverseError> {
        validation::validate_initial_configuration(&content)?;
        let mut scale_domains = content
            .scale_domains
            .iter()
            .map(|domain| domain.scale)
            .collect::<Vec<_>>();
        scale_domains.sort_by_key(|scale| validation::scale_depth(&content, *scale));
        Ok(Self {
            scale_domains,
            content,
        })
    }

    pub fn content(&self) -> &PocContent {
        &self.content
    }

    pub fn scale_domains(&self) -> &[PocScale] {
        &self.scale_domains
    }

    pub fn default_scale(&self) -> PocScale {
        self.content.default_scale
    }

    pub fn scale_domain(&self, scale: PocScale) -> Option<&PocScaleDomain> {
        self.content
            .scale_domains
            .iter()
            .find(|domain| domain.scale == scale)
    }

    /// Scale domains with authored gravity content, in the same validated
    /// parent-before-child order used by the shared topology.
    pub fn gravity_scale_domains(&self) -> impl Iterator<Item = PocScale> + '_ {
        self.scale_domains
            .iter()
            .copied()
            .filter(|scale| self.scale_content(*scale).is_some())
    }

    pub fn gravity_scale_relations(&self) -> &[PocGravityScaleRelation] {
        &self.content.gravity_scale_relations
    }

    pub fn scale_content(&self, scale: PocScale) -> Option<&PocGravityScaleContent> {
        self.content
            .gravity_scales
            .iter()
            .find(|content| content.scale == scale)
    }

    pub fn initial_mass_procedures(&self) -> Vec<MassContribution> {
        self.initial_mass_procedures_at(self.default_scale())
    }

    pub fn initial_mass_procedures_at(&self, scale: PocScale) -> Vec<MassContribution> {
        self.scale_content(scale)
            .into_iter()
            .flat_map(|content| {
                content.fields.mass.iter().copied().chain(
                    content
                        .phenomena
                        .spherical_mass_creations
                        .iter()
                        .map(|creation| creation.procedure),
                )
            })
            .collect()
    }

    pub fn initial_phenomenon_name(&self, id: PhenomenonId) -> Option<&str> {
        self.content.gravity_scales.iter().find_map(|content| {
            content
                .phenomena
                .spherical_mass_creations
                .iter()
                .find(|creation| creation.procedure.identity == id)
                .map(|creation| creation.name.as_str())
        })
    }

    pub fn settings(&self) -> GravitySettings {
        self.settings_at(self.default_scale())
    }

    pub fn settings_at(&self, scale: PocScale) -> GravitySettings {
        self.scale_content(scale)
            .expect("POC scale domain exists")
            .gravity
    }

    pub fn mass_classifier(&self) -> crate::usf_content::classifiers::mass::MassClassifier {
        self.mass_classifier_at(self.default_scale())
    }

    pub fn mass_classifier_at(
        &self,
        scale: PocScale,
    ) -> crate::usf_content::classifiers::mass::MassClassifier {
        self.scale_content(scale)
            .expect("POC scale domain exists")
            .classifiers
            .mass
            .clone()
    }

    pub fn orbital_classifier(&self) -> OrbitalClassifierDefinition {
        self.orbital_classifier_at(self.default_scale())
    }

    pub fn orbital_classifier_at(&self, scale: PocScale) -> OrbitalClassifierDefinition {
        self.scale_content(scale)
            .expect("POC scale domain exists")
            .classifiers
            .orbital
    }

    pub fn initial_semantic_state_at(&self, scale: PocScale) -> OrbitalSemanticStateInstance {
        crate::usf_content::semantic_states::orbit::initial_orbital_semantic_state_at(
            scale.label(),
            self.scale_content(scale)
                .expect("POC scale domain exists")
                .semantic_states
                .orbital
                .clone(),
        )
    }

    /// Metadata for the concrete mechanisms composed into this definition.
    /// The typed content groups above are the executable source; this inventory
    /// is their inspection view, not a second registration mechanism.
    pub fn inventory(&self) -> DefinitionInventory {
        let mut inventory = DefinitionInventory::default();
        if !self.content.gravity_scales.is_empty() {
            inventory.phenomenon_types.push(PointMass::definition());
            inventory.fields.extend([
                MassField::definition(),
                crate::usf_content::fields::gravity::GravitationalField::definition(),
            ]);
            inventory.kernels.extend([
                crate::usf_content::kernels::gravity::definition(),
                crate::usf_content::kernels::n_body_gravity::definition(),
                crate::usf_content::kernels::kepler_pair_evolution::definition(),
            ]);
            if self
                .content
                .gravity_scales
                .iter()
                .any(|scale| scale.kernels.relate_scale.is_some())
            {
                inventory.kernels.push(ScaleGravityKernel::definition());
            }
            inventory.classifiers.extend([
                crate::usf_content::classifiers::mass::definition(),
                crate::usf_content::classifiers::orbit::OrbitalClassifier::definition(),
            ]);
            inventory.semantic_states.extend([
                spherical_mass::definition(),
                crate::usf_content::semantic_states::orbit::OrbitalClassification::definition(),
            ]);
        }
        if let Some(geometry) = &self.content.geometry {
            let geometry = geometry.inventory();
            inventory.phenomenon_types.extend(geometry.phenomenon_types);
            inventory.fields.extend(geometry.fields);
            inventory.kernels.extend(geometry.kernels);
            inventory.classifiers.extend(geometry.classifiers);
            inventory.semantic_states.extend(geometry.semantic_states);
        }
        inventory
    }
}

pub(crate) fn relative_balance_error(weighted_sum: Vec3, moment: f64) -> f64 {
    let residual = weighted_sum.magnitude();
    if !residual.is_finite() || !moment.is_finite() || moment < 0.0 {
        f64::INFINITY
    } else if moment == 0.0 {
        if residual == 0.0 {
            0.0
        } else {
            f64::INFINITY
        }
    } else {
        residual / moment
    }
}
