use crate::{
    math::AffineTransform3,
    spacetime::{
        CanonicalPosition, CanonicalTime, LocalPosition, LocalTime, SpacetimeMap, TimeDifferential,
    },
    Vec3,
};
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

/// Associates a hosted POC participant with its authored scale domain.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct PocScaleMembership(pub PocScale);

/// Shared identity and coordinate context for one POC scale domain.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PocScaleDomain {
    pub scale: PocScale,
    pub parent: Option<PocScale>,
    pub spacetime: ScaleSpacetime,
}

/// Authored local clock and length coordinates for one scale. This POC map
/// does not assert relativistic proper time or curved metric geometry.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScaleSpacetime {
    pub canonical_epoch: f64,
    pub local_epoch: f64,
    pub clock_unit_scale: f64,
    pub semantic_time_rate: f64,
    pub local_time_rate_acceleration: f64,
    pub spatial_unit: f64,
    pub spatial_unit_name: &'static str,
    pub time_unit_name: &'static str,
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

    pub fn local_time_rate(self) -> f64 {
        self.clock_unit_scale * self.semantic_time_rate
    }

    pub fn local_time_rate_at(self, canonical_time: f64) -> f64 {
        self.local_time_rate()
            + self.local_time_rate_acceleration * (canonical_time - self.canonical_epoch)
    }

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

impl SpacetimeMap for ScaleSpacetime {
    fn map_time(&self, canonical: CanonicalTime) -> TimeDifferential {
        TimeDifferential {
            local_time: LocalTime(self.local_time(canonical.0).unwrap_or(f64::NAN)),
            rate: self.local_time_rate_at(canonical.0),
            rate_acceleration: self.local_time_rate_acceleration,
        }
    }

    fn map_position(&self, at: LocalPosition, _time: LocalTime) -> CanonicalPosition {
        CanonicalPosition(self.spatial_transform().map_point(at.0))
    }

    fn map_spatial_tangent(&self, _at: LocalPosition, _time: LocalTime, tangent: Vec3) -> Vec3 {
        self.spatial_transform().map_vector(tangent)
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

impl ScaleSpacetime {
    fn spatial_transform(&self) -> AffineTransform3 {
        AffineTransform3::uniform_scale(self.spatial_unit)
    }
}
