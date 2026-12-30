use crate::math::geometry::hyperbolic3::{H3Error, H3Point, H3Tangent, Hyperbolic3};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HyperbolicPointMassError {
    Geometry(H3Error),
    InvalidMass,
}

impl From<H3Error> for HyperbolicPointMassError {
    fn from(error: H3Error) -> Self {
        Self::Geometry(error)
    }
}

/// Physical point-mass state for the standalone H³ content proof.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HyperbolicPointMass {
    mass: f64,
    position: H3Point,
    velocity: H3Tangent,
}

impl HyperbolicPointMass {
    pub fn new(
        geometry: Hyperbolic3,
        mass: f64,
        position: H3Point,
        velocity: H3Tangent,
    ) -> Result<Self, HyperbolicPointMassError> {
        if !mass.is_finite() || mass < 0.0 {
            return Err(HyperbolicPointMassError::InvalidMass);
        }
        let velocity = geometry.tangent(position, velocity.ambient_components())?;
        Ok(Self {
            mass,
            position,
            velocity,
        })
    }

    pub const fn mass(self) -> f64 {
        self.mass
    }

    pub const fn position(self) -> H3Point {
        self.position
    }

    pub const fn velocity(self) -> H3Tangent {
        self.velocity
    }
}
