//! Elliptic two-body mechanics used by the gravity POC's orbital representation.
//! This is POC content and deliberately does not define orbit concepts in USF Core.

use crate::{
    math::Vec3,
    usf_content::phenomena::point_mass::{PhenomenonId, PointMassBody},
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
    /// Stable content-facing name for this authored orbital value.
    pub const TYPE_NAME: &'static str = "OrbitalElements";

    /// Property order and names for the POC's editable orbital value.
    pub const PROPERTY_IDS: [&'static str; 6] = [
        "semi_major_axis",
        "eccentricity",
        "inclination",
        "longitude_ascending_node",
        "argument_periapsis",
        "mean_anomaly",
    ];

    /// Return the editable scalar properties in [`Self::PROPERTY_IDS`] order.
    pub fn property_values(self) -> [(&'static str, f64); 6] {
        [
            (Self::PROPERTY_IDS[0], self.semi_major_axis),
            (Self::PROPERTY_IDS[1], self.eccentricity),
            (Self::PROPERTY_IDS[2], self.inclination),
            (Self::PROPERTY_IDS[3], self.longitude_ascending_node),
            (Self::PROPERTY_IDS[4], self.argument_periapsis),
            (Self::PROPERTY_IDS[5], self.mean_anomaly),
        ]
    }

    /// Build this value from scalar properties in [`Self::PROPERTY_IDS`] order.
    pub fn from_property_values(values: [f64; 6]) -> Self {
        Self {
            semi_major_axis: values[0],
            eccentricity: values[1],
            inclination: values[2],
            longitude_ascending_node: values[3],
            argument_periapsis: values[4],
            mean_anomaly: values[5],
        }
    }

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
    masses: &[PointMassBody],
    gravitational_constant: f64,
) -> Result<(OrbitalElements, Vec3, Vec3), OrbitError> {
    if !gravitational_constant.is_finite() || gravitational_constant <= 0.0 {
        return Err(OrbitError::InvalidInput);
    }
    let first = unique_member(masses, pair.first)?;
    let second = unique_member(masses, pair.second)?;
    let first_mass = first.state().mass().ok_or(OrbitError::InvalidInput)?;
    let second_mass = second.state().mass().ok_or(OrbitError::InvalidInput)?;
    let total_mass = first_mass + second_mass;
    if !first_mass.is_finite()
        || !second_mass.is_finite()
        || first_mass <= 0.0
        || second_mass <= 0.0
        || !total_mass.is_finite()
    {
        return Err(OrbitError::InvalidInput);
    }
    let mu = gravitational_constant * total_mass;
    let r = second.state().position.subtract(first.state().position);
    let v = second.state().velocity.subtract(first.state().velocity);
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
    let first_mass = first.state().mass().ok_or(OrbitError::InvalidInput)?;
    let second_mass = second.state().mass().ok_or(OrbitError::InvalidInput)?;
    let total = first_mass + second_mass;
    let barycenter = first
        .state()
        .position
        .scale(first_mass / total)
        .add(second.state().position.scale(second_mass / total));
    let barycenter_velocity = first
        .state()
        .velocity
        .scale(first_mass / total)
        .add(second.state().velocity.scale(second_mass / total));
    if !barycenter.is_finite() || !barycenter_velocity.is_finite() {
        return Err(OrbitError::NumericalFailure);
    }
    Ok((elements, barycenter, barycenter_velocity))
}

/// Propagate an elliptic pair by elapsed simulation time and return its
/// barycentric body states. Pair order is canonical by Phenomenon ID.
pub fn pair_state_at(
    pair: OrbitPair,
    masses: &[PointMassBody],
    elements: OrbitalElements,
    barycenter: Vec3,
    barycenter_velocity: Vec3,
    gravitational_constant: f64,
    elapsed_seconds: f64,
) -> Result<[PointMassBody; 2], OrbitError> {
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
    let first_mass = first.state().mass().ok_or(OrbitError::InvalidInput)?;
    let second_mass = second.state().mass().ok_or(OrbitError::InvalidInput)?;
    if !first_mass.is_finite()
        || !second_mass.is_finite()
        || first_mass <= 0.0
        || second_mass <= 0.0
    {
        return Err(OrbitError::InvalidInput);
    }
    let total = first_mass + second_mass;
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
    let first_mass_fraction = first_mass / total;
    let second_mass_fraction = second_mass / total;
    let a = PointMassBody::new(
        pair.first,
        crate::usf_content::semantic_states::spherical_mass::SphericalMass {
            radius: first.state().radius,
            average_density: first.state().average_density,
            position: current_barycenter.subtract(r.scale(second_mass_fraction)),
            velocity: barycenter_velocity.subtract(v.scale(second_mass_fraction)),
            total_mass: first_mass,
        },
    );
    let b = PointMassBody::new(
        pair.second,
        crate::usf_content::semantic_states::spherical_mass::SphericalMass {
            radius: second.state().radius,
            average_density: second.state().average_density,
            position: current_barycenter.add(r.scale(first_mass_fraction)),
            velocity: barycenter_velocity.add(v.scale(first_mass_fraction)),
            total_mass: second_mass,
        },
    );
    if !a.state().position.is_finite()
        || !a.state().velocity.is_finite()
        || !b.state().position.is_finite()
        || !b.state().velocity.is_finite()
    {
        return Err(OrbitError::NumericalFailure);
    }
    Ok([a, b])
}

fn unique_member(masses: &[PointMassBody], id: PhenomenonId) -> Result<&PointMassBody, OrbitError> {
    let mut matching = masses.iter().filter(|mass| mass.id() == id);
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
