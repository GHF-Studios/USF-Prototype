use usf_ecs::Component;

/// Positive radius for a spherical physical extent, in the local chart's
/// length unit. Shape geometry itself belongs to the geometry domain.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct SphericalExtent(pub f64);
