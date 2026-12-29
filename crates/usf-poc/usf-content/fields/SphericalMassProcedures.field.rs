//! Derived spatial acceleration structure for spherical Mass Field procedures.
//!
//! The procedure slice remains authoritative. This octree is rebuilt from
//! that slice when a Field representation is prepared and is only an index for
//! spatial queries: density uses sphere-aware broad-phase pruning, while
//! gravity uses exact leaf interactions and Barnes–Hut monopoles for distant
//! cells.

use crate::{math::Vec3, usf_content::fields::mass::MassContribution};

const LEAF_CAPACITY: usize = 8;
const MAX_DEPTH: u8 = 32;
// For small source sets, building and walking an octree costs more than an
// exact scan. Keep those procedures directly addressable and reserve the tree
// for workloads where its construction can pay for itself.
pub(crate) const DIRECT_SOURCE_LIMIT: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SpatialIndexError {
    InvalidContribution,
    NumericalOverflow,
}

/// A typed Field procedure that contains a spherical mass source, if any.
/// Root/background procedures deliberately do not enter the spatial tree.
pub(crate) trait SphericalMassSource {
    fn spherical_mass(&self) -> Option<MassContribution>;
}

impl SphericalMassSource for MassContribution {
    fn spherical_mass(&self) -> Option<MassContribution> {
        Some(*self)
    }
}

#[derive(Clone)]
pub(crate) struct SphericalMassIndex {
    root: Option<Box<Node>>,
    direct_spheres: Option<Vec<DirectSphere>>,
}

#[derive(Clone, Copy)]
struct DirectSphere {
    position: Vec3,
    radius: f64,
    average_density: f64,
    total_mass: f64,
}

#[derive(Clone)]
struct Node {
    center: Vec3,
    half_extent: f64,
    max_radius: f64,
    total_mass: f64,
    center_of_mass: Vec3,
    indices: Vec<usize>,
    children: [Option<Box<Node>>; 8],
}

impl SphericalMassIndex {
    pub(crate) fn new<S: SphericalMassSource>(procedures: &[S]) -> Result<Self, SpatialIndexError> {
        let indices = procedures
            .iter()
            .enumerate()
            .filter_map(|(index, procedure)| procedure.spherical_mass().map(|_| index))
            .collect::<Vec<_>>();
        for index in &indices {
            if !procedures[*index]
                .spherical_mass()
                .is_some_and(MassContribution::is_valid)
            {
                return Err(SpatialIndexError::InvalidContribution);
            }
        }

        if indices.len() <= DIRECT_SOURCE_LIMIT {
            let direct_spheres = indices
                .iter()
                .map(|&index| {
                    let contribution = sphere_at(procedures, index);
                    let total_mass = contribution
                        .total_mass()
                        .ok_or(SpatialIndexError::InvalidContribution)?;
                    Ok(DirectSphere {
                        position: contribution.position,
                        radius: contribution.radius,
                        average_density: contribution.average_density,
                        total_mass,
                    })
                })
                .collect::<Result<Vec<_>, SpatialIndexError>>()?;
            return Ok(Self {
                root: None,
                direct_spheres: Some(direct_spheres),
            });
        }

        let root = if indices.is_empty() {
            None
        } else {
            let (center, half_extent) = root_cube(procedures, &indices)?;
            Some(Box::new(Node::build(
                procedures,
                center,
                half_extent,
                indices,
                0,
            )?))
        };

        Ok(Self {
            root,
            direct_spheres: None,
        })
    }

    pub(crate) fn density_at<S: SphericalMassSource>(
        &self,
        procedures: &[S],
        position: Vec3,
        baseline_density: f64,
    ) -> Result<f64, SpatialIndexError> {
        let mut density = baseline_density;
        if let Some(spheres) = &self.direct_spheres {
            for sphere in spheres {
                let distance_squared = sphere.position.subtract(position).squared_length();
                if !distance_squared.is_finite() {
                    return Err(SpatialIndexError::NumericalOverflow);
                }
                if distance_squared <= sphere.radius * sphere.radius {
                    density += sphere.average_density;
                    if !density.is_finite() {
                        return Err(SpatialIndexError::NumericalOverflow);
                    }
                }
            }
            return Ok(density);
        }
        if let Some(root) = &self.root {
            root.add_density(procedures, position, &mut density)?;
        }
        density
            .is_finite()
            .then_some(density)
            .ok_or(SpatialIndexError::NumericalOverflow)
    }

    pub(crate) fn acceleration_at<S: SphericalMassSource>(
        &self,
        procedures: &[S],
        position: Vec3,
        gravitational_constant: f64,
        softening: Option<f64>,
        opening_angle: f64,
        baseline: Vec3,
    ) -> Result<Vec3, SpatialIndexError> {
        let mut acceleration = baseline;
        if let Some(spheres) = &self.direct_spheres {
            for sphere in spheres {
                add_prepared_sphere_acceleration(
                    &mut acceleration,
                    *sphere,
                    position,
                    gravitational_constant,
                    softening,
                )?;
            }
            return acceleration
                .is_finite()
                .then_some(acceleration)
                .ok_or(SpatialIndexError::NumericalOverflow);
        }
        if let Some(root) = &self.root {
            root.add_acceleration(
                procedures,
                position,
                gravitational_constant,
                softening,
                opening_angle,
                &mut acceleration,
            )?;
        }
        acceleration
            .is_finite()
            .then_some(acceleration)
            .ok_or(SpatialIndexError::NumericalOverflow)
    }
}

/// Evaluate a batch of points from the same procedural source set. Small
/// fields use this fused path so callers that need many samples pay for source
/// preparation once, then do only the exact sphere law per pair.
pub(crate) fn direct_acceleration_samples<S: SphericalMassSource>(
    procedures: &[S],
    positions: &[Vec3],
    gravitational_constant: f64,
    softening: Option<f64>,
    baseline: Vec3,
) -> Result<Vec<Vec3>, SpatialIndexError> {
    let spheres = procedures
        .iter()
        .filter_map(SphericalMassSource::spherical_mass)
        .map(|contribution| {
            let total_mass = contribution
                .total_mass()
                .ok_or(SpatialIndexError::InvalidContribution)?;
            Ok(DirectSphere {
                position: contribution.position,
                radius: contribution.radius,
                average_density: contribution.average_density,
                total_mass,
            })
        })
        .collect::<Result<Vec<_>, SpatialIndexError>>()?;
    positions
        .iter()
        .map(|position| {
            let mut acceleration = baseline;
            for sphere in &spheres {
                add_prepared_sphere_acceleration(
                    &mut acceleration,
                    *sphere,
                    *position,
                    gravitational_constant,
                    softening,
                )?;
            }
            acceleration
                .is_finite()
                .then_some(acceleration)
                .ok_or(SpatialIndexError::NumericalOverflow)
        })
        .collect()
}

/// Evaluate an isolated, non-overlapping source/target set by unordered pairs.
/// Newton's third law lets each pair share one distance and denominator. An
/// overlapping pair returns `None`, since its uniform-sphere interior law is
/// not symmetric and must use the general directed sampler above.
pub(crate) fn direct_pair_accelerations<S: SphericalMassSource>(
    procedures: &[S],
    positions: &[Vec3],
    gravitational_constant: f64,
    softening: f64,
    baseline: Vec3,
) -> Result<Option<Vec<Vec3>>, SpatialIndexError> {
    let spheres = procedures
        .iter()
        .filter_map(SphericalMassSource::spherical_mass)
        .map(|contribution| {
            let total_mass = contribution
                .total_mass()
                .ok_or(SpatialIndexError::InvalidContribution)?;
            Ok(DirectSphere {
                position: contribution.position,
                radius: contribution.radius,
                average_density: contribution.average_density,
                total_mass,
            })
        })
        .collect::<Result<Vec<_>, SpatialIndexError>>()?;
    if spheres.len() != positions.len() {
        return Ok(None);
    }
    if spheres
        .iter()
        .zip(positions)
        .any(|(sphere, position)| sphere.position != *position)
    {
        return Ok(None);
    }
    let mut accelerations = vec![baseline; positions.len()];
    for first in 0..spheres.len() {
        for second in (first + 1)..spheres.len() {
            let displacement = positions[second].subtract(positions[first]);
            let distance_squared = displacement.squared_length();
            if !distance_squared.is_finite() {
                return Err(SpatialIndexError::NumericalOverflow);
            }
            let first_radius = spheres[first].radius;
            let second_radius = spheres[second].radius;
            let maximum_radius = first_radius.max(second_radius);
            if distance_squared < maximum_radius * maximum_radius {
                return Ok(None);
            }
            let softened_distance_squared = distance_squared + softening * softening;
            let scale = gravitational_constant
                / (softened_distance_squared * softened_distance_squared.sqrt());
            accelerations[first] =
                accelerations[first].add(displacement.scale(scale * spheres[second].total_mass));
            accelerations[second] = accelerations[second]
                .subtract(displacement.scale(scale * spheres[first].total_mass));
        }
    }
    if accelerations.iter().all(|value| value.is_finite()) {
        Ok(Some(accelerations))
    } else {
        Err(SpatialIndexError::NumericalOverflow)
    }
}

impl Node {
    fn build<S: SphericalMassSource>(
        procedures: &[S],
        center: Vec3,
        half_extent: f64,
        indices: Vec<usize>,
        depth: u8,
    ) -> Result<Self, SpatialIndexError> {
        let mut total_mass = 0.0;
        let mut weighted_position = Vec3([0.0; 3]);
        let mut max_radius: f64 = 0.0;
        for &index in &indices {
            let contribution = sphere_at(procedures, index);
            let mass = contribution
                .total_mass()
                .ok_or(SpatialIndexError::InvalidContribution)?;
            total_mass += mass;
            weighted_position = weighted_position.add(contribution.position.scale(mass));
            max_radius = max_radius.max(contribution.radius);
        }
        if !total_mass.is_finite() || !weighted_position.is_finite() {
            return Err(SpatialIndexError::NumericalOverflow);
        }
        let center_of_mass = if total_mass > 0.0 {
            weighted_position.scale(total_mass.recip())
        } else {
            center
        };
        if !center_of_mass.is_finite() {
            return Err(SpatialIndexError::NumericalOverflow);
        }

        let can_split = indices.len() > LEAF_CAPACITY
            && depth < MAX_DEPTH
            && half_extent > 0.0
            && half_extent.is_finite();
        let mut children = std::array::from_fn(|_| None);
        let mut leaf_indices = indices;

        if can_split {
            let child_half = half_extent * 0.5;
            let mut buckets: [Vec<usize>; 8] = std::array::from_fn(|_| Vec::new());
            for index in &leaf_indices {
                let position = sphere_at(procedures, *index).position;
                let octant = usize::from(position.0[0] >= center.0[0])
                    | (usize::from(position.0[1] >= center.0[1]) << 1)
                    | (usize::from(position.0[2] >= center.0[2]) << 2);
                buckets[octant].push(*index);
            }

            let largest_bucket = buckets.iter().map(Vec::len).max().unwrap_or_default();
            if largest_bucket < leaf_indices.len() {
                leaf_indices.clear();
                for (octant, bucket) in buckets.into_iter().enumerate() {
                    if bucket.is_empty() {
                        continue;
                    }
                    let child_center = Vec3(std::array::from_fn(|axis| {
                        center.0[axis]
                            + if octant & (1 << axis) == 0 {
                                -child_half
                            } else {
                                child_half
                            }
                    }));
                    children[octant] = Some(Box::new(Self::build(
                        procedures,
                        child_center,
                        child_half,
                        bucket,
                        depth + 1,
                    )?));
                }
            }
        }

        Ok(Self {
            center,
            half_extent,
            max_radius,
            total_mass,
            center_of_mass,
            indices: leaf_indices,
            children,
        })
    }

    fn add_density<S: SphericalMassSource>(
        &self,
        procedures: &[S],
        position: Vec3,
        density: &mut f64,
    ) -> Result<(), SpatialIndexError> {
        let outside_distance_squared =
            squared_distance_to_cube(position, self.center, self.half_extent);
        if !outside_distance_squared.is_finite() {
            return Err(SpatialIndexError::NumericalOverflow);
        }
        if outside_distance_squared > self.max_radius * self.max_radius {
            return Ok(());
        }

        if self.is_leaf() {
            for &index in &self.indices {
                let contribution = sphere_at(procedures, index);
                let distance_squared = contribution.position.subtract(position).squared_length();
                if !distance_squared.is_finite() {
                    return Err(SpatialIndexError::NumericalOverflow);
                }
                if distance_squared <= contribution.radius * contribution.radius {
                    *density += contribution.average_density;
                    if !density.is_finite() {
                        return Err(SpatialIndexError::NumericalOverflow);
                    }
                }
            }
            return Ok(());
        }

        for child in self.children.iter().flatten() {
            child.add_density(procedures, position, density)?;
        }
        Ok(())
    }

    fn add_acceleration<S: SphericalMassSource>(
        &self,
        procedures: &[S],
        position: Vec3,
        gravitational_constant: f64,
        softening: Option<f64>,
        opening_angle: f64,
        acceleration: &mut Vec3,
    ) -> Result<(), SpatialIndexError> {
        if self.total_mass == 0.0 {
            return Ok(());
        }

        let to_center_of_mass = self.center_of_mass.subtract(position);
        let distance_squared = to_center_of_mass.squared_length();
        if !distance_squared.is_finite() {
            return Err(SpatialIndexError::NumericalOverflow);
        }
        let distance = distance_squared.sqrt();
        let node_radius = 3.0_f64.sqrt() * self.half_extent;
        let far_from_sources = distance > node_radius + self.max_radius;
        let may_aggregate = !self.is_leaf()
            && far_from_sources
            && distance > 0.0
            && (2.0 * self.half_extent) / distance < opening_angle;

        if may_aggregate {
            add_point_mass_acceleration(
                acceleration,
                to_center_of_mass,
                self.total_mass,
                gravitational_constant,
                softening,
            )?;
            return Ok(());
        }

        if self.is_leaf() {
            for &index in &self.indices {
                add_sphere_acceleration(
                    acceleration,
                    sphere_at(procedures, index),
                    position,
                    gravitational_constant,
                    softening,
                )?;
            }
        } else {
            for child in self.children.iter().flatten() {
                child.add_acceleration(
                    procedures,
                    position,
                    gravitational_constant,
                    softening,
                    opening_angle,
                    acceleration,
                )?;
            }
        }
        Ok(())
    }

    fn is_leaf(&self) -> bool {
        self.children.iter().all(Option::is_none)
    }
}

fn sphere_at<S: SphericalMassSource>(procedures: &[S], index: usize) -> MassContribution {
    procedures[index]
        .spherical_mass()
        .expect("spatial tree indices refer only to spherical procedures")
}

fn root_cube<S: SphericalMassSource>(
    procedures: &[S],
    indices: &[usize],
) -> Result<(Vec3, f64), SpatialIndexError> {
    let first = sphere_at(procedures, indices[0]);
    let mut minimum = first.position.0;
    let mut maximum = minimum;
    let mut largest_radius: f64 = first.radius;
    for index in &indices[1..] {
        let contribution = sphere_at(procedures, *index);
        for axis in 0..3 {
            minimum[axis] = minimum[axis].min(contribution.position.0[axis]);
            maximum[axis] = maximum[axis].max(contribution.position.0[axis]);
        }
        largest_radius = largest_radius.max(contribution.radius);
    }
    let center = Vec3(std::array::from_fn(|axis| {
        minimum[axis] * 0.5 + maximum[axis] * 0.5
    }));
    let span = std::array::from_fn::<_, 3, _>(|axis| maximum[axis] * 0.5 - minimum[axis] * 0.5);
    let half_extent = span.into_iter().fold(0.0_f64, f64::max).max(largest_radius);
    if !center.is_finite() || !half_extent.is_finite() {
        return Err(SpatialIndexError::NumericalOverflow);
    }
    Ok((center, half_extent))
}

fn squared_distance_to_cube(position: Vec3, center: Vec3, half_extent: f64) -> f64 {
    let mut distance_squared = 0.0;
    for axis in 0..3 {
        let offset = (position.0[axis] - center.0[axis]).abs() - half_extent;
        if offset > 0.0 {
            distance_squared += offset * offset;
        }
    }
    distance_squared
}

fn add_sphere_acceleration(
    acceleration: &mut Vec3,
    contribution: MassContribution,
    position: Vec3,
    gravitational_constant: f64,
    softening: Option<f64>,
) -> Result<(), SpatialIndexError> {
    let mass = contribution
        .total_mass()
        .ok_or(SpatialIndexError::InvalidContribution)?;
    add_prepared_sphere_acceleration(
        acceleration,
        DirectSphere {
            position: contribution.position,
            radius: contribution.radius,
            average_density: contribution.average_density,
            total_mass: mass,
        },
        position,
        gravitational_constant,
        softening,
    )
}

fn add_prepared_sphere_acceleration(
    acceleration: &mut Vec3,
    sphere: DirectSphere,
    position: Vec3,
    gravitational_constant: f64,
    softening: Option<f64>,
) -> Result<(), SpatialIndexError> {
    let displacement = sphere.position.subtract(position);
    let distance_squared = displacement.squared_length();
    if !distance_squared.is_finite() {
        return Err(SpatialIndexError::NumericalOverflow);
    }
    let enclosed_mass = if distance_squared < sphere.radius * sphere.radius {
        let distance = distance_squared.sqrt();
        sphere.total_mass * (distance / sphere.radius).powi(3)
    } else {
        sphere.total_mass
    };
    add_point_mass_acceleration(
        acceleration,
        displacement,
        enclosed_mass,
        gravitational_constant,
        softening,
    )
}

fn add_point_mass_acceleration(
    acceleration: &mut Vec3,
    displacement: Vec3,
    mass: f64,
    gravitational_constant: f64,
    softening: Option<f64>,
) -> Result<(), SpatialIndexError> {
    let distance_squared = displacement.squared_length();
    let softened_distance_squared = softening.map_or(distance_squared, |softening| {
        distance_squared + softening * softening
    });
    if !distance_squared.is_finite() || !softened_distance_squared.is_finite() {
        return Err(SpatialIndexError::NumericalOverflow);
    }
    let scale = if distance_squared == 0.0 {
        0.0
    } else {
        gravitational_constant / (softened_distance_squared * softened_distance_squared.sqrt())
            * mass
    };
    let next = acceleration.add(displacement.scale(scale));
    if !scale.is_finite() || !next.is_finite() {
        return Err(SpatialIndexError::NumericalOverflow);
    }
    *acceleration = next;
    Ok(())
}
