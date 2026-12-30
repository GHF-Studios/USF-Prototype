use crate::{
    math::Vec3,
    usf_content::gravity::PocGravityScaleContent,
    usf_content::relations::gravity_scale::PocGravityScaleRelation,
    usf_content::{
        fields::mass::MassContribution,
        gravity_model::{GravityError, GravitySettings},
        semantic_states::orbit::OrbitalSemanticStateInstance,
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

/// Relative tolerance for preserving one aggregate/detail mass centre across
/// initial content and accepted runtime transitions.
pub(crate) const GRAVITY_SCALE_RELATION_RELATIVE_TOLERANCE: f64 = 1.0e-9;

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

    pub fn settings_at(&self, scale: PocScale) -> GravitySettings {
        self.scale_content(scale)
            .expect("POC scale domain exists")
            .gravity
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

    /// Metadata for definitions composed anywhere in this Universe. The typed
    /// content groups above are the executable source; this inventory is their
    /// inspection view, not a second registration mechanism. It is flat and
    /// does not claim that a definition is present at every scale.
    pub fn inventory(&self) -> DefinitionInventory {
        let mut inventory = DefinitionInventory::default();
        for scale_content in &self.content.gravity_scales {
            merge_inventory(&mut inventory, scale_content.inventory());
        }
        if let Some(geometry) = &self.content.geometry {
            merge_inventory(&mut inventory, geometry.inventory());
        }
        inventory
    }
}

fn merge_inventory(target: &mut DefinitionInventory, incoming: DefinitionInventory) {
    merge_by_id(
        &mut target.phenomenon_types,
        incoming.phenomenon_types,
        |definition| &definition.id,
    );
    merge_by_id(&mut target.fields, incoming.fields, |definition| {
        &definition.id
    });
    merge_by_id(&mut target.kernels, incoming.kernels, |definition| {
        &definition.id
    });
    merge_by_id(
        &mut target.classifiers,
        incoming.classifiers,
        |definition| &definition.id,
    );
    merge_by_id(
        &mut target.semantic_states,
        incoming.semantic_states,
        |definition| &definition.id,
    );
}

fn merge_by_id<T: PartialEq + std::fmt::Debug>(
    target: &mut Vec<T>,
    incoming: impl IntoIterator<Item = T>,
    id: impl for<'a> Fn(&'a T) -> &'a str,
) {
    // This combines static type descriptors only. Scale-local mechanism
    // configuration is authored separately and is not part of this inventory.
    for definition in incoming {
        if let Some(existing) = target
            .iter()
            .find(|existing| id(existing) == id(&definition))
        {
            assert_eq!(
                existing,
                &definition,
                "definition metadata {} conflicts across POC content buckets",
                id(&definition)
            );
        } else {
            target.push(definition);
        }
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
