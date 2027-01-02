//! Local parent-surface refinement around a finer-scale aperture.
//!
//! This module owns the partition boundary contract: correspondence queries
//! stay within a bounded parent chart, and the refined band pins its outer ring
//! to the exact piecewise-linear boundary of the parent mesh it replaces.
use std::sync::Arc;

use usf_core::runtime::SurfaceMeshMorphSnapshot;
use usf_core::{ChildCell, Scale, ScalePathAddress};

use super::{ImplicitShape, SurfaceMesh};

pub(super) fn build_transition(
    shape: &std::sync::Arc<dyn ImplicitShape>,
    samples_per_axis: usize,
    parent_address: &ScalePathAddress,
    child_cell: ChildCell,
    parent_scale: Scale,
    parent_mesh: &SurfaceMesh,
    child_mesh: &SurfaceMesh,
) -> Option<(SurfaceMeshMorphSnapshot, SurfaceMeshMorphSnapshot)> {
    let child_bounds = child_cell.bounds_in_parent();
    let mut parent_index = SurfaceTriangleIndex::new(parent_mesh, samples_per_axis);
    let child_morph = child_morph(
        samples_per_axis,
        parent_scale,
        parent_mesh,
        child_mesh,
        child_bounds,
        &mut parent_index,
    )?;
    let outer_bounds = outer_bounds(samples_per_axis, child_bounds);
    if (0..3).any(|axis| outer_bounds[0][axis] >= outer_bounds[1][axis]) {
        return Some((child_morph, empty_strip(parent_scale)));
    }
    // Let shape content opt out only when it can prove this band contains no
    // zero surface. Coarse triangle bounds are insufficient: refined SDF
    // sampling can discover a feature that the parent's mesh missed.
    let surface_may_intersect =
        shape.surface_may_intersect_chart_bounds(parent_address, outer_bounds);
    if !surface_may_intersect {
        return Some((child_morph, empty_strip(parent_scale)));
    }
    let divisions = std::array::from_fn(|axis| {
        (((outer_bounds[1][axis] - outer_bounds[0][axis])
            * (samples_per_axis * usize::from(Scale::RADIX)) as f64)
            .round() as usize)
            .max(1)
    });
    let strip = SurfaceMesh::sample_implicit_region(
        shape,
        parent_address,
        outer_bounds[0],
        outer_bounds[1],
        divisions,
    );
    let max_distance = 2.0 / samples_per_axis as f64;
    let boundary_segments = surface_boundary_segments(parent_mesh, outer_bounds);
    let mut source_vertices = Vec::with_capacity(strip.vertices.len());
    let mut target_vertices = Vec::with_capacity(strip.vertices.len());
    for point in strip.vertices.iter().copied() {
        if let Some(boundary) =
            closest_outer_boundary_point(point, outer_bounds, &boundary_segments)
        {
            // Boundary vertices are pinned to the parent surface, so a nearest
            // triangle query cannot change either endpoint of their morph.
            source_vertices.push(boundary);
            target_vertices.push(boundary);
        } else {
            source_vertices.push(
                parent_index
                    .closest_point(parent_mesh, point, max_distance)
                    .unwrap_or(point),
            );
            target_vertices.push(point);
        }
    }
    Some((
        child_morph,
        SurfaceMeshMorphSnapshot {
            parent_scale,
            source_vertices: Arc::from(source_vertices),
            target_vertices: Arc::from(target_vertices),
            triangles: Arc::clone(&strip.triangles),
            replacement_bounds: Some(outer_bounds),
        },
    ))
}

fn child_morph(
    samples_per_axis: usize,
    parent_scale: Scale,
    parent_mesh: &SurfaceMesh,
    child_mesh: &SurfaceMesh,
    child_bounds: [[f64; 3]; 2],
    parent_index: &mut SurfaceTriangleIndex,
) -> Option<SurfaceMeshMorphSnapshot> {
    let max_distance = 2.0 / samples_per_axis as f64;
    let source_vertices = child_mesh
        .vertices
        .iter()
        .map(|point| {
            let in_parent = child_to_parent(*point, child_bounds);
            let Some(coarse) = parent_index.closest_point(parent_mesh, in_parent, max_distance)
            else {
                return Some(*point);
            };
            let child_point = parent_to_child(coarse, child_bounds);
            if child_point
                .iter()
                .any(|coordinate| *coordinate < -1.0e-8 || *coordinate > 1.0 + 1.0e-8)
            {
                Some(*point)
            } else {
                Some(child_point)
            }
        })
        .collect::<Option<Vec<_>>>()?;
    Some(SurfaceMeshMorphSnapshot {
        parent_scale,
        source_vertices: Arc::from(source_vertices),
        target_vertices: Arc::clone(&child_mesh.vertices),
        triangles: Arc::clone(&child_mesh.triangles),
        replacement_bounds: None,
    })
}

fn outer_bounds(samples_per_axis: usize, child_bounds: [[f64; 3]; 2]) -> [[f64; 3]; 2] {
    let coarse_step = 1.0 / samples_per_axis as f64;
    std::array::from_fn(|side| {
        std::array::from_fn(|axis| {
            let edge = child_bounds[side][axis];
            let grid = if side == 0 {
                ((edge - coarse_step) / coarse_step).floor() * coarse_step
            } else {
                ((edge + coarse_step) / coarse_step).ceil() * coarse_step
            };
            grid.clamp(0.0, 1.0)
        })
    })
}

fn empty_strip(parent_scale: Scale) -> SurfaceMeshMorphSnapshot {
    SurfaceMeshMorphSnapshot {
        parent_scale,
        source_vertices: Arc::from([]),
        target_vertices: Arc::from([]),
        triangles: Arc::from([]),
        replacement_bounds: None,
    }
}

fn child_to_parent(child: [f64; 3], bounds: [[f64; 3]; 2]) -> [f64; 3] {
    std::array::from_fn(|row| bounds[0][row] + child[row] * (bounds[1][row] - bounds[0][row]))
}

fn parent_to_child(parent: [f64; 3], bounds: [[f64; 3]; 2]) -> [f64; 3] {
    std::array::from_fn(|axis| {
        (parent[axis] - bounds[0][axis]) / (bounds[1][axis] - bounds[0][axis])
    })
}

/// Uniform parent-chart bins bound each correspondence search to nearby
/// triangles. A generation stamp deduplicates triangles spanning several bins.
struct SurfaceTriangleIndex {
    divisions: usize,
    cells: Vec<Vec<usize>>,
    visited: Vec<u32>,
    generation: u32,
}

impl SurfaceTriangleIndex {
    fn new(mesh: &SurfaceMesh, divisions: usize) -> Self {
        // This is an acceleration grid, not the geometry's sampling grid.
        // Keep its memory bounded even if authored mesh resolution grows.
        let divisions = divisions.clamp(1, 32);
        let mut index = Self {
            divisions,
            cells: vec![Vec::new(); divisions * divisions * divisions],
            visited: vec![0; mesh.triangles.len()],
            generation: 0,
        };
        for (triangle_index, triangle) in mesh.triangles.iter().enumerate() {
            let vertices = triangle.map(|vertex| mesh.vertices[vertex as usize]);
            let min = std::array::from_fn(|axis| {
                vertices
                    .iter()
                    .map(|point| point[axis])
                    .fold(f64::INFINITY, f64::min)
            });
            let max = std::array::from_fn(|axis| {
                vertices
                    .iter()
                    .map(|point| point[axis])
                    .fold(f64::NEG_INFINITY, f64::max)
            });
            let lower = index.cell_range(min);
            let upper = index.cell_range(max);
            for z in lower[2]..=upper[2] {
                for y in lower[1]..=upper[1] {
                    for x in lower[0]..=upper[0] {
                        let cell = index.cell_index([x, y, z]);
                        index.cells[cell].push(triangle_index);
                    }
                }
            }
        }
        index
    }

    fn cell_range(&self, point: [f64; 3]) -> [usize; 3] {
        point.map(|coordinate| {
            ((coordinate.clamp(0.0, 1.0) * self.divisions as f64).floor() as usize)
                .min(self.divisions - 1)
        })
    }

    fn cell_index(&self, cell: [usize; 3]) -> usize {
        (cell[2] * self.divisions + cell[1]) * self.divisions + cell[0]
    }

    fn closest_point(
        &mut self,
        mesh: &SurfaceMesh,
        point: [f64; 3],
        max_distance: f64,
    ) -> Option<[f64; 3]> {
        if mesh.triangles.is_empty() || !max_distance.is_finite() || max_distance < 0.0 {
            return None;
        }
        self.generation = self.generation.wrapping_add(1);
        if self.generation == 0 {
            self.visited.fill(0);
            self.generation = 1;
        }
        let raw_lower = self.cell_range(point.map(|coordinate| coordinate - max_distance));
        let raw_upper = self.cell_range(point.map(|coordinate| coordinate + max_distance));
        let lower = raw_lower.map(|cell| cell.saturating_sub(1));
        let upper = raw_upper.map(|cell| cell.saturating_add(1).min(self.divisions - 1));
        let mut best = None;
        let mut best_distance_squared = max_distance * max_distance;
        for z in lower[2]..=upper[2] {
            for y in lower[1]..=upper[1] {
                for x in lower[0]..=upper[0] {
                    let cell = self.cell_index([x, y, z]);
                    for triangle_index in self.cells[cell].iter().copied() {
                        if self.visited[triangle_index] == self.generation {
                            continue;
                        }
                        self.visited[triangle_index] = self.generation;
                        let triangle = mesh.triangles[triangle_index];
                        let candidate = closest_point_on_triangle(
                            point,
                            mesh.vertices[triangle[0] as usize],
                            mesh.vertices[triangle[1] as usize],
                            mesh.vertices[triangle[2] as usize],
                        );
                        let distance = squared_distance(point, candidate);
                        if distance <= best_distance_squared {
                            best = Some(candidate);
                            best_distance_squared = distance;
                        }
                    }
                }
            }
        }
        best
    }
}

#[derive(Clone, Copy)]
struct SurfaceBoundarySegment {
    axis: usize,
    plane: f64,
    start: [f64; 3],
    end: [f64; 3],
}

fn surface_boundary_segments(
    mesh: &SurfaceMesh,
    bounds: [[f64; 3]; 2],
) -> Vec<SurfaceBoundarySegment> {
    let mut segments = Vec::new();
    let epsilon = 1.0e-9;
    for axis in 0..3 {
        for plane in [bounds[0][axis], bounds[1][axis]] {
            for triangle in mesh.triangles.iter() {
                let vertices = triangle.map(|vertex| mesh.vertices[vertex as usize]);
                if vertices
                    .iter()
                    .all(|point| (point[axis] - plane).abs() <= epsilon)
                {
                    for edge in [[0, 1], [1, 2], [2, 0]] {
                        segments.push(SurfaceBoundarySegment {
                            axis,
                            plane,
                            start: vertices[edge[0]],
                            end: vertices[edge[1]],
                        });
                    }
                    continue;
                }
                let mut points = Vec::with_capacity(3);
                for edge in [[0, 1], [1, 2], [2, 0]] {
                    let start = vertices[edge[0]];
                    let end = vertices[edge[1]];
                    let a = start[axis] - plane;
                    let b = end[axis] - plane;
                    if a.abs() <= epsilon {
                        push_unique_point(&mut points, start, epsilon);
                    }
                    if b.abs() <= epsilon {
                        push_unique_point(&mut points, end, epsilon);
                    }
                    if (a < -epsilon && b > epsilon) || (a > epsilon && b < -epsilon) {
                        let t = a / (a - b);
                        push_unique_point(
                            &mut points,
                            std::array::from_fn(|component| {
                                start[component] + (end[component] - start[component]) * t
                            }),
                            epsilon,
                        );
                    }
                }
                if points.len() < 2 {
                    continue;
                }
                let mut pair = (0, 1);
                let mut farthest = squared_distance(points[0], points[1]);
                for first in 0..points.len() {
                    for second in first + 1..points.len() {
                        let distance = squared_distance(points[first], points[second]);
                        if distance > farthest {
                            pair = (first, second);
                            farthest = distance;
                        }
                    }
                }
                if farthest > epsilon * epsilon {
                    segments.push(SurfaceBoundarySegment {
                        axis,
                        plane,
                        start: points[pair.0],
                        end: points[pair.1],
                    });
                }
            }
        }
    }
    segments
}

fn push_unique_point(points: &mut Vec<[f64; 3]>, candidate: [f64; 3], epsilon: f64) {
    if points
        .iter()
        .all(|point| squared_distance(*point, candidate) > epsilon * epsilon)
    {
        points.push(candidate);
    }
}

fn closest_outer_boundary_point(
    point: [f64; 3],
    bounds: [[f64; 3]; 2],
    segments: &[SurfaceBoundarySegment],
) -> Option<[f64; 3]> {
    let epsilon = 1.0e-8;
    let constraints = (0..3)
        .flat_map(|axis| [bounds[0][axis], bounds[1][axis]].map(move |plane| (axis, plane)))
        .filter(|(axis, plane)| (point[*axis] - *plane).abs() <= epsilon)
        .collect::<Vec<_>>();
    let (axis, plane) = *constraints.first()?;
    let mut closest = None;
    let mut distance_squared = f64::INFINITY;
    for segment in segments
        .iter()
        .filter(|segment| segment.axis == axis && (segment.plane - plane).abs() <= epsilon)
    {
        let edge = std::array::from_fn::<_, 3, _>(|component| {
            segment.end[component] - segment.start[component]
        });
        let offset =
            std::array::from_fn::<_, 3, _>(|component| point[component] - segment.start[component]);
        let edge_length = edge.iter().map(|value| value * value).sum::<f64>();
        let mut constrained_t = None;
        let mut valid = true;
        for (constraint_axis, constraint_plane) in constraints.iter().copied().skip(1) {
            let start = segment.start[constraint_axis];
            let end = segment.end[constraint_axis];
            if (start - constraint_plane).abs() <= epsilon
                && (end - constraint_plane).abs() <= epsilon
            {
                continue;
            }
            let delta = end - start;
            if delta.abs() <= epsilon {
                valid = false;
                break;
            }
            let t = (constraint_plane - start) / delta;
            if !(0.0..=1.0).contains(&t)
                || constrained_t.is_some_and(|existing: f64| (existing - t).abs() > epsilon)
            {
                valid = false;
                break;
            }
            constrained_t = Some(t);
        }
        if !valid {
            continue;
        }
        let t = constrained_t.unwrap_or_else(|| {
            if edge_length > 0.0 {
                (offset.iter().zip(edge).map(|(a, b)| a * b).sum::<f64>() / edge_length)
                    .clamp(0.0, 1.0)
            } else {
                0.0
            }
        });
        let candidate =
            std::array::from_fn(|component| segment.start[component] + edge[component] * t);
        if constraints
            .iter()
            .any(|(axis, plane)| (candidate[*axis] - *plane).abs() > epsilon)
        {
            continue;
        }
        let distance = squared_distance(point, candidate);
        if distance < distance_squared {
            closest = Some(candidate);
            distance_squared = distance;
        }
    }
    closest
}

fn closest_point_on_triangle(point: [f64; 3], a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> [f64; 3] {
    let sub = |left: [f64; 3], right: [f64; 3]| {
        std::array::from_fn::<_, 3, _>(|axis| left[axis] - right[axis])
    };
    let add_scaled = |origin: [f64; 3], direction: [f64; 3], scale: f64| {
        std::array::from_fn::<_, 3, _>(|axis| origin[axis] + direction[axis] * scale)
    };
    let dot =
        |left: [f64; 3], right: [f64; 3]| (0..3).map(|axis| left[axis] * right[axis]).sum::<f64>();
    let ab = sub(b, a);
    let ac = sub(c, a);
    let ap = sub(point, a);
    let d1 = dot(ab, ap);
    let d2 = dot(ac, ap);
    if d1 <= 0.0 && d2 <= 0.0 {
        return a;
    }

    let bp = sub(point, b);
    let d3 = dot(ab, bp);
    let d4 = dot(ac, bp);
    if d3 >= 0.0 && d4 <= d3 {
        return b;
    }

    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        return add_scaled(a, ab, d1 / (d1 - d3));
    }

    let cp = sub(point, c);
    let d5 = dot(ab, cp);
    let d6 = dot(ac, cp);
    if d6 >= 0.0 && d5 <= d6 {
        return c;
    }

    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        return add_scaled(a, ac, d2 / (d2 - d6));
    }

    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && d4 - d3 >= 0.0 && d5 - d6 >= 0.0 {
        return add_scaled(b, sub(c, b), (d4 - d3) / ((d4 - d3) + (d5 - d6)));
    }

    let denominator = (va + vb + vc).recip();
    let v = vb * denominator;
    let w = vc * denominator;
    std::array::from_fn(|axis| a[axis] + ab[axis] * v + ac[axis] * w)
}

fn squared_distance(first: [f64; 3], second: [f64; 3]) -> f64 {
    (0..3)
        .map(|axis| (first[axis] - second[axis]).powi(2))
        .sum()
}
