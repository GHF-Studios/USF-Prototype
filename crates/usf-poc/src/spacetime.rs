//! POC-authored coordinate and time maps.
//!
//! A local clock maps to canonical time by `tau = f(t)`. A spatial frame may
//! itself move or rotate with local time, so canonical position is generally
//! `x = phi(q, tau)`, where `q` is local position. The map is a chart contract:
//! it does not define a metric, topology, or relativistic law.
//!
//! For local-time derivatives (prime means `d/dtau`), the complete chain rule is:
//!
//! ```text
//! x'  = phi_q q' + phi_tau
//! x'' = phi_q q'' + phi_qq[q', q'] + 2 phi_qtau[q'] + phi_tautau
//! dx/dt  = x' * tau_t
//! d2x/dt2 = x'' * tau_t^2 + x' * tau_tt
//! ```
//!
//! Thus a moving origin/rotating frame contributes a first-order frame velocity,
//! mixed position-time curvature, and frame acceleration. The final two lines
//! transform local-time derivatives through a nonlinear time map. Implementors
//! must provide each derivative term; omitting one changes canonical kinematics.
//! These are coordinate derivatives only. A non-Euclidean physical model needs
//! a metric/connection and domain-specific dynamical laws in addition.

use crate::math::{Point3, Vec3};

/// Time in the POC's canonical reference coordinate.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct CanonicalTime(pub f64);

/// Time coordinate consumed by a scale-local model.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct LocalTime(pub f64);

/// Position in a scale-local spatial chart.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LocalPosition(pub Point3);

/// Position in the canonical spatial chart.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CanonicalPosition(pub Point3);

/// Velocity with respect to the local chart's local time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LocalVelocity(pub Vec3);

/// Acceleration with respect to the local chart's local time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LocalAcceleration(pub Vec3);

/// Velocity with respect to canonical time and canonical position coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CanonicalVelocity(pub Vec3);

/// Acceleration with respect to canonical time and canonical position coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CanonicalAcceleration(pub Vec3);

/// A mapped local clock and its first two derivatives with respect to canonical time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TimeDifferential {
    pub local_time: LocalTime,
    /// `d(local_time) / d(canonical_time)`.
    pub rate: f64,
    /// `d²(local_time) / d(canonical_time)²`.
    pub rate_acceleration: f64,
}

impl TimeDifferential {
    fn is_valid(self) -> bool {
        self.local_time.0.is_finite()
            && self.rate.is_finite()
            && self.rate > 0.0
            && self.rate_acceleration.is_finite()
    }
}

/// Coordinate state and its canonical-time derivatives after mapping.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CanonicalKinematics {
    pub position: CanonicalPosition,
    pub velocity: CanonicalVelocity,
    pub acceleration: CanonicalAcceleration,
}

/// Invalid or singular scale-local coordinate mapping.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpacetimeMapError {
    InvalidTimeMap,
    NonFiniteMappedKinematics,
}

/// Content-authored mapping from a local coordinate chart and clock to canonical coordinates.
///
/// `map_spatial_tangent` applies `phi_q`; `spatial_curvature` returns
/// `phi_qq[q', q']`; `mixed_position_time` returns the complete doubled mixed
/// term `2 phi_qtau[q']`; and `frame_acceleration` returns `phi_tautau`. The
/// temporal frame derivatives are with respect to local time.
pub trait SpacetimeMap {
    /// Map canonical time to local time and return derivatives of that mapping.
    fn map_time(&self, canonical: CanonicalTime) -> TimeDifferential;

    /// Map a point from a time-dependent local chart to canonical coordinates.
    fn map_position(&self, at: LocalPosition, time: LocalTime) -> CanonicalPosition;

    /// Apply `phi_q(at, time)` to a local-chart tangent vector.
    fn map_spatial_tangent(&self, at: LocalPosition, time: LocalTime, tangent: Vec3) -> Vec3;

    /// Return the spatial-chart curvature `phi_qq(at, time)[direction, direction]`.
    fn spatial_curvature(&self, at: LocalPosition, time: LocalTime, direction: Vec3) -> Vec3;

    /// Return `2 * phi_qtau(at, time)[direction]`, the complete mixed derivative term.
    fn mixed_position_time(&self, at: LocalPosition, time: LocalTime, direction: Vec3) -> Vec3;

    /// Return the time-dependent frame acceleration `phi_tautau(at, time)`.
    fn frame_acceleration(&self, at: LocalPosition, time: LocalTime) -> Vec3;

    /// Return the frame-only velocity `phi_tau(at, time)`.
    fn frame_velocity(&self, at: LocalPosition, time: LocalTime) -> Vec3;

    /// Transform local position, velocity, and acceleration into canonical coordinates.
    fn map_kinematics(
        &self,
        at: LocalPosition,
        velocity: LocalVelocity,
        acceleration: LocalAcceleration,
        time: TimeDifferential,
    ) -> Result<CanonicalKinematics, SpacetimeMapError> {
        if !time.is_valid()
            || !at.0.is_finite()
            || !velocity.0.is_finite()
            || !acceleration.0.is_finite()
        {
            return Err(SpacetimeMapError::InvalidTimeMap);
        }

        let local_velocity = self
            .map_spatial_tangent(at, time.local_time, velocity.0)
            .add(self.frame_velocity(at, time.local_time));
        let local_acceleration = self
            .map_spatial_tangent(at, time.local_time, acceleration.0)
            .add(self.spatial_curvature(at, time.local_time, velocity.0))
            .add(self.mixed_position_time(at, time.local_time, velocity.0))
            .add(self.frame_acceleration(at, time.local_time));
        let mapped = CanonicalKinematics {
            position: self.map_position(at, time.local_time),
            velocity: CanonicalVelocity(local_velocity.scale(time.rate)),
            acceleration: CanonicalAcceleration(
                local_acceleration
                    .scale(time.rate * time.rate)
                    .add(local_velocity.scale(time.rate_acceleration)),
            ),
        };
        if mapped.position.0.is_finite()
            && mapped.velocity.0.is_finite()
            && mapped.acceleration.0.is_finite()
        {
            Ok(mapped)
        } else {
            Err(SpacetimeMapError::NonFiniteMappedKinematics)
        }
    }
}
