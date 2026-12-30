//! POC-specific preparation and validation for related scale domains.

use std::collections::BTreeMap;

use crate::{
    math::{lerp_point3, lerp_vec3, Point3, Vec3},
    spacetime::{CanonicalTime, LocalAcceleration, LocalPosition, LocalVelocity, SpacetimeMap},
    transition_error::PocTransitionError,
    usf_content::relations::gravity_scale::PocGravityScaleRelation,
    usf_content::{
        fields::mass::MassContribution,
        gravity_model::GravityError,
        phenomena::point_mass::PointMassBody,
        universes::poc::{
            relative_balance_error, PocScale, ScaleSpacetime,
            GRAVITY_SCALE_RELATION_RELATIVE_TOLERANCE,
        },
    },
};

pub(crate) fn interpolate_scale_contributions(
    before: &[MassContribution],
    after: &[MassContribution],
    fraction: f64,
) -> Result<Vec<MassContribution>, GravityError> {
    if !fraction.is_finite() || !(0.0..=1.0).contains(&fraction) || before.len() != after.len() {
        return Err(GravityError::InvalidSettings);
    }
    before
        .iter()
        .map(|contribution| {
            let next = after
                .iter()
                .find(|candidate| candidate.identity == contribution.identity)
                .ok_or(GravityError::InvalidBody(contribution.identity))?;
            let mut interpolated = *contribution;
            interpolated.position = lerp_point3(contribution.position, next.position, fraction);
            interpolated.velocity = lerp_vec3(contribution.velocity, next.velocity, fraction);
            Ok(interpolated)
        })
        .collect()
}

pub(crate) fn recenter_related_detail(
    bodies: &mut [PointMassBody],
    member_ids: &[usf_core::phenomenon::PhenomenonId],
) -> Result<(), PocTransitionError> {
    let mut total_mass = 0.0;
    let mut weighted_position = Vec3([0.0; 3]);
    let mut weighted_velocity = Vec3([0.0; 3]);
    let mut position_moment = 0.0;
    let mut velocity_moment = 0.0;
    for id in member_ids {
        let body = bodies
            .iter()
            .find(|body| body.id() == *id)
            .ok_or(PocTransitionError::ScaleRelationMismatch)?;
        let mass = body
            .state()
            .mass()
            .ok_or(PocTransitionError::ScaleRelationMismatch)?;
        total_mass += mass;
        weighted_position =
            weighted_position.add(body.state().position.from_origin().scale(mass));
        weighted_velocity = weighted_velocity.add(body.state().velocity.scale(mass));
        position_moment += mass * body.state().position.from_origin().magnitude();
        velocity_moment += mass * body.state().velocity.magnitude();
    }
    if !total_mass.is_finite() || total_mass <= 0.0 {
        return Err(PocTransitionError::ScaleRelationMismatch);
    }
    // This is a roundoff-scale projection, not permission to hide a broken
    // relation or an unstable child model behind repeated recentering.
    const PROJECTION_LIMIT: f64 = 1.0e-8;
    if relative_balance_error(weighted_position, position_moment) > PROJECTION_LIMIT
        || relative_balance_error(weighted_velocity, velocity_moment) > PROJECTION_LIMIT
    {
        return Err(PocTransitionError::ScaleRelationMismatch);
    }
    let center = weighted_position.scale(1.0 / total_mass);
    let center_velocity = weighted_velocity.scale(1.0 / total_mass);
    for id in member_ids {
        let body = bodies
            .iter_mut()
            .find(|body| body.id() == *id)
            .ok_or(PocTransitionError::ScaleRelationMismatch)?;
        body.state_mut().position = body.state().position - center;
        body.state_mut().velocity = body.state().velocity.subtract(center_velocity);
    }

    // Solve the first authored member from the rest so the represented group
    // center stays at its declared relation origin despite repeated f64 drift.
    let anchor_id = member_ids
        .first()
        .copied()
        .ok_or(PocTransitionError::ScaleRelationMismatch)?;
    let anchor_mass = bodies
        .iter()
        .find(|body| body.id() == anchor_id)
        .and_then(|body| body.state().mass())
        .ok_or(PocTransitionError::ScaleRelationMismatch)?;
    let mut remaining_position = Vec3([0.0; 3]);
    let mut remaining_velocity = Vec3([0.0; 3]);
    for id in member_ids.iter().skip(1) {
        let body = bodies
            .iter()
            .find(|body| body.id() == *id)
            .ok_or(PocTransitionError::ScaleRelationMismatch)?;
        let mass = body
            .state()
            .mass()
            .ok_or(PocTransitionError::ScaleRelationMismatch)?;
        remaining_position =
            remaining_position.add(body.state().position.from_origin().scale(mass));
        remaining_velocity = remaining_velocity.add(body.state().velocity.scale(mass));
    }
    let anchor = bodies
        .iter_mut()
        .find(|body| body.id() == anchor_id)
        .ok_or(PocTransitionError::ScaleRelationMismatch)?;
    anchor.state_mut().position =
        Point3(remaining_position.scale(-1.0 / anchor_mass).0);
    anchor.state_mut().velocity = remaining_velocity.scale(-1.0 / anchor_mass);
    Ok(())
}

pub(crate) fn validate_gravity_scale_relations(
    candidates: &BTreeMap<PocScale, Vec<PointMassBody>>,
    relations: &[PocGravityScaleRelation],
    spacetime: &BTreeMap<PocScale, ScaleSpacetime>,
    canonical_epoch: f64,
) -> Result<(), PocTransitionError> {
    for relation in relations {
        let aggregate = candidates
            .get(&relation.aggregate_scale)
            .and_then(|bodies| bodies.iter().find(|body| body.id() == relation.aggregate))
            .ok_or(PocTransitionError::ScaleRelationMismatch)?;
        let members = candidates
            .get(&relation.detail_scale)
            .ok_or(PocTransitionError::ScaleRelationMismatch)?;
        let mut total_mass = 0.0;
        let mut barycenter = Vec3([0.0; 3]);
        let mut barycenter_velocity = Vec3([0.0; 3]);
        let mut position_moment = 0.0;
        let mut velocity_moment = 0.0;
        for id in &relation.members {
            let body = members
                .iter()
                .find(|body| body.id() == *id)
                .ok_or(PocTransitionError::ScaleRelationMismatch)?;
            let mass = body
                .state()
                .mass()
                .ok_or(PocTransitionError::ScaleRelationMismatch)?;
            total_mass += mass;
            barycenter = barycenter.add(body.state().position.from_origin().scale(mass));
            barycenter_velocity = barycenter_velocity.add(body.state().velocity.scale(mass));
            position_moment += mass * body.state().position.from_origin().magnitude();
            velocity_moment += mass * body.state().velocity.magnitude();
        }
        if !total_mass.is_finite() || total_mass <= 0.0 {
            return Err(PocTransitionError::ScaleRelationMismatch);
        }
        barycenter = barycenter.scale(1.0 / total_mass);
        barycenter_velocity = barycenter_velocity.scale(1.0 / total_mass);
        let relative_mass_error = (aggregate.state().total_mass - total_mass).abs()
            / aggregate.state().total_mass.abs().max(total_mass.abs());
        let parent_mapping = spacetime
            .get(&relation.aggregate_scale)
            .ok_or(PocTransitionError::ScaleRelationMismatch)?;
        let detail_mapping = spacetime
            .get(&relation.detail_scale)
            .ok_or(PocTransitionError::ScaleRelationMismatch)?;
        let parent_time = parent_mapping.map_time(CanonicalTime(canonical_epoch));
        let detail_time = detail_mapping.map_time(CanonicalTime(canonical_epoch));
        let zero = Vec3([0.0; 3]);
        let _parent_origin = parent_mapping
            .map_kinematics(
                LocalPosition(aggregate.state().position),
                LocalVelocity(aggregate.state().velocity),
                LocalAcceleration(zero),
                parent_time,
            )
            .map_err(|_| PocTransitionError::ScaleRelationMismatch)?;
        let detail_offset = detail_mapping
            .map_kinematics(
                LocalPosition(Point3(barycenter.0)),
                LocalVelocity(barycenter_velocity),
                LocalAcceleration(zero),
                detail_time,
            )
            .map_err(|_| PocTransitionError::ScaleRelationMismatch)?;
        // The detailed domain is a comoving barycentric chart. Its local
        // center offset and relative velocity must be zero after coordinate
        // conversion. Normalize residuals by weighted magnitude so this
        // invariant does not depend on chart units.
        let detail_position_in_canonical =
            relation.detail_to_canonical_vector(detail_offset.position.0.from_origin());
        let detail_velocity_in_canonical =
            relation.detail_to_canonical_vector(detail_offset.velocity.0);
        let position_balance = relative_balance_error(
            detail_position_in_canonical,
            position_moment * detail_mapping.spatial_unit / total_mass,
        );
        let velocity_balance = relative_balance_error(
            detail_velocity_in_canonical,
            velocity_moment
                * detail_mapping.spatial_unit
                * detail_mapping.local_time_rate_at(canonical_epoch)
                / total_mass,
        );
        if relative_mass_error > GRAVITY_SCALE_RELATION_RELATIVE_TOLERANCE
            || position_balance > GRAVITY_SCALE_RELATION_RELATIVE_TOLERANCE
            || velocity_balance > GRAVITY_SCALE_RELATION_RELATIVE_TOLERANCE
        {
            return Err(PocTransitionError::ScaleRelationMismatch);
        }
    }
    Ok(())
}
