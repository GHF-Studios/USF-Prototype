//! Projection between Core Phenomenon state and gravity solver snapshots.

use crate::{
    gravity::PointMass,
    phenomena::{PointMassPhenomenon, PointMassState},
};

pub(crate) fn point_mass_phenomenon(body: PointMass) -> PointMassPhenomenon {
    PointMassPhenomenon::new(
        body.phenomenon,
        PointMassState {
            mass: body.mass,
            position: body.position,
            velocity: body.velocity,
        },
    )
}

pub(crate) fn point_mass_snapshot(body: &PointMassPhenomenon) -> PointMass {
    PointMass {
        phenomenon: body.id(),
        mass: body.state().mass,
        position: body.state().position,
        velocity: body.state().velocity,
    }
}
