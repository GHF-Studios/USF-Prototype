use super::PointView;
use crate::runtime::{ScaleSelection, SpatialGeometrySnapshot, UniverseSnapshot};
use crate::ui::viewport::{ViewState, project_world};
use eframe::egui::{Pos2, Rect, Vec2};
use usf_core::phenomenon::{PhenomenonId, RealizationId};

pub(super) fn hit_geometry(
    pointer: Pos2,
    geometry: &[SpatialGeometrySnapshot],
    scale_selection: &ScaleSelection,
    snapshot: &UniverseSnapshot,
    view: &ViewState,
    rect: Rect,
) -> Option<(PhenomenonId, Option<RealizationId>, String)> {
    geometry
        .iter()
        .filter(|mesh| {
            scale_selection
                .specific()
                .is_none_or(|scale| mesh.scale == scale)
        })
        .filter(|mesh| {
            mesh.triangles.iter().any(|triangle| {
                let Some(points) = triangle
                    .iter()
                    .map(|&index| mesh.vertices.get(index as usize))
                    .collect::<Option<Vec<_>>>()
                else {
                    return false;
                };
                let Some([a, b, c]) = points
                    .into_iter()
                    .map(|point| {
                        let projection = match (scale_selection.is_all(), view.chart_anchor) {
                            (false, Some(anchor)) => {
                                crate::ui::visualization::providers::geometry_projection_in_chart(
                                    snapshot, mesh, anchor,
                                )
                            }
                            (all_scales, _) => {
                                crate::ui::visualization::providers::geometry_projection(
                                    snapshot, mesh, all_scales,
                                )
                            }
                        };
                        projection
                            .point(*point)
                            .and_then(|point| project_world(point, view, rect))
                    })
                    .collect::<Option<Vec<_>>>()
                    .and_then(|points| <[Pos2; 3]>::try_from(points).ok())
                else {
                    return false;
                };
                point_in_triangle(pointer, a, b, c)
            })
        })
        .map(|mesh| (mesh.phenomenon_id, mesh.realization_id, mesh.scale.clone()))
        .next_back()
}

fn point_in_triangle(point: Pos2, a: Pos2, b: Pos2, c: Pos2) -> bool {
    let cross = |left: Vec2, right: Vec2| left.x * right.y - left.y * right.x;
    let ab = b - a;
    let bc = c - b;
    let ca = a - c;
    let ap = point - a;
    let bp = point - b;
    let cp = point - c;
    let first = cross(ab, ap);
    let second = cross(bc, bp);
    let third = cross(ca, cp);
    (first >= 0.0 && second >= 0.0 && third >= 0.0)
        || (first <= 0.0 && second <= 0.0 && third <= 0.0)
}

pub(super) fn hit_point<'a>(
    pointer: Pos2,
    points: &'a [PointView],
    view: &ViewState,
    rect: Rect,
) -> Option<&'a PointView> {
    points
        .iter()
        .filter_map(|mass| {
            project_world(mass.position, view, rect).map(|position| (mass, position))
        })
        .filter(|(point, position)| position.distance(pointer) <= point.radius_pixels + 5.0)
        .min_by(|(_, a), (_, b)| a.distance(pointer).total_cmp(&b.distance(pointer)))
        .map(|(mass, _)| mass)
}
