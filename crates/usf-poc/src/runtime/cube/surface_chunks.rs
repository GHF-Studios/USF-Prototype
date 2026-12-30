use super::*;
use crate::{
    math::geometry::{
        cube_surface::{CubeSurfaceAddress, CubeSurfaceGrid},
        Frustum3, TriangleMesh3,
    },
    usf_content::geometry::cube::CubeGeometry,
};
use std::collections::BTreeMap;
use usf_core::{
    runtime::{
        SpatialChartBoundsSnapshot, SpatialChartMappingSnapshot, SpatialChartSnapshot, ViewDemand,
    },
    SpatialChartId,
};

// The chart mapping needs a finite depth envelope for navigation through a
// surface aperture; the shape patch itself remains a zero-thickness rectangle.
const APERTURE_HALF_DEPTH_IN_CHILD_UNITS: f64 = 0.005;

/// View-only surface residency. These patches are not ECS Phenomena, Field
/// procedures, semantic state, or canonical world-generation results.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct CubeSurfaceResidency {
    pub(crate) patches: Vec<ResidentSurfacePatch>,
    last_demand: Option<ViewDemand>,
    // Keep patch IDs run-unique across view eviction while this resource lives.
    next_patch_chart_id: Option<u64>,
}

impl Default for CubeSurfaceResidency {
    fn default() -> Self {
        Self {
            patches: Vec::new(),
            last_demand: None,
            next_patch_chart_id: Some(
                crate::usf_content::geometry_content::CANONICAL_CHART_ID_LIMIT,
            ),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ResidentSurfacePatch {
    address: CubeSurfaceAddress,
    pub(crate) scale: PocScale,
    pub(crate) chart: SpatialChartSnapshot,
    pub(crate) mapping: SpatialChartMappingSnapshot,
    pub(crate) geometry: SpatialGeometrySnapshot,
}

struct ParentPatch {
    address: CubeSurfaceAddress,
    chart: SpatialChartId,
    scale: PocScale,
    half_extent: [f64; 3],
}

struct ResidencyBase {
    parent: Option<ParentPatch>,
    existing_chart_ids: BTreeMap<CubeSurfaceAddress, SpatialChartId>,
    retained_patches: Vec<ResidentSurfacePatch>,
    next_patch_chart_id: Option<u64>,
}

pub(crate) fn service_view(
    state: &mut PocUniverseState,
    context: &ObservationContext,
) -> Result<bool, RuntimeError> {
    let Some(demand) = context.view_demand.as_ref() else {
        return Ok(clear_residency(state));
    };
    if !demand.is_valid() {
        return Ok(false);
    }
    let scale_floor = match demand.scale_floor.as_deref() {
        Some(label) => {
            let Ok(floor) = label.parse::<i32>() else {
                return Ok(false);
            };
            if !state
                .definition
                .scale_domains()
                .iter()
                .any(|domain| domain.label() == floor)
            {
                return Ok(false);
            }
            Some(floor)
        }
        None => None,
    };
    let root = state.cube_content().root.clone();
    let finest_scale = state.cube_content().finest_scale;
    let root_procedure =
        root_procedure(&state.app.world(), root.id, root.scale, &root.procedure.id);
    let Some(root_procedure) = root_procedure else {
        return Ok(clear_residency(state));
    };
    let root_chart = root_procedure.chart_id;
    let anchor = demand.chart_anchor.unwrap_or(root_chart);
    if demand_is_current(state, demand) {
        return Ok(false);
    }
    let Some(base) = retained_ancestry(state, root_chart, anchor) else {
        // The new anchor belongs to another disconnected chart (or no
        // resident cube chart). Keeping the previous patches would render
        // geometry from the old observer location into the new view.
        return Ok(clear_residency(state));
    };
    let parent_scale = base
        .parent
        .as_ref()
        .map(|parent| parent.scale)
        .unwrap_or(root.scale);
    // Keep the next finer aperture resident while displaying the selected
    // floor. Composite navigation needs that mapping before the user can step
    // into the child chart; servicing remains view-only and does not tick the
    // simulation.
    if parent_scale <= finest_scale || scale_floor.is_some_and(|floor| parent_scale.label() < floor)
    {
        let next = CubeSurfaceResidency {
            patches: base.retained_patches,
            last_demand: Some(demand.clone()),
            next_patch_chart_id: base.next_patch_chart_id,
        };
        return Ok(publish_residency_if_changed(state, next));
    }

    let mut next_patch_chart_id = base.next_patch_chart_id;
    let child_patches = build_child_patches(
        state,
        &root,
        &root_procedure,
        demand,
        &base.existing_chart_ids,
        &mut next_patch_chart_id,
        base.parent.as_ref(),
    )?;
    let mut next = CubeSurfaceResidency {
        patches: base.retained_patches,
        last_demand: Some(demand.clone()),
        next_patch_chart_id,
    };
    next.patches.extend(child_patches);
    next.patches.sort_by_key(|patch| patch.chart.id);
    Ok(publish_residency_if_changed(state, next))
}

/// Resolve the canonical root and its backing Field procedure in one ECS walk.
/// Root presence remains checked on every service call so an unchanged camera
/// demand cannot retain patches after the canonical realization is removed.
fn root_procedure(
    world: &WorldRef<'_>,
    root_id: RealizationId,
    root_scale: PocScale,
    procedure_id: &str,
) -> Option<BoxProcedure> {
    let mut root_exists = false;
    let mut field_entity = None;
    for entity_id in world.entities() {
        let entity = world.entity(entity_id);
        root_exists |= entity
            .get::<CubeRealization, TableStorage>()
            .is_some_and(|realization| realization.id == root_id);
        if field_entity.is_none()
            && super::observation::belongs_to_scale(&entity, root_scale)
            && entity
                .get::<FieldRepresentation<BoxField>, TableStorage>()
                .is_some()
        {
            field_entity = Some(entity_id);
        }
        if root_exists && field_entity.is_some() {
            break;
        }
    }
    if !root_exists {
        return None;
    }
    let field_entity = world.entity(field_entity?);
    let field = field_entity.get::<FieldRepresentation<BoxField>, TableStorage>()?;
    field
        .representation()
        .procedures()
        .iter()
        .find(|procedure| procedure.id == procedure_id)
        .cloned()
}

fn demand_is_current(state: &PocUniverseState, demand: &ViewDemand) -> bool {
    state
        .app
        .world()
        .get_resource::<CubeSurfaceResidency>()
        .is_some_and(|residency| residency.last_demand.as_ref() == Some(demand))
}

fn retained_ancestry(
    state: &PocUniverseState,
    root_chart: SpatialChartId,
    anchor: SpatialChartId,
) -> Option<ResidencyBase> {
    let world = state.app.world();
    let residency = world.get_resource::<CubeSurfaceResidency>();
    let parent = if anchor == root_chart {
        None
    } else {
        Some(
            residency?
                .patches
                .iter()
                .find(|patch| patch.chart.id == anchor)
                .and_then(|patch| {
                    Some(ParentPatch {
                        address: patch.address.clone(),
                        chart: patch.chart.id,
                        scale: patch.scale,
                        half_extent: patch.chart.local_bounds?.half_extent,
                    })
                })?,
        )
    };
    let existing_chart_ids = residency
        .into_iter()
        .flat_map(|residency| &residency.patches)
        .map(|patch| (patch.address.clone(), patch.chart.id))
        .collect();
    let next_patch_chart_id = residency.map_or_else(
        || CubeSurfaceResidency::default().next_patch_chart_id,
        |residency| residency.next_patch_chart_id,
    );
    let retained_patches = residency
        .into_iter()
        .flat_map(|residency| &residency.patches)
        .filter(|patch| {
            parent
                .as_ref()
                .is_some_and(|parent| is_ancestor(&patch.address, &parent.address))
        })
        .cloned()
        .collect();
    Some(ResidencyBase {
        parent,
        existing_chart_ids,
        retained_patches,
        next_patch_chart_id,
    })
}

fn build_child_patches(
    state: &PocUniverseState,
    root: &crate::usf_content::geometry_content::CubeRealizationDefinition,
    root_procedure: &BoxProcedure,
    demand: &ViewDemand,
    existing_chart_ids: &BTreeMap<CubeSurfaceAddress, SpatialChartId>,
    next_patch_chart_id: &mut Option<u64>,
    parent: Option<&ParentPatch>,
) -> Result<Vec<ResidentSurfacePatch>, RuntimeError> {
    let frustum = Frustum3::from_coefficients(demand.planes)
        .ok_or_else(|| RuntimeError("view demand contains an invalid frustum plane".into()))?;
    let parent_scale = parent.map_or(root.scale, |parent| parent.scale);
    let anchor = parent.map_or(root_procedure.chart_id, |parent| parent.chart);
    let child_scale = state
        .definition
        .content()
        .scale_domains
        .iter()
        .find(|domain| domain.parent == Some(parent_scale))
        .map(|domain| domain.scale)
        .ok_or_else(|| {
            RuntimeError(format!(
                "cube chart at S{} has no authored child scale",
                parent_scale.label()
            ))
        })?;
    let scale_unit = |scale: PocScale| {
        state
            .definition
            .content()
            .scale_domains
            .iter()
            .find(|domain| domain.scale == scale)
            .map(|domain| domain.spacetime.spatial_unit)
    };
    let parent_unit = scale_unit(parent_scale)
        .ok_or_else(|| RuntimeError(format!("missing scale domain S{}", parent_scale.label())))?;
    let child_unit = scale_unit(child_scale)
        .ok_or_else(|| RuntimeError(format!("missing scale domain S{}", child_scale.label())))?;
    let child_units_in_parent = child_unit / parent_unit;
    if !child_units_in_parent.is_finite() || child_units_in_parent <= 0.0 {
        return Err(RuntimeError("invalid adjacent spatial unit ratio".into()));
    }

    let geometry = CubeGeometry {
        center: crate::Point3(parent.map_or(root_procedure.center, |_| [0.0; 3])),
        half_extent: crate::Vec3(
            parent.map_or(root_procedure.half_extent, |parent| parent.half_extent),
        ),
    };
    let grid = CubeSurfaceGrid::new(10)
        .ok_or_else(|| RuntimeError("cube surface grid needs a positive tile count".into()))?;
    let candidates = geometry
        .surface_patches(
            grid,
            parent.map(|parent| parent.address.clone()),
            child_units_in_parent,
        )
        .map_err(|error| RuntimeError(format!("cube surface partition failed: {error}")))?;
    let mut patches = Vec::new();
    for candidate in candidates {
        let mapping_region = candidate
            .surface_in_parent
            .with_depth(APERTURE_HALF_DEPTH_IN_CHILD_UNITS * candidate.source_units_in_target)
            .ok_or_else(|| RuntimeError("cube surface mapping envelope is invalid".into()))?;
        if !mapping_region.intersects_frustum(&frustum) {
            continue;
        }
        let chart = if let Some(chart) = existing_chart_ids.get(&candidate.address) {
            *chart
        } else {
            allocate_patch_chart_id(next_patch_chart_id)?
        };
        let local_half_extent = [
            candidate.surface_in_parent.half_extent.0[0] / candidate.source_units_in_target,
            candidate.surface_in_parent.half_extent.0[1] / candidate.source_units_in_target,
            APERTURE_HALF_DEPTH_IN_CHILD_UNITS,
        ];
        let mesh = TriangleMesh3::quad(crate::math::Vec2([
            local_half_extent[0],
            local_half_extent[1],
        ]))
        .ok_or_else(|| RuntimeError("cube surface patch has invalid local extent".into()))?;
        patches.push(ResidentSurfacePatch {
            address: candidate.address,
            scale: child_scale,
            chart: SpatialChartSnapshot {
                id: chart,
                scale: child_scale.label().to_string(),
                name: format!("Cube surface · S{}", child_scale.label()),
                local_bounds: Some(SpatialChartBoundsSnapshot {
                    center: [0.0; 3],
                    half_extent: local_half_extent,
                }),
            },
            mapping: SpatialChartMappingSnapshot {
                source: chart,
                target: anchor,
                source_units_in_target: candidate.source_units_in_target,
                source_region_center: Some(mapping_region.center.0),
                source_region_half_extent: Some(mapping_region.half_extent.0),
                source_basis_in_target: Some(mapping_region.basis_in_target.rows()),
            },
            geometry: SpatialGeometrySnapshot {
                phenomenon_id: root.phenomenon,
                realization_id: None,
                chart_id: Some(chart),
                scale: child_scale.label().to_string(),
                name: format!("Cosmic cube surface · S{}", child_scale.label()),
                vertices: mesh.vertices.into_iter().map(|vertex| vertex.0).collect(),
                triangles: mesh.triangles,
            },
        });
    }
    Ok(patches)
}

fn allocate_patch_chart_id(next: &mut Option<u64>) -> Result<SpatialChartId, RuntimeError> {
    let id = next.ok_or_else(|| RuntimeError("view-resident chart ID space exhausted".into()))?;
    if id < crate::usf_content::geometry_content::CANONICAL_CHART_ID_LIMIT {
        return Err(RuntimeError(
            "view-resident chart ID range exhausted".into(),
        ));
    }
    *next = id.checked_add(1);
    Ok(SpatialChartId::new(id))
}

/// Publish view residency only after its complete replacement is assembled.
/// The returned flag tracks observable patch changes, not demand bookkeeping.
fn publish_residency_if_changed(state: &mut PocUniverseState, next: CubeSurfaceResidency) -> bool {
    let (patches_changed, demand_changed, allocator_changed) = {
        let world = state.app.world();
        let old = world.get_resource::<CubeSurfaceResidency>();
        (
            old.is_none_or(|old| old.patches != next.patches),
            old.is_none_or(|old| old.last_demand != next.last_demand),
            old.is_none_or(|old| old.next_patch_chart_id != next.next_patch_chart_id),
        )
    };
    if patches_changed || demand_changed || allocator_changed {
        state.app.world_mut().insert_resource(next);
    }
    patches_changed
}

fn is_ancestor(ancestor: &CubeSurfaceAddress, child: &CubeSurfaceAddress) -> bool {
    ancestor.face == child.face
        && ancestor.tiles.len() <= child.tiles.len()
        && child.tiles.starts_with(&ancestor.tiles)
}

pub(crate) fn clear(state: &mut PocUniverseState) {
    let next_patch_chart_id = state
        .app
        .world()
        .get_resource::<CubeSurfaceResidency>()
        .map_or_else(
            || CubeSurfaceResidency::default().next_patch_chart_id,
            |residency| residency.next_patch_chart_id,
        );
    state.app.world_mut().insert_resource(CubeSurfaceResidency {
        next_patch_chart_id,
        ..Default::default()
    });
}

fn clear_residency(state: &mut PocUniverseState) -> bool {
    let changed = state
        .app
        .world()
        .get_resource::<CubeSurfaceResidency>()
        .is_some_and(|residency| !residency.patches.is_empty());
    clear(state);
    changed
}
