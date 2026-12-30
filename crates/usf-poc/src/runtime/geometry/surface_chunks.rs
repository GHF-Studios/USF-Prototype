use super::*;
use crate::usf_content::kernels::cube_surface_partition::{
    CubeSurfaceAddress, CubeSurfacePartitionInput, CubeSurfacePartitionKernel,
};
use usf_core::{
    Kernel,
    runtime::{
        SpatialChartBoundsSnapshot, SpatialChartMappingSnapshot, SpatialChartSnapshot, ViewDemand,
    },
};

/// View-only surface residency. These patches are not ECS Phenomena, Field
/// procedures, semantic state, or canonical world-generation results.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct CubeSurfaceResidency {
    pub(crate) patches: Vec<ResidentSurfacePatch>,
    last_demand: Option<ViewDemand>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ResidentSurfacePatch {
    address: CubeSurfaceAddress,
    pub(crate) chart: SpatialChartSnapshot,
    pub(crate) mapping: SpatialChartMappingSnapshot,
    pub(crate) geometry: SpatialGeometrySnapshot,
}

struct ParentPatch {
    address: CubeSurfaceAddress,
    scale: i32,
    half_extent: [f64; 3],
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
    let root = state.geometry_content().root.clone();
    let partition = state.geometry_content().partition;
    let finest_scale = state.geometry_content().finest_scale;
    let root_procedure = {
        let world = state.app.world();
        if realization_entity(&world, root.id).is_some() {
            field_entity(&world, root.scale).and_then(|entity| {
                world
                    .entity(entity)
                    .get::<FieldRepresentation<BoxField>, TableStorage>()
                    .and_then(|field| {
                        field
                            .representation()
                            .procedures()
                            .iter()
                            .find(|procedure| procedure.id == root.procedure.id)
                            .cloned()
                    })
            })
        } else {
            None
        }
    };
    let Some(root_procedure) = root_procedure else {
        return Ok(clear_residency(state));
    };
    let root_chart = root_procedure.chart_id;
    let anchor = demand.chart_anchor.unwrap_or(root_chart);
    let (parent, existing, retained) = {
        let world = state.app.world();
        let residency = world.get_resource::<CubeSurfaceResidency>();
        if residency.is_some_and(|residency| residency.last_demand.as_ref() == Some(demand)) {
            return Ok(false);
        }
        let parent = if anchor == root_chart {
            None
        } else {
            residency
                .and_then(|residency| {
                    residency
                        .patches
                        .iter()
                        .find(|patch| patch.chart.id == anchor)
                })
                .and_then(|patch| {
                    Some(ParentPatch {
                        address: patch.address.clone(),
                        scale: patch.chart.scale.parse::<i32>().ok()?,
                        half_extent: patch.chart.local_bounds?.half_extent,
                    })
                })
        };
        let existing = residency
            .into_iter()
            .flat_map(|residency| &residency.patches)
            .map(|patch| (patch.address.clone(), patch.chart.id))
            .collect::<BTreeMap<_, _>>();
        let retained = residency
            .into_iter()
            .flat_map(|residency| &residency.patches)
            .filter(|patch| {
                parent
                    .as_ref()
                    .is_some_and(|parent| is_ancestor(&patch.address, &parent.address))
            })
            .cloned()
            .collect::<Vec<_>>();
        (parent, existing, retained)
    };
    let parent_scale = parent
        .as_ref()
        .map(|parent| parent.scale)
        .unwrap_or_else(|| {
            if anchor == root_chart {
                root.scale.label()
            } else {
                i32::MIN
            }
        });
    if parent.is_none() && anchor != root_chart {
        return Ok(false);
    }

    // Keep the next finer aperture resident while displaying the selected
    // floor. Composite navigation needs that mapping before the user can step
    // into the child chart; servicing remains view-only and does not tick the
    // simulation.
    if parent_scale <= finest_scale.label() || scale_floor.is_some_and(|floor| parent_scale < floor)
    {
        let next = CubeSurfaceResidency {
            patches: retained,
            last_demand: Some(demand.clone()),
        };
        let changed = state
            .app
            .world()
            .get_resource::<CubeSurfaceResidency>()
            .is_none_or(|old| old.patches != next.patches);
        let demand_changed = state
            .app
            .world()
            .get_resource::<CubeSurfaceResidency>()
            .is_none_or(|old| old.last_demand.as_ref() != Some(demand));
        if changed || demand_changed {
            state.app.world_mut().insert_resource(next);
        }
        return Ok(changed);
    }

    let child_scale = PocScale::new(parent_scale - 1);
    let scale_unit = |scale: PocScale| {
        state
            .definition
            .content()
            .scale_domains
            .iter()
            .find(|domain| domain.scale == scale)
            .map(|domain| domain.spacetime.spatial_unit)
    };
    let parent_unit = scale_unit(PocScale::new(parent_scale))
        .ok_or_else(|| RuntimeError(format!("missing scale domain S{parent_scale}")))?;
    let child_unit = scale_unit(child_scale)
        .ok_or_else(|| RuntimeError(format!("missing scale domain S{}", child_scale.label())))?;
    let child_units_in_parent = child_unit / parent_unit;
    if !child_units_in_parent.is_finite() || child_units_in_parent <= 0.0 {
        return Err(RuntimeError("invalid adjacent spatial unit ratio".into()));
    }

    let input = CubeSurfacePartitionInput {
        parent: parent.as_ref().map(|parent| parent.address.clone()),
        center: parent.as_ref().map_or(root_procedure.center, |_| [0.0; 3]),
        half_extent: parent
            .as_ref()
            .map_or(root_procedure.half_extent, |parent| parent.half_extent),
        child_units_in_parent,
    };
    let mut kernel = partition;
    let candidates = kernel
        .evaluate(&input)
        .map_err(|error| RuntimeError(format!("cube surface partition failed: {error}")))?
        .into_iter()
        .filter(|candidate| kernel.intersects(demand, candidate.region_in_parent))
        .collect::<Vec<_>>();

    let mut next = CubeSurfaceResidency {
        patches: retained,
        last_demand: Some(demand.clone()),
    };
    for candidate in candidates {
        let chart = if let Some(chart) = existing.get(&candidate.address) {
            *chart
        } else {
            state
                .app
                .world_mut()
                .get_resource_mut::<CubeChartIds>()
                .expect("cube app installs chart ID allocation")
                .allocate()?
        };
        let local_half_extent = candidate
            .region_in_parent
            .half_extent_in_target
            .map(|extent| extent / candidate.source_units_in_target);
        let (vertices, triangles) = CubeSurfacePartitionKernel::patch_mesh(local_half_extent);
        next.patches.push(ResidentSurfacePatch {
            address: candidate.address,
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
                source_region_center: Some(candidate.region_in_parent.center_in_target),
                source_region_half_extent: Some(candidate.region_in_parent.half_extent_in_target),
                source_basis_in_target: Some(candidate.region_in_parent.basis_in_target),
            },
            geometry: SpatialGeometrySnapshot {
                phenomenon_id: root.phenomenon,
                realization_id: None,
                chart_id: Some(chart),
                scale: child_scale.label().to_string(),
                name: format!("Cosmic cube surface · S{}", child_scale.label()),
                vertices: vertices.clone(),
                triangles: triangles.clone(),
            },
        });
    }
    next.patches.sort_by_key(|patch| patch.chart.id);
    let changed = state
        .app
        .world()
        .get_resource::<CubeSurfaceResidency>()
        .is_none_or(|old| next.patches != old.patches);
    if changed
        || state
            .app
            .world()
            .get_resource::<CubeSurfaceResidency>()
            .is_none_or(|old| old.last_demand.as_ref() != Some(demand))
    {
        state.app.world_mut().insert_resource(next);
    }
    Ok(changed)
}

fn is_ancestor(ancestor: &CubeSurfaceAddress, child: &CubeSurfaceAddress) -> bool {
    ancestor.face == child.face
        && ancestor.tiles.len() <= child.tiles.len()
        && child.tiles.starts_with(&ancestor.tiles)
}

pub(crate) fn clear(state: &mut PocUniverseState) {
    state
        .app
        .world_mut()
        .insert_resource(CubeSurfaceResidency::default());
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
