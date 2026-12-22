use crate::gravity::{GravityError, Vec3};
use usf::field::FieldRead;

/// A POC mass contribution projected from whatever content supplies the Field.
/// Identity, velocity, and other Phenomenon state do not belong to this input.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MassSource {
    pub position: Vec3,
    pub mass: f64,
}

/// Exact point-source mass measure, not a continuous density or stored grid.
/// Coincident sources contribute their summed mass; other positions read zero.
pub struct MassField {
    sources: Vec<MassSource>,
}
impl MassField {
    pub fn new(sources: Vec<MassSource>) -> Result<Self, GravityError> {
        if sources.iter().any(|source| {
            !source.position.is_finite() || !source.mass.is_finite() || source.mass < 0.0
        }) {
            return Err(GravityError::InvalidMassSource);
        }
        Ok(Self { sources })
    }

    /// Return the distinct addresses with authored contributions, preserving
    /// the first occurrence order. Coincident contributions share one sample.
    pub fn source_positions(&self) -> Vec<Vec3> {
        let mut positions = Vec::new();
        for source in &self.sources {
            if !positions.contains(&source.position) {
                positions.push(source.position);
            }
        }
        positions
    }
}
impl FieldRead for MassField {
    type Address = Vec3;
    type Value = f64;
    type Error = GravityError;
    fn sample(&self, position: &Vec3) -> Result<Option<f64>, GravityError> {
        if !position.is_finite() {
            return Err(GravityError::InvalidSamplePosition);
        }
        let mass: f64 = self
            .sources
            .iter()
            .filter(|source| source.position == *position)
            .map(|source| source.mass)
            .sum();
        if mass.is_finite() {
            Ok(Some(mass))
        } else {
            Err(GravityError::NumericalOverflow)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{MassField, MassSource};
    use crate::gravity::Vec3;

    #[test]
    fn mass_field_discovers_each_contributing_position_once() {
        let first = Vec3([1.0, 0.0, 0.0]);
        let second = Vec3([0.0, 2.0, 0.0]);
        let field = MassField::new(vec![
            MassSource {
                position: first,
                mass: 2.0,
            },
            MassSource {
                position: first,
                mass: 3.0,
            },
            MassSource {
                position: second,
                mass: 5.0,
            },
        ])
        .unwrap();

        assert_eq!(field.source_positions(), vec![first, second]);
    }
}
