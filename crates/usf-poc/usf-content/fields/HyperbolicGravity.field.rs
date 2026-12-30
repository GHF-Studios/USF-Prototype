//! Continuous acceleration Field for point masses on static H³.

use crate::{
    math::geometry::hyperbolic3::{H3Error, H3Point, H3Tangent, Hyperbolic3},
    usf_content::phenomena::hyperbolic_point_mass::{
        HyperbolicPointMass, HyperbolicPointMassError,
    },
};
use usf_core::{field::Field, phenomenon::PhenomenonId};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HyperbolicGravityError {
    Geometry(H3Error),
    PointMass(HyperbolicPointMassError),
    InvalidGravitationalConstant,
    InvalidTimeStep,
    TooFewSources,
    DuplicateSource,
    MissingSample,
}

impl From<H3Error> for HyperbolicGravityError {
    fn from(error: H3Error) -> Self {
        Self::Geometry(error)
    }
}

impl From<HyperbolicPointMassError> for HyperbolicGravityError {
    fn from(error: HyperbolicPointMassError) -> Self {
        Self::PointMass(error)
    }
}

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
    ) -> Result<Self, HyperbolicGravityError> {
        if !gravitational_constant.is_finite() || gravitational_constant < 0.0 {
            return Err(HyperbolicGravityError::InvalidGravitationalConstant);
        }
        let mut procedures = Vec::new();
        for source in sources {
            if !source.mass.is_finite() || source.mass < 0.0 {
                return Err(HyperbolicPointMassError::InvalidMass.into());
            }
            geometry.point(source.center.ambient_coordinates())?;
            if procedures.iter().any(|procedure: &HyperbolicGravityProcedure| {
                matches!(procedure, HyperbolicGravityProcedure::PointMass(existing) if existing.identity == source.identity)
            }) {
                return Err(HyperbolicGravityError::DuplicateSource);
            }
            procedures.push(HyperbolicGravityProcedure::PointMass(source));
        }
        Ok(Self {
            geometry,
            gravitational_constant,
            procedures,
        })
    }

    pub fn sample_at(
        &self,
        target: PhenomenonId,
        position: H3Point,
    ) -> Result<H3Tangent, HyperbolicGravityError> {
        <Self as Field>::sample(self, &HyperbolicGravityAddress { target, position })?
            .ok_or(HyperbolicGravityError::MissingSample)
    }
}

impl Field for HyperbolicGravityField {
    type Address = HyperbolicGravityAddress;
    type Value = H3Tangent;
    type Error = HyperbolicGravityError;
    type Procedures = Vec<HyperbolicGravityProcedure>;

    fn sample(&self, address: &Self::Address) -> Result<Option<Self::Value>, Self::Error> {
        let mut acceleration = self.geometry.tangent(address.position, [0.0; 4])?;
        for procedure in &self.procedures {
            let HyperbolicGravityProcedure::PointMass(source) = procedure;
            if source.identity == address.target {
                continue;
            }
            let contribution = point_mass_acceleration(
                self.geometry,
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

    fn procedures(&self) -> &Self::Procedures {
        &self.procedures
    }
}

fn point_mass_acceleration(
    geometry: Hyperbolic3,
    target: H3Point,
    source: H3Point,
    source_mass: f64,
    gravitational_constant: f64,
) -> Result<H3Tangent, HyperbolicGravityError> {
    let distance = geometry.distance(target, source)?;
    if distance <= geometry.curvature_radius() * f64::EPSILON {
        return Err(HyperbolicGravityError::Geometry(H3Error::CoincidentPoints));
    }
    let ratio = distance / geometry.curvature_radius();
    let sinh = ratio.sinh();
    if !sinh.is_finite() || sinh <= 0.0 {
        return Err(HyperbolicGravityError::Geometry(H3Error::NumericalOverflow));
    }
    let radius = geometry.curvature_radius();
    let magnitude = gravitational_constant * source_mass / (radius * radius * sinh * sinh);
    if !magnitude.is_finite() {
        return Err(HyperbolicGravityError::Geometry(H3Error::NumericalOverflow));
    }
    let direction = geometry.direction_to(target, source)?;
    Ok(geometry.scale_tangent(target, direction, magnitude)?)
}

impl From<(PhenomenonId, HyperbolicPointMass)> for HyperbolicMassProcedure {
    fn from((identity, body): (PhenomenonId, HyperbolicPointMass)) -> Self {
        Self {
            identity,
            center: body.position(),
            mass: body.mass(),
        }
    }
}
