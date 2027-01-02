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
    shape: &dyn ImplicitShape,
    samples_per_axis: usize,
    parent_address: &ScalePathAddress,
    child_cell: ChildCell,
    parent_scale: Scale,
    parent_mesh: &SurfaceMesh,
    child_mesh: &SurfaceMesh,
) -> Option<(SurfaceMeshMorphSnapshot, SurfaceMeshMorphSnapshot)> {
    let profile = std::env::var_os("USF_PROFILE_DETAIL").is_some();
    let child_bounds = child_cell.bounds_in_parent();
    let index_started = std::time::Instant::now();
    let parent_index = SurfaceTriangleIndex::new(parent_mesh);
    let index_ms = index_started.elapsed().as_secs_f64() * 1_000.0;
    let morph_started = std::time::Instant::now();
    let child_morph = child_morph(
        samples_per_axis,
        parent_scale,
        parent_mesh,
        child_mesh,
        child_bounds,
        &parent_index,
    )?;
    let morph_ms = morph_started.elapsed().as_secs_f64() * 1_000.0;
    let outer_bounds = outer_bounds(samples_per_axis, child_bounds);
    if (0..3).any(|axis| outer_bounds[0][axis] >= outer_bounds[1][axis]) {
        return Some((child_morph, empty_strip(parent_scale)));
    }
    let divisions = std::array::from_fn(|axis| {
        (((outer_bounds[1][axis] - outer_bounds[0][axis])
            * (samples_per_axis * usize::from(Scale::RADIX)) as f64)
            .round() as usize)
            .max(1)
    });
    let sample_started = std::time::Instant::now();
    let prepared = shape.prepare_chart(parent_address);
    let strip = SurfaceMesh::sample_implicit_region(
        &*prepared,
        outer_bounds[0],
        outer_bounds[1],
        divisions,
    );
    let sample_ms = sample_started.elapsed().as_secs_f64() * 1_000.0;
    let max_distance = 2.0 / samples_per_axis as f64;
    let boundary_started = std::time::Instant::now();
    let boundary_segments =
        surface_boundary_segments(parent_mesh, outer_bounds).map(BoundarySegmentIndex::new);
    let boundary_ms = boundary_started.elapsed().as_secs_f64() * 1_000.0;
    let source_started = std::time::Instant::now();
    let mut source_vertices = strip
        .vertices
        .iter()
        .map(|point| {
            parent_index
                .closest_point(parent_mesh, *point, max_distance)
                .unwrap_or(*point)
        })
        .collect::<Vec<_>>();
    let source_ms = source_started.elapsed().as_secs_f64() * 1_000.0;
    let mut target_vertices = strip.vertices.to_vec();
    let boundary_pin_started = std::time::Instant::now();
    for (index, point) in strip.vertices.iter().copied().enumerate() {
        if let Some(boundary) =
            closest_outer_boundary_point(point, outer_bounds, &boundary_segments)
        {
            source_vertices[index] = boundary;
            target_vertices[index] = boundary;
        }
    }
    let boundary_pin_ms = boundary_pin_started.elapsed().as_secs_f64() * 1_000.0;
    if profile {
        eprintln!(
            "PROFILE transition stages S{}: parent index {index_ms:.3}ms, child morph {morph_ms:.3}ms, 3D strip sample {sample_ms:.3}ms, boundary extraction {boundary_ms:.3}ms, parent-surface correspondence {source_ms:.3}ms, boundary pin {boundary_pin_ms:.3}ms, segments {}, strip verts {}",
            parent_scale,
            boundary_segments
                .iter()
                .map(|index| index.segments.len())
                .sum::<usize>(),
            strip.vertices.len(),
        );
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
    parent_index: &SurfaceTriangleIndex,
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

/// A local-space BVH bounds each correspondence query to nearby triangles.
struct SurfaceTriangleIndex {
    triangle_bounds: Vec<[[f64; 3]; 2]>,
    triangle_order: Vec<usize>,
    nodes: Vec<TriangleBvhNode>,
}

#[derive(Clone, Copy)]
struct TriangleBvhNode {
    bounds: [[f64; 3]; 2],
    kind: TriangleBvhKind,
}

#[derive(Clone, Copy)]
enum TriangleBvhKind {
    Leaf { start: usize, len: usize },
    Branch { left: usize, right: usize },
}

impl SurfaceTriangleIndex {
    fn new(mesh: &SurfaceMesh) -> Self {
        let triangle_bounds = mesh
            .triangles
            .iter()
            .map(|triangle| {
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
                [min, max]
            })
            .collect::<Vec<_>>();
        let mut index = Self {
            triangle_bounds,
            triangle_order: (0..mesh.triangles.len()).collect(),
            nodes: Vec::with_capacity(mesh.triangles.len().saturating_mul(2)),
        };
        if !index.triangle_order.is_empty() {
            let len = index.triangle_order.len();
            index.build_node(0, len);
        }
        index
    }

    fn build_node(&mut self, start: usize, end: usize) -> usize {
        let bounds = union_bounds(
            self.triangle_order[start..end]
                .iter()
                .map(|&triangle| self.triangle_bounds[triangle]),
        );
        let node_index = self.nodes.len();
        self.nodes.push(TriangleBvhNode {
            bounds,
            kind: TriangleBvhKind::Leaf {
                start,
                len: end - start,
            },
        });
        if end - start <= 8 {
            return node_index;
        }

        let axis = (0..3)
            .max_by(|&left, &right| {
                (bounds[1][left] - bounds[0][left])
                    .total_cmp(&(bounds[1][right] - bounds[0][right]))
            })
            .expect("three axes exist");
        self.triangle_order[start..end].sort_unstable_by(|&left, &right| {
            let left_center =
                (self.triangle_bounds[left][0][axis] + self.triangle_bounds[left][1][axis]) * 0.5;
            let right_center =
                (self.triangle_bounds[right][0][axis] + self.triangle_bounds[right][1][axis]) * 0.5;
            left_center.total_cmp(&right_center)
        });
        let middle = start + (end - start) / 2;
        let left = self.build_node(start, middle);
        let right = self.build_node(middle, end);
        self.nodes[node_index].kind = TriangleBvhKind::Branch { left, right };
        node_index
    }

    fn closest_point(
        &self,
        mesh: &SurfaceMesh,
        point: [f64; 3],
        max_distance: f64,
    ) -> Option<[f64; 3]> {
        if self.nodes.is_empty() || !max_distance.is_finite() || max_distance < 0.0 {
            return None;
        }
        let mut stack = [0_usize; 128];
        let mut stack_len = 1;
        let mut best = None;
        let mut best_distance_squared = max_distance * max_distance;
        while stack_len > 0 {
            stack_len -= 1;
            let node = self.nodes[stack[stack_len]];
            if distance_to_bounds_squared(point, node.bounds) > best_distance_squared {
                continue;
            }
            match node.kind {
                TriangleBvhKind::Leaf { start, len } => {
                    for &triangle_index in &self.triangle_order[start..start + len] {
                        if distance_to_bounds_squared(point, self.triangle_bounds[triangle_index])
                            > best_distance_squared
                        {
                            continue;
                        }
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
                TriangleBvhKind::Branch { left, right } => {
                    let left_distance = distance_to_bounds_squared(point, self.nodes[left].bounds);
                    let right_distance =
                        distance_to_bounds_squared(point, self.nodes[right].bounds);
                    if left_distance < right_distance {
                        if right_distance <= best_distance_squared {
                            stack[stack_len] = right;
                            stack_len += 1;
                        }
                        if left_distance <= best_distance_squared {
                            stack[stack_len] = left;
                            stack_len += 1;
                        }
                    } else {
                        if left_distance <= best_distance_squared {
                            stack[stack_len] = left;
                            stack_len += 1;
                        }
                        if right_distance <= best_distance_squared {
                            stack[stack_len] = right;
                            stack_len += 1;
                        }
                    }
                    debug_assert!(stack_len < stack.len());
                }
            }
        }
        best
    }
}

fn union_bounds(bounds: impl Iterator<Item = [[f64; 3]; 2]>) -> [[f64; 3]; 2] {
    let mut union = [[f64::INFINITY; 3], [f64::NEG_INFINITY; 3]];
    for bounds in bounds {
        for axis in 0..3 {
            union[0][axis] = union[0][axis].min(bounds[0][axis]);
            union[1][axis] = union[1][axis].max(bounds[1][axis]);
        }
    }
    union
}

fn distance_to_bounds_squared(point: [f64; 3], bounds: [[f64; 3]; 2]) -> f64 {
    (0..3)
        .map(|axis| {
            let distance = if point[axis] < bounds[0][axis] {
                bounds[0][axis] - point[axis]
            } else if point[axis] > bounds[1][axis] {
                point[axis] - bounds[1][axis]
            } else {
                0.0
            };
            distance * distance
        })
        .sum()
}

#[derive(Clone, Copy)]
struct SurfaceBoundarySegment {
    start: [f64; 3],
    end: [f64; 3],
}

#[derive(Clone, Copy)]
enum BoundarySegmentNodeKind {
    Leaf { start: usize, len: usize },
    Branch { left: usize, right: usize },
}

#[derive(Clone, Copy)]
struct BoundarySegmentNode {
    bounds: [[f64; 3]; 2],
    kind: BoundarySegmentNodeKind,
}

/// Exact nearest-segment lookup for one side of the parent transition band.
/// Its AABB tree only prunes candidates; the final point-on-segment calculation
/// and boundary constraints remain the same as the previous full scan.
struct BoundarySegmentIndex {
    segments: Vec<SurfaceBoundarySegment>,
    segment_bounds: Vec<[[f64; 3]; 2]>,
    order: Vec<usize>,
    nodes: Vec<BoundarySegmentNode>,
}

impl BoundarySegmentIndex {
    fn new(segments: Vec<SurfaceBoundarySegment>) -> Self {
        let segment_bounds = segments
            .iter()
            .map(|segment| {
                let mut bounds = [[0.0; 3]; 2];
                for axis in 0..3 {
                    bounds[0][axis] = segment.start[axis].min(segment.end[axis]);
                    bounds[1][axis] = segment.start[axis].max(segment.end[axis]);
                }
                bounds
            })
            .collect::<Vec<_>>();
        let mut index = Self {
            order: (0..segments.len()).collect(),
            segments,
            segment_bounds,
            nodes: Vec::new(),
        };
        if !index.order.is_empty() {
            let len = index.order.len();
            index.build_node(0, len);
        }
        index
    }

    fn build_node(&mut self, start: usize, end: usize) -> usize {
        let bounds = union_bounds(
            self.order[start..end]
                .iter()
                .map(|&segment| self.segment_bounds[segment]),
        );
        let node_index = self.nodes.len();
        self.nodes.push(BoundarySegmentNode {
            bounds,
            kind: BoundarySegmentNodeKind::Leaf {
                start,
                len: end - start,
            },
        });
        if end - start <= 8 {
            return node_index;
        }
        let axis = (0..3)
            .max_by(|&left, &right| {
                (bounds[1][left] - bounds[0][left])
                    .total_cmp(&(bounds[1][right] - bounds[0][right]))
            })
            .expect("three axes exist");
        self.order[start..end].sort_unstable_by(|&left, &right| {
            let left_center =
                (self.segment_bounds[left][0][axis] + self.segment_bounds[left][1][axis]) * 0.5;
            let right_center =
                (self.segment_bounds[right][0][axis] + self.segment_bounds[right][1][axis]) * 0.5;
            left_center.total_cmp(&right_center)
        });
        let middle = start + (end - start) / 2;
        let left = self.build_node(start, middle);
        let right = self.build_node(middle, end);
        self.nodes[node_index].kind = BoundarySegmentNodeKind::Branch { left, right };
        node_index
    }

    fn closest(
        &self,
        point: [f64; 3],
        constraints: &[(usize, f64)],
        epsilon: f64,
    ) -> Option<[f64; 3]> {
        let root = *self.nodes.first()?;
        let mut stack = [0_usize; 128];
        let mut stack_len = 1;
        let mut best = None;
        let mut best_distance_squared = f64::INFINITY;
        let mut best_index = usize::MAX;
        while stack_len > 0 {
            stack_len -= 1;
            let node_index = stack[stack_len];
            let node = if node_index == 0 {
                root
            } else {
                self.nodes[node_index]
            };
            if distance_to_bounds_squared(point, node.bounds) > best_distance_squared {
                continue;
            }
            match node.kind {
                BoundarySegmentNodeKind::Leaf { start, len } => {
                    for &segment_index in &self.order[start..start + len] {
                        let segment = self.segments[segment_index];
                        let Some((candidate, distance)) =
                            closest_constrained_segment_point(point, segment, constraints, epsilon)
                        else {
                            continue;
                        };
                        if distance < best_distance_squared
                            || (distance == best_distance_squared && segment_index < best_index)
                        {
                            best = Some(candidate);
                            best_distance_squared = distance;
                            best_index = segment_index;
                        }
                    }
                }
                BoundarySegmentNodeKind::Branch { left, right } => {
                    let left_distance = distance_to_bounds_squared(point, self.nodes[left].bounds);
                    let right_distance =
                        distance_to_bounds_squared(point, self.nodes[right].bounds);
                    if left_distance <= right_distance {
                        if right_distance <= best_distance_squared {
                            stack[stack_len] = right;
                            stack_len += 1;
                        }
                        if left_distance <= best_distance_squared {
                            stack[stack_len] = left;
                            stack_len += 1;
                        }
                    } else {
                        if left_distance <= best_distance_squared {
                            stack[stack_len] = left;
                            stack_len += 1;
                        }
                        if right_distance <= best_distance_squared {
                            stack[stack_len] = right;
                            stack_len += 1;
                        }
                    }
                    debug_assert!(stack_len < stack.len());
                }
            }
        }
        best
    }
}

fn surface_boundary_segments(
    mesh: &SurfaceMesh,
    bounds: [[f64; 3]; 2],
) -> [Vec<SurfaceBoundarySegment>; 6] {
    let mut segments: [Vec<SurfaceBoundarySegment>; 6] = std::array::from_fn(|_| Vec::new());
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
                        segments[axis * 2 + usize::from(plane == bounds[1][axis])].push(
                            SurfaceBoundarySegment {
                                start: vertices[edge[0]],
                                end: vertices[edge[1]],
                            },
                        );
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
                    segments[axis * 2 + usize::from(plane == bounds[1][axis])].push(
                        SurfaceBoundarySegment {
                            start: points[pair.0],
                            end: points[pair.1],
                        },
                    );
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
    segments: &[BoundarySegmentIndex; 6],
) -> Option<[f64; 3]> {
    let epsilon = 1.0e-8;
    let mut constraints = [(0_usize, 0.0_f64); 3];
    let mut constraint_count = 0;
    let mut primary = None;
    for axis in 0..3 {
        for side in 0..2 {
            let plane = bounds[side][axis];
            if (point[axis] - plane).abs() <= epsilon {
                constraints[constraint_count] = (axis, plane);
                constraint_count += 1;
                primary.get_or_insert(axis * 2 + side);
            }
        }
    }
    segments[primary?].closest(point, &constraints[..constraint_count], epsilon)
}

fn closest_constrained_segment_point(
    point: [f64; 3],
    segment: SurfaceBoundarySegment,
    constraints: &[(usize, f64)],
    epsilon: f64,
) -> Option<([f64; 3], f64)> {
    let edge = std::array::from_fn::<_, 3, _>(|component| {
        segment.end[component] - segment.start[component]
    });
    let offset =
        std::array::from_fn::<_, 3, _>(|component| point[component] - segment.start[component]);
    let edge_length = edge.iter().map(|value| value * value).sum::<f64>();
    let mut constrained_t = None;
    for (constraint_axis, constraint_plane) in constraints.iter().copied().skip(1) {
        let start = segment.start[constraint_axis];
        let end = segment.end[constraint_axis];
        if (start - constraint_plane).abs() <= epsilon && (end - constraint_plane).abs() <= epsilon
        {
            continue;
        }
        let delta = end - start;
        if delta.abs() <= epsilon {
            return None;
        }
        let t = (constraint_plane - start) / delta;
        if !(0.0..=1.0).contains(&t)
            || constrained_t.is_some_and(|existing: f64| (existing - t).abs() > epsilon)
        {
            return None;
        }
        constrained_t = Some(t);
    }
    let t = constrained_t.unwrap_or_else(|| {
        if edge_length > 0.0 {
            (offset.iter().zip(edge).map(|(a, b)| a * b).sum::<f64>() / edge_length).clamp(0.0, 1.0)
        } else {
            0.0
        }
    });
    let candidate = std::array::from_fn(|component| segment.start[component] + edge[component] * t);
    if constraints
        .iter()
        .any(|(axis, plane)| (candidate[*axis] - *plane).abs() > epsilon)
    {
        None
    } else {
        Some((candidate, squared_distance(point, candidate)))
    }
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
