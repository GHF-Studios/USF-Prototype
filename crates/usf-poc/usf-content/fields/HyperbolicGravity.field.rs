//! Continuous acceleration Field for point masses on static H³.

use crate::geometry::hyperbolic3::{H3Body, H3Error, H3Point, H3Tangent, Hyperbolic3};
use usf_core::{field::Field, phenomenon::PhenomenonId};

/// A point-mass procedure used to evaluate the H³ gravitational Field.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HyperbolicMassProcedure {
    pub identity: PhenomenonId,
    pub center: H3Point,
    pub mass: f64,
}

/// Address of the H³ acceleration Field, including the target identity so a
/// body's own mass procedure can be omitted from its sampled acceleration.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HyperbolicGravityAddress {
    pub target: PhenomenonId,
    pub position: H3Point,
}

/// Typed procedures in one computed H³ acceleration Field.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HyperbolicGravityProcedure {
    PointMass(HyperbolicMassProcedure),
}

/// A procedurally sampled tangent-vector acceleration Field on H³.
#[derive(Clone, Debug, PartialEq)]
pub struct HyperbolicGravityField {
    geometry: Hyperbolic3,
    gravitational_constant: f64,
    procedures: Vec<HyperbolicGravityProcedure>,
}

impl HyperbolicGravityField {
    pub const DEFINITION_ID: &'static str = "hyperbolic-gravity-acceleration";

    pub fn new(
        geometry: Hyperbolic3,
        gravitational_constant: f64,
        sources: impl IntoIterator<Item = HyperbolicMassProcedure>,
    ) -> Result<Self, H3Error> {
        if !gravitational_constant.is_finite() || gravitational_constant < 0.0 {
            return Err(H3Error::InvalidGravitationalConstant);
        }
        let mut procedures = Vec::new();
        for source in sources {
            if !source.mass.is_finite() || source.mass < 0.0 {
                return Err(H3Error::InvalidMass);
            }
            geometry.point(source.center.ambient_coordinates())?;
            if procedures.iter().any(|procedure: &HyperbolicGravityProcedure| {
                matches!(procedure, HyperbolicGravityProcedure::PointMass(existing) if existing.identity == source.identity)
            }) {
                return Err(H3Error::InvalidMass);
            }
            procedures.push(HyperbolicGravityProcedure::PointMass(source));
        }
        Ok(Self {
            geometry,
            gravitational_constant,
            procedures,
        })
    }

    pub fn sample_at(&self, target: PhenomenonId, position: H3Point) -> Result<H3Tangent, H3Error> {
        <Self as Field>::sample(self, &HyperbolicGravityAddress { target, position })?
            .ok_or(H3Error::NumericalOverflow)
    }
}

impl Field for HyperbolicGravityField {
    type Address = HyperbolicGravityAddress;
    type Value = H3Tangent;
    type Error = H3Error;
    type Procedure = HyperbolicGravityProcedure;

    fn sample(&self, address: &Self::Address) -> Result<Option<Self::Value>, Self::Error> {
        let mut acceleration = self.geometry.tangent(address.position, [0.0; 4])?;
        for procedure in &self.procedures {
            let HyperbolicGravityProcedure::PointMass(source) = procedure;
            if source.identity == address.target {
                continue;
            }
            let contribution = self.geometry.point_mass_acceleration(
                address.position,
                source.center,
                source.mass,
                self.gravitational_constant,
            )?;
            acceleration =
                self.geometry
                    .add_tangent(address.position, acceleration, contribution, 1.0)?;
        }
        Ok(Some(acceleration))
    }

    fn procedures(&self) -> impl Iterator<Item = &Self::Procedure> {
        self.procedures.iter()
    }
}

impl From<(PhenomenonId, H3Body)> for HyperbolicMassProcedure {
    fn from((identity, body): (PhenomenonId, H3Body)) -> Self {
        Self {
            identity,
            center: body.position(),
            mass: body.mass(),
        }
    }
}
