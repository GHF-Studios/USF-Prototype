use crate::Vec3;
use usf_ecs::Component;

/// A velocity tangent expressed in the owning position's local chart and time.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct Velocity(pub Vec3);
