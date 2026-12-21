//! Elliptic two-body mechanics used by the gravity POC's orbital representation.
//! This is POC content and deliberately does not define orbit concepts in USF Core.

use crate::{
    gravity::{PointMass, Vec3},
    phenomena::PhenomenonId,
};

const EPSILON: f64 = 1.0e-10;
const MAX_KEPLER_ITERATIONS: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OrbitPair {
    pub first: PhenomenonId,
    pub second: PhenomenonId,
}

impl OrbitPair {
    pub fn new(a: PhenomenonId, b: PhenomenonId) -> Result<Self, OrbitError> {
        if a == b {
            return Err(OrbitError::DuplicateMember);
        }
        let (first, second) = if a < b { (a, b) } else { (b, a) };
        Ok(Self { first, second })
    }
}

/// Elliptic elements in radians. Undefined angles for circular/equatorial
/// orbits use the documented zero-angle convention.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OrbitalElements {
    pub semi_major_axis: f64,
    pub eccentricity: f64,
    pub inclination: f64,
    pub longitude_ascending_node: f64,
    pub argument_periapsis: f64,
    pub mean_anomaly: f64,
}

impl OrbitalElements {
    pub fn is_valid(self) -> bool {
        self.semi_major_axis.is_finite()
            && self.semi_major_axis > 0.0
            && self.eccentricity.is_finite()
            && (0.0..1.0).contains(&self.eccentricity)
            && [
                self.inclination,
                self.longitude_ascending_node,
                self.argument_periapsis,
                self.mean_anomaly,
            ]
            .iter()
            .all(|v| v.is_finite())
            && (0.0..=std::f64::consts::PI).contains(&self.inclination)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrbitError {
    DuplicateMember,
    MissingMember,
    InvalidInput,
    RadialDegeneracy,
    UnsupportedConic,
    NumericalFailure,
}

/// Derive elliptic elements and the pair barycenter from the instantaneous
/// state. Circular/equatorial singular angles use zero conventions.
pub fn elements_from_state(
    pair: OrbitPair,
    masses: &[PointMass],
    gravitational_constant: f64,
) -> Result<(OrbitalElements, Vec3, Vec3), OrbitError> {
    if !gravitational_constant.is_finite() || gravitational_constant <= 0.0 {
        return Err(OrbitError::InvalidInput);
    }
    let first = unique_member(masses, pair.first)?;
    let second = unique_member(masses, pair.second)?;
    let total_mass = first.mass + second.mass;
    if !first.mass.is_finite()
        || !second.mass.is_finite()
        || first.mass <= 0.0
        || second.mass <= 0.0
        || !total_mass.is_finite()
    {
        return Err(OrbitError::InvalidInput);
    }
    let mu = gravitational_constant * total_mass;
    let r = second.position.subtract(first.position);
    let v = second.velocity.subtract(first.velocity);
    let radius = r.magnitude();
    if !mu.is_finite() || mu <= 0.0 || !radius.is_finite() || radius <= EPSILON || !v.is_finite() {
        return Err(OrbitError::InvalidInput);
    }
    let h = cross(r, v);
    let h_len = h.magnitude();
    if !h_len.is_finite() || h_len <= EPSILON * radius.max(1.0) * v.magnitude().max(1.0) {
        return Err(OrbitError::RadialDegeneracy);
    }
    let e_vec = cross(v, h).scale(1.0 / mu).subtract(r.scale(1.0 / radius));
    let eccentricity = e_vec.magnitude();
    let specific_energy = 0.5 * v.squared_length() - mu / radius;
    let energy_scale = 0.5 * v.squared_length() + mu / radius;
    if !specific_energy.is_finite()
        || specific_energy >= -EPSILON * energy_scale
        || !eccentricity.is_finite()
        || eccentricity >= 1.0 - EPSILON
    {
        return Err(OrbitError::UnsupportedConic);
    }
    let semi_major_axis = -mu / (2.0 * specific_energy);
    let h_hat = h.scale(1.0 / h_len);
    let node = cross(Vec3([0.0, 0.0, 1.0]), h);
    let node_len = node.magnitude();
    let equatorial = node_len <= EPSILON * h_len;
    let circular = eccentricity <= 1.0e-8;
    let longitude_ascending_node = if equatorial {
        0.0
    } else {
        wrap(node.0[1].atan2(node.0[0]))
    };
    let argument_periapsis = if circular {
        0.0
    } else if equatorial {
        wrap(
            (if h_hat.0[2] < 0.0 {
                -e_vec.0[1]
            } else {
                e_vec.0[1]
            })
            .atan2(e_vec.0[0]),
        )
    } else {
        let cosine = dot(node, e_vec) / (node_len * eccentricity);
        let mut angle = cosine.clamp(-1.0, 1.0).acos();
        if e_vec.0[2] < 0.0 {
            angle = std::f64::consts::TAU - angle;
        }
        wrap(angle)
    };
    let true_anomaly = if circular {
        let basis = perifocal_basis(
            0.0,
            if equatorial {
                0.0
            } else {
                longitude_ascending_node
            },
            h_hat,
        );
        wrap(atan2_in_plane(r, basis.0, basis.1))
    } else {
        let cosine = dot(e_vec, r) / (eccentricity * radius);
        let mut angle = cosine.clamp(-1.0, 1.0).acos();
        if dot(r, v) < 0.0 {
            angle = std::f64::consts::TAU - angle;
        }
        wrap(angle)
    };
    let eccentric_anomaly = 2.0
        * (((1.0 - eccentricity).sqrt() * (true_anomaly / 2.0).sin())
            .atan2((1.0 + eccentricity).sqrt() * (true_anomaly / 2.0).cos()));
    let mean_anomaly = wrap(eccentric_anomaly - eccentricity * eccentric_anomaly.sin());
    let elements = OrbitalElements {
        semi_major_axis,
        eccentricity,
        inclination: h_hat.0[2].clamp(-1.0, 1.0).acos(),
        longitude_ascending_node,
        argument_periapsis,
        mean_anomaly,
    };
    if !elements.is_valid() {
        return Err(OrbitError::NumericalFailure);
    }
    let total = first.mass + second.mass;
    let barycenter = first
        .position
        .scale(first.mass / total)
        .add(second.position.scale(second.mass / total));
    let barycenter_velocity = first
        .velocity
        .scale(first.mass / total)
        .add(second.velocity.scale(second.mass / total));
    if !barycenter.is_finite() || !barycenter_velocity.is_finite() {
        return Err(OrbitError::NumericalFailure);
    }
    Ok((elements, barycenter, barycenter_velocity))
}

/// Propagate an elliptic pair by elapsed simulation time and return its
/// barycentric body states. Pair order is canonical by Phenomenon ID.
pub fn pair_state_at(
    pair: OrbitPair,
    masses: &[PointMass],
    elements: OrbitalElements,
    barycenter: Vec3,
    barycenter_velocity: Vec3,
    gravitational_constant: f64,
    elapsed_seconds: f64,
) -> Result<[PointMass; 2], OrbitError> {
    if !elements.is_valid()
        || !barycenter.is_finite()
        || !barycenter_velocity.is_finite()
        || !gravitational_constant.is_finite()
        || gravitational_constant <= 0.0
        || !elapsed_seconds.is_finite()
    {
        return Err(OrbitError::InvalidInput);
    }
    let first = unique_member(masses, pair.first)?;
    let second = unique_member(masses, pair.second)?;
    if !first.mass.is_finite()
        || !second.mass.is_finite()
        || first.mass <= 0.0
        || second.mass <= 0.0
    {
        return Err(OrbitError::InvalidInput);
    }
    let total = first.mass + second.mass;
    let mu = gravitational_constant * total;
    let mean_motion = (mu / elements.semi_major_axis.powi(3)).sqrt();
    let mean = wrap(elements.mean_anomaly + mean_motion * elapsed_seconds);
    let eccentric_anomaly = solve_kepler(mean, elements.eccentricity)?;
    let e = elements.eccentricity;
    let root = (1.0 - e * e).sqrt();
    let x = elements.semi_major_axis * (eccentric_anomaly.cos() - e);
    let y = elements.semi_major_axis * root * eccentric_anomaly.sin();
    let scale = mean_motion * elements.semi_major_axis / (1.0 - e * eccentric_anomaly.cos());
    let vx = -scale * eccentric_anomaly.sin();
    let vy = scale * root * eccentric_anomaly.cos();
    let (r, v) = rotate_perifocal(
        Vec3([x, y, 0.0]),
        Vec3([vx, vy, 0.0]),
        elements.longitude_ascending_node,
        elements.inclination,
        elements.argument_periapsis,
    );
    let current_barycenter = barycenter.add(barycenter_velocity.scale(elapsed_seconds));
    let first_mass_fraction = first.mass / total;
    let second_mass_fraction = second.mass / total;
    let a = PointMass {
        phenomenon: pair.first,
        mass: first.mass,
        position: current_barycenter.subtract(r.scale(second_mass_fraction)),
        velocity: barycenter_velocity.subtract(v.scale(second_mass_fraction)),
    };
    let b = PointMass {
        phenomenon: pair.second,
        mass: second.mass,
        position: current_barycenter.add(r.scale(first_mass_fraction)),
        velocity: barycenter_velocity.add(v.scale(first_mass_fraction)),
    };
    if !a.position.is_finite()
        || !a.velocity.is_finite()
        || !b.position.is_finite()
        || !b.velocity.is_finite()
    {
        return Err(OrbitError::NumericalFailure);
    }
    Ok([a, b])
}

fn unique_member(masses: &[PointMass], id: PhenomenonId) -> Result<&PointMass, OrbitError> {
    let mut matching = masses.iter().filter(|mass| mass.phenomenon == id);
    let member = matching.next().ok_or(OrbitError::MissingMember)?;
    if matching.next().is_some() {
        return Err(OrbitError::InvalidInput);
    }
    Ok(member)
}

fn solve_kepler(mean: f64, eccentricity: f64) -> Result<f64, OrbitError> {
    if mean == 0.0 {
        return Ok(0.0);
    }
    let mut lower = 0.0;
    let mut upper = std::f64::consts::TAU;
    let mut eccentric = std::f64::consts::PI;
    for _ in 0..MAX_KEPLER_ITERATIONS {
        eccentric = 0.5 * (lower + upper);
        let residual = eccentric - eccentricity * eccentric.sin() - mean;
        if residual.abs() <= 1.0e-13 {
            return Ok(eccentric);
        }
        if residual < 0.0 {
            lower = eccentric;
        } else {
            upper = eccentric;
        }
    }
    let residual = eccentric - eccentricity * eccentric.sin() - mean;
    (residual.abs() <= 1.0e-11)
        .then_some(eccentric)
        .ok_or(OrbitError::NumericalFailure)
}

fn rotate_perifocal(r: Vec3, v: Vec3, node: f64, inclination: f64, periapsis: f64) -> (Vec3, Vec3) {
    let (sn, cn) = node.sin_cos();
    let (si, ci) = inclination.sin_cos();
    let (sw, cw) = periapsis.sin_cos();
    let transform = |p: Vec3| {
        Vec3([
            (cn * cw - sn * sw * ci) * p.0[0] + (-cn * sw - sn * cw * ci) * p.0[1],
            (sn * cw + cn * sw * ci) * p.0[0] + (-sn * sw + cn * cw * ci) * p.0[1],
            sw * si * p.0[0] + cw * si * p.0[1],
        ])
    };
    (transform(r), transform(v))
}

fn perifocal_basis(node: f64, _inclination: f64, h_hat: Vec3) -> (Vec3, Vec3) {
    let (s, c) = node.sin_cos();
    let x = Vec3([c, s, 0.0]);
    let y = cross(h_hat, x);
    (x, y)
}

fn atan2_in_plane(r: Vec3, x: Vec3, y: Vec3) -> f64 {
    dot(r, y).atan2(dot(r, x))
}
fn cross(a: Vec3, b: Vec3) -> Vec3 {
    Vec3([
        a.0[1] * b.0[2] - a.0[2] * b.0[1],
        a.0[2] * b.0[0] - a.0[0] * b.0[2],
        a.0[0] * b.0[1] - a.0[1] * b.0[0],
    ])
}
fn dot(a: Vec3, b: Vec3) -> f64 {
    a.0[0] * b.0[0] + a.0[1] * b.0[1] + a.0[2] * b.0[2]
}
fn wrap(angle: f64) -> f64 {
    angle.rem_euclid(std::f64::consts::TAU)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(id: u64, mass: f64, position: [f64; 3], velocity: [f64; 3]) -> PointMass {
        PointMass {
            phenomenon: PhenomenonId::new(id),
            mass,
            position: Vec3(position),
            velocity: Vec3(velocity),
        }
    }

    #[test]
    fn equal_mass_circular_binary_round_trips_and_preserves_barycenter() {
        let pair = OrbitPair::new(PhenomenonId::new(1), PhenomenonId::new(2)).unwrap();
        let masses = [
            body(1, 1.0, [-1.0, 0.0, 0.0], [0.0, -0.5, 0.0]),
            body(2, 1.0, [1.0, 0.0, 0.0], [0.0, 0.5, 0.0]),
        ];
        let (elements, center, center_velocity) = elements_from_state(pair, &masses, 1.0).unwrap();
        assert!((elements.semi_major_axis - 2.0).abs() < 1e-12);
        assert!(elements.eccentricity < 1e-12);
        assert_eq!(center, Vec3([0.0; 3]));
        let propagated =
            pair_state_at(pair, &masses, elements, center, center_velocity, 1.0, 0.0).unwrap();
        assert!((propagated[0].position.0[0] + 1.0).abs() < 1e-10);
        assert!((propagated[0].velocity.0[1] + 0.5).abs() < 1e-10);
        let later = pair_state_at(
            pair,
            &masses,
            elements,
            center,
            center_velocity,
            1.0,
            2.0 * std::f64::consts::PI,
        )
        .unwrap();
        assert!((later[0].position.0[0] - 1.0).abs() < 1e-10);
        assert!((later[1].position.0[0] + 1.0).abs() < 1e-10);
    }

    #[test]
    fn unequal_mass_pair_keeps_barycenter_and_eccentricity() {
        let pair = OrbitPair::new(PhenomenonId::new(1), PhenomenonId::new(2)).unwrap();
        let mu: f64 = 3.0;
        let a = 4.0;
        let e = 0.25;
        let radius = a * (1.0 - e);
        let speed = (mu * (1.0 + e) / (a * (1.0 - e))).sqrt();
        let masses = [
            body(1, 1.0, [0.0, 0.0, 0.0], [0.0, 0.0, 0.0]),
            body(2, 2.0, [radius, 0.0, 0.0], [0.0, speed, 0.0]),
        ];
        let (elements, center, center_velocity) = elements_from_state(pair, &masses, 1.0).unwrap();
        assert!((elements.semi_major_axis - a).abs() < 1e-10);
        assert!((elements.eccentricity - e).abs() < 1e-10);
        let state =
            pair_state_at(pair, &masses, elements, center, center_velocity, 1.0, 0.0).unwrap();
        let barycenter = state[0]
            .position
            .scale(state[0].mass)
            .add(state[1].position.scale(state[1].mass))
            .scale(1.0 / 3.0);
        assert!(barycenter.subtract(center).magnitude() < 1e-10);
        assert!((state[0].position.subtract(state[1].position).magnitude() - radius).abs() < 1e-9);
    }

    #[test]
    fn propagated_center_of_mass_moves_with_its_velocity() {
        let pair = OrbitPair::new(PhenomenonId::new(1), PhenomenonId::new(2)).unwrap();
        let masses = [
            body(1, 1.0, [-1.0, 0.0, 0.0], [1.0, -0.5, 0.0]),
            body(2, 1.0, [1.0, 0.0, 0.0], [1.0, 0.5, 0.0]),
        ];
        let (elements, center, center_velocity) = elements_from_state(pair, &masses, 1.0).unwrap();
        let later =
            pair_state_at(pair, &masses, elements, center, center_velocity, 1.0, 2.0).unwrap();
        let moved_center = later[0].position.add(later[1].position).scale(0.5);
        assert!(moved_center.subtract(Vec3([2.0, 0.0, 0.0])).magnitude() < 1e-10);
    }

    #[test]
    fn near_periapsis_high_eccentricity_propagation_stays_finite() {
        let pair = OrbitPair::new(PhenomenonId::new(1), PhenomenonId::new(2)).unwrap();
        let masses = [
            body(1, 1.0, [0.0; 3], [0.0; 3]),
            body(2, 1.0, [0.0; 3], [0.0; 3]),
        ];
        let elements = OrbitalElements {
            semi_major_axis: 10.0,
            eccentricity: 0.999,
            inclination: 0.4,
            longitude_ascending_node: 0.2,
            argument_periapsis: 0.7,
            mean_anomaly: 1.0e-5,
        };
        let state = pair_state_at(
            pair,
            &masses,
            elements,
            Vec3([0.0; 3]),
            Vec3([0.0; 3]),
            1.0,
            0.0,
        )
        .unwrap();
        assert!(state
            .iter()
            .all(|body| body.position.is_finite() && body.velocity.is_finite()));
    }

    #[test]
    fn retrograde_equatorial_and_inclined_states_round_trip() {
        let pair = OrbitPair::new(PhenomenonId::new(1), PhenomenonId::new(2)).unwrap();
        let masses = [
            body(1, 1.0, [0.0; 3], [0.0; 3]),
            body(2, 1.0, [0.0; 3], [0.0; 3]),
        ];
        for inclination in [std::f64::consts::PI, 2.2] {
            let original = OrbitalElements {
                semi_major_axis: 3.0,
                eccentricity: 0.35,
                inclination,
                longitude_ascending_node: 1.1,
                argument_periapsis: 0.7,
                mean_anomaly: 2.4,
            };
            let state = pair_state_at(
                pair,
                &masses,
                original,
                Vec3([0.0; 3]),
                Vec3([0.0; 3]),
                1.0,
                0.0,
            )
            .unwrap();
            let (recovered, center, center_velocity) =
                elements_from_state(pair, &state, 1.0).unwrap();
            let rebuilt =
                pair_state_at(pair, &state, recovered, center, center_velocity, 1.0, 0.0).unwrap();
            for index in 0..2 {
                assert!(
                    rebuilt[index]
                        .position
                        .subtract(state[index].position)
                        .magnitude()
                        < 1e-9,
                    "inclination={inclination}"
                );
                assert!(
                    rebuilt[index]
                        .velocity
                        .subtract(state[index].velocity)
                        .magnitude()
                        < 1e-9,
                    "inclination={inclination}"
                );
            }
        }
    }

    #[test]
    fn radial_unbound_and_invalid_gravity_states_are_rejected() {
        let pair = OrbitPair::new(PhenomenonId::new(1), PhenomenonId::new(2)).unwrap();
        let radial = [
            body(1, 1.0, [-1.0, 0.0, 0.0], [0.5, 0.0, 0.0]),
            body(2, 1.0, [1.0, 0.0, 0.0], [-0.5, 0.0, 0.0]),
        ];
        assert_eq!(
            elements_from_state(pair, &radial, 1.0),
            Err(OrbitError::RadialDegeneracy)
        );
        let unbound = [
            body(1, 1.0, [-1.0, 0.0, 0.0], [0.0, -2.0, 0.0]),
            body(2, 1.0, [1.0, 0.0, 0.0], [0.0, 2.0, 0.0]),
        ];
        assert_eq!(
            elements_from_state(pair, &unbound, 1.0),
            Err(OrbitError::UnsupportedConic)
        );
        assert_eq!(
            elements_from_state(pair, &unbound, 0.0),
            Err(OrbitError::InvalidInput)
        );
        assert_eq!(
            OrbitPair::new(PhenomenonId::new(1), PhenomenonId::new(1)),
            Err(OrbitError::DuplicateMember)
        );
    }
}
