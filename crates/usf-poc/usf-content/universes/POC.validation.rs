use super::{
    relative_balance_error, PocContent, PocScale, PocUniverseError,
    GRAVITY_SCALE_RELATION_RELATIVE_TOLERANCE,
};
use crate::runtime::transition_fields::{prepare_scale_fields, RelatedScaleGravityInput};
use crate::usf_content::gravity::PocGravityScaleContent;
use crate::usf_content::{
    gravity_model::GravityError, semantic_states::orbit::OrbitalClassification,
};
use crate::Vec3;
use std::collections::BTreeSet;
use usf_core::{classifier::Classifier, field::Field};

pub(super) fn validate_initial_configuration(content: &PocContent) -> Result<(), PocUniverseError> {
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
    if !scales.contains(&content.default_scale) {
        return Err(PocUniverseError::UndeclaredDefaultScale(
            content.default_scale,
        ));
    }

    let mut gravity_scales = BTreeSet::new();
    let mut phenomenon_ids = BTreeSet::new();
    for gravity in &content.gravity_scales {
        if !scales.contains(&gravity.scale) {
            return Err(PocUniverseError::UndeclaredGravityScale(gravity.scale));
        }
        if !gravity_scales.insert(gravity.scale) {
            return Err(PocUniverseError::DuplicateGravityScale(gravity.scale));
        }
        validate_scale_content(gravity)?;
        for id in gravity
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
            if !phenomenon_ids.insert(id) {
                return Err(PocUniverseError::DuplicatePhenomenonId(id));
            }
        }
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
    if let Some(geometry) = &content.geometry {
        geometry
            .validate(&content.scale_domains)
            .map_err(PocUniverseError::InvalidGeometry)?;
        if !phenomenon_ids.insert(geometry.root.phenomenon) {
            return Err(PocUniverseError::DuplicatePhenomenonId(
                geometry.root.phenomenon,
            ));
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
    for relation in &content.gravity_scale_relations {
        // A relation is executable only when its detail-scale content authors
        // the mechanism that maps parent procedures into that local chart.
        let detail_has_scale_kernel = content.gravity_scales.iter().any(|scale| {
            scale.scale == relation.detail_scale && scale.kernels.relate_scale.is_some()
        });
        if !detail_has_scale_kernel {
            return Err(PocUniverseError::MissingScaleGravityKernel(
                relation.detail_scale,
            ));
        }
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

    for relation in &content.gravity_scale_relations {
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
            weighted_position = weighted_position.add(procedure.position.from_origin().scale(mass));
            weighted_velocity = weighted_velocity.add(procedure.velocity.scale(mass));
            position_moment += mass * procedure.position.from_origin().magnitude();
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
        if relative_mass_error > GRAVITY_SCALE_RELATION_RELATIVE_TOLERANCE
            || position_balance > GRAVITY_SCALE_RELATION_RELATIVE_TOLERANCE
            || velocity_balance > GRAVITY_SCALE_RELATION_RELATIVE_TOLERANCE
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
    validate_initial_fields(content)?;
    Ok(())
}

/// Relative residual of a mass-weighted centre (or velocity centre) in a
/// detail chart whose origin is authored to follow its aggregate. Normalizing
/// by the sum of magnitudes makes this invariant independent of the scale's
/// length/time units and rejects a common non-zero offset as well as a bad
/// barycentre. A zero moment is valid only when the residual is also zero.
pub(super) fn scale_depth(content: &PocContent, scale: PocScale) -> usize {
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

    let mass_procedures = content.initial_mass_procedures().collect::<Vec<_>>();
    let mut ids = BTreeSet::new();
    let mut classifier = content.classifiers.mass;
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

    if content.semantic_states.orbital != OrbitalClassification::GravitationalTrajectory {
        return Err(PocUniverseError::InvalidInitialSemanticState);
    }
    Ok(())
}

/// Validate the same startup Field candidates that installation publishes,
/// including parent procedures mapped into related detail scales. This keeps
/// definition validation from accepting a scale map that fails only at install.
fn validate_initial_fields(content: &PocContent) -> Result<(), PocUniverseError> {
    let procedures_by_scale = content
        .gravity_scales
        .iter()
        .map(|scale| {
            (
                scale.scale,
                scale.initial_mass_procedures().collect::<Vec<_>>(),
            )
        })
        .collect::<std::collections::BTreeMap<_, _>>();

    for scale in &content.gravity_scales {
        let procedures = procedures_by_scale
            .get(&scale.scale)
            .expect("authored gravity scale has initial procedures");
        let related = content
            .gravity_scale_relations
            .iter()
            .find(|relation| relation.detail_scale == scale.scale)
            .map(|relation| {
                let parent_procedures = procedures_by_scale
                    .get(&relation.aggregate_scale)
                    .expect("validated relation has an aggregate procedure set");
                let parent_mapping = content
                    .scale_domains
                    .iter()
                    .find(|domain| domain.scale == relation.aggregate_scale)
                    .expect("validated relation has an aggregate scale domain")
                    .spacetime;
                let detail_mapping = content
                    .scale_domains
                    .iter()
                    .find(|domain| domain.scale == relation.detail_scale)
                    .expect("validated relation has a detail scale domain")
                    .spacetime;
                RelatedScaleGravityInput {
                    relation,
                    parent_procedures,
                    parent_mapping,
                    detail_mapping,
                    canonical_epoch: 0.0,
                }
            });
        let (_, field) = prepare_scale_fields(
            scale.kernels,
            procedures,
            related,
            scale.fields.mass_baseline_density,
            scale.fields.gravity_baseline_acceleration,
            scale.gravity,
            Some(scale.gravity.softening),
        )
        .map_err(PocUniverseError::InvalidFieldConfiguration)?;
        for procedure in procedures {
            field
                .sample(&procedure.position)
                .map_err(PocUniverseError::InvalidFieldConfiguration)?
                .ok_or(PocUniverseError::InvalidFieldConfiguration(
                    GravityError::MissingMassSample,
                ))?;
        }
    }
    Ok(())
}
