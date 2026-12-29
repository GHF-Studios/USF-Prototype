use crate::spacetime::{
    CanonicalPosition, CanonicalTime, LocalPosition, LocalTime, SpacetimeMap, TimeDifferential,
};
use crate::{
    math::Vec3,
    usf_content::{
        classifiers::orbit::OrbitalClassifierDefinition,
        fields::mass::{MassContribution, MassField},
        kernels::gravity::{self, GravityError, GravitySettings},
        phenomena::point_mass::PointMass,
        semantic_states::{
            orbit::{OrbitalClassification, OrbitalSemanticStateInstance},
            spherical_mass,
        },
    },
};
use std::collections::BTreeSet;
use usf_core::definition::DefinitionInventory;
use usf_core::{classifier::Classifier, field::Field, kernel::Kernel, phenomenon::PhenomenonId};
use usf_ecs::Component;

/// A POC-declared scale identity. Core gives this value no spatial or
/// scheduling interpretation; content chooses its label and meaning.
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

pub const POC_SCALE: PocScale = PocScale::new(0);

/// Associates one hosted POC participant with the authored scale domain that
/// owns its state. This is POC content semantics, not an ECS scheduling hint.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct PocScaleMembership(pub PocScale);

/// Shared identity and coordinate context for one authored POC scale domain.
/// Domain ancestry and spacetime mapping are independent of the content hosted
/// there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PocScaleDomain {
    pub scale: PocScale,
    pub parent: Option<PocScale>,
    pub spacetime: ScaleSpacetime,
}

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
    /// Optional gravity-authored content buckets, keyed by their shared scale domain.
    pub gravity_scales: Vec<PocGravityScaleContent>,
    /// Explicit aggregate-to-detail representation links across domains.
    pub scale_relations: Vec<PocScaleRelation>,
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
}

/// Authored local clock and local length coordinates for one scale.
///
/// `local_time = local_epoch + r0 * dt + 0.5 * rate_acceleration * dt²`, where
/// `r0 = clock_unit_scale * semantic_time_rate` and `dt` is canonical time
/// since `canonical_epoch`. The map must remain strictly monotone over each
/// accepted simulation step.
/// `clock_unit_scale` converts canonical clock units to local clock units;
/// `semantic_time_rate` then changes how quickly the local domain progresses.
/// This semantic rate is not relativistic proper time. In the current POC,
/// the clock schedules local-domain evolution; cross-scale gravity does not
/// yet transform accelerations as an exact coordinate change. `spatial_unit`
/// is the canonical length represented by one local coordinate unit. These
/// mappings do not assert physical curvature.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScaleSpacetime {
    pub canonical_epoch: f64,
    pub local_epoch: f64,
    /// Local time units per canonical time unit (for example seconds/day).
    pub clock_unit_scale: f64,
    /// Dimensionless authored semantic-time progression relative to unit conversion.
    pub semantic_time_rate: f64,
    /// Change in local clock rate per canonical time unit. Zero is affine time.
    pub local_time_rate_acceleration: f64,
    pub spatial_unit: f64,
    /// Name of the local coordinate unit (for example `km`).
    pub spatial_unit_name: &'static str,
    /// Name of the local clock unit (for example `s`).
    pub time_unit_name: &'static str,
    /// Number of local solver substeps for one canonical POC transition.
    pub solver_substeps: u32,
}

impl ScaleSpacetime {
    pub const IDENTITY: Self = Self {
        canonical_epoch: 0.0,
        local_epoch: 0.0,
        clock_unit_scale: 1.0,
        semantic_time_rate: 1.0,
        local_time_rate_acceleration: 0.0,
        spatial_unit: 1.0,
        spatial_unit_name: "world unit",
        time_unit_name: "canonical time unit",
        solver_substeps: 1,
    };

    pub fn is_valid(self) -> bool {
        self.canonical_epoch.is_finite()
            && self.local_epoch.is_finite()
            && self.clock_unit_scale.is_finite()
            && self.clock_unit_scale > 0.0
            && self.semantic_time_rate.is_finite()
            && self.semantic_time_rate > 0.0
            && self.local_time_rate_acceleration.is_finite()
            && self.local_time_rate().is_finite()
            && self.spatial_unit.is_finite()
            && self.spatial_unit > 0.0
            && self.solver_substeps > 0
    }

    pub fn local_time(self, canonical_time: f64) -> Option<f64> {
        if !self.is_valid() || !canonical_time.is_finite() {
            return None;
        }
        let elapsed = canonical_time - self.canonical_epoch;
        let rate = self.local_time_rate_at(canonical_time);
        let mapped = self.local_epoch
            + self.local_time_rate() * elapsed
            + 0.5 * self.local_time_rate_acceleration * elapsed * elapsed;
        (rate.is_finite() && rate > 0.0 && mapped.is_finite()).then_some(mapped)
    }

    pub fn canonical_time(self, local_time: f64) -> Option<f64> {
        if !self.is_valid() || !local_time.is_finite() {
            return None;
        }
        let elapsed_local = local_time - self.local_epoch;
        let elapsed_canonical = if self.local_time_rate_acceleration == 0.0 {
            elapsed_local / self.local_time_rate()
        } else {
            let discriminant = self.local_time_rate().powi(2)
                + 2.0 * self.local_time_rate_acceleration * elapsed_local;
            if !discriminant.is_finite() || discriminant < 0.0 {
                return None;
            }
            2.0 * elapsed_local / (self.local_time_rate() + discriminant.sqrt())
        };
        let canonical = self.canonical_epoch + elapsed_canonical;
        self.local_time_rate_at(canonical)
            .is_finite()
            .then_some(canonical)
            .filter(|_| self.local_time_rate_at(canonical) > 0.0)
    }

    /// Local clock units advanced per canonical clock unit at the authored epoch.
    pub fn local_time_rate(self) -> f64 {
        self.clock_unit_scale * self.semantic_time_rate
    }

    /// Instantaneous derivative `d(local_time)/d(canonical_time)`.
    pub fn local_time_rate_at(self, canonical_time: f64) -> f64 {
        self.local_time_rate()
            + self.local_time_rate_acceleration * (canonical_time - self.canonical_epoch)
    }

    /// Local clock duration over a canonical interval. Rejects intervals that
    /// cross a zero-rate turning point or reverse the authored time direction.
    pub fn local_duration(self, canonical_start: f64, canonical_end: f64) -> Option<f64> {
        if !self.is_valid() || canonical_end <= canonical_start {
            return None;
        }
        let start_rate = self.local_time_rate_at(canonical_start);
        let end_rate = self.local_time_rate_at(canonical_end);
        if !start_rate.is_finite() || !end_rate.is_finite() || start_rate <= 0.0 || end_rate <= 0.0
        {
            return None;
        }
        let duration = self.local_time(canonical_end)? - self.local_time(canonical_start)?;
        (duration.is_finite() && duration > 0.0).then_some(duration)
    }
}

/// A scale's configured chart is also the first concrete USF-POC use of the
/// coordinate-map contract. It changes units and clocks, while leaving
/// metric geometry Euclidean and the chart origin fixed. Time can be nonlinear
/// in canonical time while remaining monotone over every accepted step.
impl SpacetimeMap for ScaleSpacetime {
    fn map_time(&self, canonical: CanonicalTime) -> TimeDifferential {
        TimeDifferential {
            local_time: LocalTime(self.local_time(canonical.0).unwrap_or(f64::NAN)),
            rate: self.local_time_rate_at(canonical.0),
            rate_acceleration: self.local_time_rate_acceleration,
        }
    }

    fn map_position(&self, at: LocalPosition, _time: LocalTime) -> CanonicalPosition {
        CanonicalPosition(at.0.scale(self.spatial_unit))
    }

    fn map_spatial_tangent(&self, _at: LocalPosition, _time: LocalTime, tangent: Vec3) -> Vec3 {
        tangent.scale(self.spatial_unit)
    }

    fn spatial_curvature(&self, _at: LocalPosition, _time: LocalTime, _direction: Vec3) -> Vec3 {
        Vec3([0.0; 3])
    }

    fn mixed_position_time(&self, _at: LocalPosition, _time: LocalTime, _direction: Vec3) -> Vec3 {
        Vec3([0.0; 3])
    }

    fn frame_acceleration(&self, _at: LocalPosition, _time: LocalTime) -> Vec3 {
        Vec3([0.0; 3])
    }

    fn frame_velocity(&self, _at: LocalPosition, _time: LocalTime) -> Vec3 {
        Vec3([0.0; 3])
    }
}

/// A coarse Phenomenon represented by a set of finer-scale Phenomena.
#[derive(Clone, Debug, PartialEq)]
pub struct PocScaleRelation {
    pub aggregate_scale: PocScale,
    pub aggregate: PhenomenonId,
    pub detail_scale: PocScale,
    /// Orthonormal detail-chart axes expressed in canonical coordinates.
    /// The aggregate Phenomenon supplies the moving origin; this basis supplies
    /// the static orientation of the detail chart relative to that origin.
    /// Geometry and translation are still authored by content; this first
    /// mapping is a rigid Euclidean chart relation.
    pub detail_basis_in_canonical: [Vec3; 3],
    pub members: Vec<PhenomenonId>,
}

impl PocScaleRelation {
    /// Maps a vector from the aggregate frame into the detail chart's axes.
    pub fn canonical_to_detail_vector(&self, vector: Vec3) -> Vec3 {
        Vec3(self.detail_basis_in_canonical.map(|axis| dot(vector, axis)))
    }

    /// Maps a vector from the detail chart's axes into the aggregate frame.
    pub fn detail_to_canonical_vector(&self, vector: Vec3) -> Vec3 {
        self.detail_basis_in_canonical[0]
            .scale(vector.0[0])
            .add(self.detail_basis_in_canonical[1].scale(vector.0[1]))
            .add(self.detail_basis_in_canonical[2].scale(vector.0[2]))
    }

    pub fn has_valid_detail_basis(&self) -> bool {
        let [x, y, z] = self.detail_basis_in_canonical;
        let tolerance = 1.0e-12;
        x.is_finite()
            && y.is_finite()
            && z.is_finite()
            && (x.magnitude() - 1.0).abs() <= tolerance
            && (y.magnitude() - 1.0).abs() <= tolerance
            && (z.magnitude() - 1.0).abs() <= tolerance
            && dot(x, y).abs() <= tolerance
            && dot(y, z).abs() <= tolerance
            && dot(z, x).abs() <= tolerance
            && dot(cross(x, y), z) > 1.0 - tolerance
    }
}

fn dot(left: Vec3, right: Vec3) -> f64 {
    left.0[0] * right.0[0] + left.0[1] * right.0[1] + left.0[2] * right.0[2]
}

fn cross(left: Vec3, right: Vec3) -> Vec3 {
    Vec3([
        left.0[1] * right.0[2] - left.0[2] * right.0[1],
        left.0[2] * right.0[0] - left.0[0] * right.0[2],
        left.0[0] * right.0[1] - left.0[1] * right.0[0],
    ])
}

/// Relative tolerance for preserving one aggregate/detail mass centre across
/// initial content and accepted runtime transitions.
pub(crate) const SCALE_RELATION_RELATIVE_TOLERANCE: f64 = 1.0e-9;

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
    InvalidMassProcedure(PhenomenonId),
    EmptyPhenomenonName(PhenomenonId),
    InvalidFieldConfiguration(GravityError),
    EmptyScaleDomains,
    InvalidCanonicalStep,
    InvalidCanonicalTimeUnit,
    DuplicateScaleDomain(PocScale),
    MissingParentScale(PocScale),
    CyclicScaleHierarchy(PocScale),
    InvalidScaleSpacetime(PocScale),
    UndeclaredGravityScale(PocScale),
    DuplicateGravityScale(PocScale),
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
            Self::InvalidScaleRelation => {
                formatter.write_str("invalid aggregate-to-detail scale relation")
            }
        }
    }
}

impl std::error::Error for PocUniverseError {}

impl PocUniverseDefinition {
    pub fn from_content(content: PocContent) -> Result<Self, PocUniverseError> {
        validate_initial_configuration(&content)?;
        let mut scale_domains = content
            .scale_domains
            .iter()
            .map(|domain| domain.scale)
            .collect::<Vec<_>>();
        scale_domains.sort_by_key(|scale| scale_depth(&content, *scale));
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

    pub fn scale_relations(&self) -> &[PocScaleRelation] {
        &self.content.scale_relations
    }

    pub fn scale_content(&self, scale: PocScale) -> Option<&PocGravityScaleContent> {
        self.content
            .gravity_scales
            .iter()
            .find(|content| content.scale == scale)
    }

    pub fn initial_mass_procedures(&self) -> Vec<MassContribution> {
        self.initial_mass_procedures_at(POC_SCALE)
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
        self.settings_at(POC_SCALE)
    }

    pub fn settings_at(&self, scale: PocScale) -> GravitySettings {
        self.scale_content(scale)
            .expect("POC scale domain exists")
            .gravity
    }

    pub fn mass_classifier(&self) -> crate::usf_content::classifiers::mass::MassClassifier {
        self.mass_classifier_at(POC_SCALE)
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
        self.orbital_classifier_at(POC_SCALE)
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

    /// Inspection metadata for the authored POC content types. This does not
    /// register or select executable Kernel instances; the current execution
    /// path is still composed by POC integration code.
    pub fn inventory(&self) -> DefinitionInventory {
        DefinitionInventory {
            phenomenon_types: vec![PointMass::definition()],
            fields: vec![
                MassField::definition(),
                crate::usf_content::fields::gravity::GravitationalField::definition(),
            ],
            kernels: vec![
                crate::usf_content::kernels::gravity::definition(),
                crate::usf_content::kernels::n_body_gravity::definition(),
                crate::usf_content::kernels::kepler_pair_evolution::definition(),
                crate::usf_content::kernels::scale_gravity::ScaleGravityKernel::definition(),
            ],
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

fn validate_initial_configuration(content: &PocContent) -> Result<(), PocUniverseError> {
    if content.scale_domains.is_empty() {
        return Err(PocUniverseError::EmptyScaleDomains);
    }
    if !content.canonical_step.is_finite() || content.canonical_step <= 0.0 {
        return Err(PocUniverseError::InvalidCanonicalStep);
    }
    if content.canonical_time_unit.trim().is_empty() {
        return Err(PocUniverseError::InvalidCanonicalTimeUnit);
    }
    let mut scales = BTreeSet::new();
    let mut identities = BTreeSet::new();
    for domain in &content.scale_domains {
        if !scales.insert(domain.scale) {
            return Err(PocUniverseError::DuplicateScaleDomain(domain.scale));
        }
        if !domain.spacetime.is_valid() {
            return Err(PocUniverseError::InvalidScaleSpacetime(domain.scale));
        }
        if domain.parent.is_some_and(|parent| {
            !content
                .scale_domains
                .iter()
                .any(|candidate| candidate.scale == parent)
        }) {
            return Err(PocUniverseError::MissingParentScale(domain.scale));
        }
        if domain.parent.is_some_and(|parent| parent == domain.scale) {
            return Err(PocUniverseError::CyclicScaleHierarchy(domain.scale));
        }
    }

    let mut gravity_scales = BTreeSet::new();
    for gravity in &content.gravity_scales {
        if !scales.contains(&gravity.scale) {
            return Err(PocUniverseError::UndeclaredGravityScale(gravity.scale));
        }
        if !gravity_scales.insert(gravity.scale) {
            return Err(PocUniverseError::DuplicateGravityScale(gravity.scale));
        }
        validate_scale_content(gravity)?;
        for identity in gravity
            .fields
            .mass
            .iter()
            .map(|procedure| procedure.identity)
            .chain(
                gravity
                    .phenomena
                    .spherical_mass_creations
                    .iter()
                    .map(|creation| creation.procedure.identity),
            )
        {
            if !identities.insert(identity) {
                return Err(PocUniverseError::DuplicateMassProcedure(identity));
            }
        }
    }
    for domain in &content.scale_domains {
        let mut ancestors = BTreeSet::new();
        ancestors.insert(domain.scale);
        let mut ancestor = domain.parent;
        while let Some(scale) = ancestor {
            if !ancestors.insert(scale) {
                return Err(PocUniverseError::CyclicScaleHierarchy(domain.scale));
            }
            ancestor = content
                .scale_domains
                .iter()
                .find(|candidate| candidate.scale == scale)
                .and_then(|candidate| candidate.parent);
        }
    }
    let mut relation_keys = BTreeSet::new();
    let mut detail_domains = BTreeSet::new();
    for relation in &content.scale_relations {
        let members = relation.members.iter().copied().collect::<BTreeSet<_>>();
        let relation_key = (
            relation.aggregate_scale,
            relation.aggregate,
            relation.detail_scale,
        );
        if relation.members.is_empty()
            || members.len() != relation.members.len()
            || !relation_keys.insert(relation_key)
            || !detail_domains.insert(relation.detail_scale)
            || relation.aggregate_scale == relation.detail_scale
            || !relation.has_valid_detail_basis()
            || !content
                .scale_domains
                .iter()
                .any(|scale| scale.scale == relation.aggregate_scale)
            || !content
                .scale_domains
                .iter()
                .any(|scale| scale.scale == relation.detail_scale)
            || !content
                .scale_domains
                .iter()
                .any(|domain| domain.scale == relation.aggregate_scale && domain.parent.is_none())
            || !content.gravity_scales.iter().any(|scale| {
                scale.scale == relation.aggregate_scale
                    && scale
                        .phenomena
                        .spherical_mass_creations
                        .iter()
                        .any(|creation| creation.procedure.identity == relation.aggregate)
            })
            || !content.gravity_scales.iter().any(|scale| {
                scale.scale == relation.detail_scale
                    && relation.members.iter().all(|member| {
                        scale
                            .phenomena
                            .spherical_mass_creations
                            .iter()
                            .any(|creation| creation.procedure.identity == *member)
                    })
            })
            || !content.scale_domains.iter().any(|domain| {
                domain.scale == relation.detail_scale
                    && domain.parent == Some(relation.aggregate_scale)
            })
        {
            return Err(PocUniverseError::InvalidScaleRelation);
        }
    }

    for relation in &content.scale_relations {
        let aggregate = content
            .gravity_scales
            .iter()
            .find(|scale| scale.scale == relation.aggregate_scale)
            .and_then(|scale| {
                scale
                    .phenomena
                    .spherical_mass_creations
                    .iter()
                    .find(|creation| creation.procedure.identity == relation.aggregate)
            })
            .expect("structural scale relation validation found aggregate");
        let detail = content
            .gravity_scales
            .iter()
            .find(|scale| scale.scale == relation.detail_scale)
            .expect("structural scale relation validation found detail domain");

        let mut detail_mass = 0.0;
        let mut weighted_position = Vec3([0.0; 3]);
        let mut weighted_velocity = Vec3([0.0; 3]);
        let mut position_moment = 0.0;
        let mut velocity_moment = 0.0;
        for member in &relation.members {
            let procedure = detail
                .phenomena
                .spherical_mass_creations
                .iter()
                .find(|creation| creation.procedure.identity == *member)
                .expect("structural scale relation validation found each member")
                .procedure;
            let mass = procedure
                .total_mass()
                .expect("mass procedure was validated");
            detail_mass += mass;
            weighted_position = weighted_position.add(procedure.position.scale(mass));
            weighted_velocity = weighted_velocity.add(procedure.velocity.scale(mass));
            position_moment += mass * procedure.position.magnitude();
            velocity_moment += mass * procedure.velocity.magnitude();
        }

        let aggregate_mass = aggregate
            .procedure
            .total_mass()
            .expect("aggregate mass procedure was validated");
        let mass_scale = aggregate_mass.max(detail_mass);
        if !mass_scale.is_finite()
            || mass_scale <= 0.0
            || !detail_mass.is_finite()
            || !weighted_position.is_finite()
            || !weighted_velocity.is_finite()
            || !position_moment.is_finite()
            || !velocity_moment.is_finite()
        {
            return Err(PocUniverseError::InvalidScaleRelation);
        }
        let relative_mass_error = (aggregate_mass - detail_mass).abs() / mass_scale;
        let position_balance = relative_balance_error(weighted_position, position_moment);
        let velocity_balance = relative_balance_error(weighted_velocity, velocity_moment);
        if relative_mass_error > SCALE_RELATION_RELATIVE_TOLERANCE
            || position_balance > SCALE_RELATION_RELATIVE_TOLERANCE
            || velocity_balance > SCALE_RELATION_RELATIVE_TOLERANCE
        {
            return Err(PocUniverseError::InvalidScaleRelation);
        }
    }

    for gravity in &content.gravity_scales {
        let domain = content
            .scale_domains
            .iter()
            .find(|domain| domain.scale == gravity.scale)
            .expect("gravity content scale was validated against shared domains");
        let local_elapsed = gravity.gravity.dt * f64::from(domain.spacetime.solver_substeps);
        let expected_local_elapsed = domain
            .spacetime
            .local_duration(0.0, content.canonical_step)
            .ok_or(PocUniverseError::InvalidScaleSpacetime(gravity.scale))?;
        if !local_elapsed.is_finite()
            || (local_elapsed - expected_local_elapsed).abs()
                > expected_local_elapsed.abs().max(1.0) * 1.0e-12
        {
            return Err(PocUniverseError::InvalidScaleSpacetime(gravity.scale));
        }
    }
    Ok(())
}

/// Relative residual of a mass-weighted centre (or velocity centre) in a
/// detail chart whose origin is authored to follow its aggregate. Normalizing
/// by the sum of magnitudes makes this invariant independent of the scale's
/// length/time units and rejects a common non-zero offset as well as a bad
/// barycentre. A zero moment is valid only when the residual is also zero.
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

fn scale_depth(content: &PocContent, scale: PocScale) -> usize {
    let mut depth = 0;
    let mut cursor = content
        .scale_domains
        .iter()
        .find(|domain| domain.scale == scale)
        .and_then(|domain| domain.parent);
    while let Some(parent) = cursor {
        depth += 1;
        cursor = content
            .scale_domains
            .iter()
            .find(|domain| domain.scale == parent)
            .and_then(|domain| domain.parent);
    }
    depth
}

fn validate_scale_content(content: &PocGravityScaleContent) -> Result<(), PocUniverseError> {
    let settings = content.gravity;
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
            related_scale_mass: &[],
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
