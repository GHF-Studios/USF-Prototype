use usf_ecs::Component;

/// Average density used by the POC's uniform-density spherical mass model.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct AverageDensity(pub f64);
