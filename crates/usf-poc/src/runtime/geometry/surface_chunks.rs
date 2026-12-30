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
    next_chart_id: u64,
    last_demand: Option<ViewDemand>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ResidentSurfacePatch {
    address: CubeSurfaceAddress,
    pub(crate) chart: SpatialChartSnapshot,
    pub(crate) mapping: SpatialChartMappingSnapshot,
    pub(crate) geometry: SpatialGeometrySnapshot,
}

pub(crate) fn service_view(
    state: &mut PocUniverseState,
    context: &ObservationContext,
) -> Result<bool, RuntimeError> {
    let Some(demand) = context.view_demand.as_ref() else {
        return Ok(false);
    };
    if !demand.is_valid() {
        return Ok(false);
    }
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
        let changed = state
            .app
            .world()
            .get_resource::<CubeSurfaceResidency>()
            .is_some_and(|residency| !residency.patches.is_empty());
        clear(state);
        return Ok(changed);
    };
    let root_chart = root_procedure.chart_id;
    let anchor = demand.chart_anchor.unwrap_or(root_chart);
    let (parent, existing, retained, next_chart_id) = {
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
                    Some((
                        patch.address.clone(),
                        patch.chart.scale.parse::<i32>().ok()?,
                    ))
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
                    .is_some_and(|(address, _)| is_ancestor(&patch.address, address))
            })
            .cloned()
            .collect::<Vec<_>>();
        (
            parent,
            existing,
            retained,
            residency.map_or(2, |residency| residency.next_chart_id.max(2)),
        )
    };
    let parent_scale = parent.as_ref().map(|(_, scale)| *scale).unwrap_or_else(|| {
        if anchor == root_chart {
            root.scale.label()
        } else {
            i32::MIN
        }
    });
    if parent_scale <= finest_scale.label() || (parent.is_none() && anchor != root_chart) {
        return Ok(false);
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
        parent: parent.as_ref().map(|(address, _)| address.clone()),
        center: parent.as_ref().map_or(root_procedure.center, |_| [0.0; 3]),
        half_extent: parent
            .as_ref()
            .map_or(root_procedure.half_extent, |_| [1.0; 3]),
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
        next_chart_id,
        last_demand: Some(demand.clone()),
    };
    let (vertices, triangles) = CubeSurfacePartitionKernel::patch_mesh();
    for candidate in candidates {
        let chart = if let Some(chart) = existing.get(&candidate.address) {
            *chart
        } else {
            let chart = SpatialChartId::new(next.next_chart_id);
            next.next_chart_id = next
                .next_chart_id
                .checked_add(1)
                .ok_or_else(|| RuntimeError("surface chart ID space exhausted".into()))?;
            chart
        };
        next.patches.push(ResidentSurfacePatch {
            address: candidate.address,
            chart: SpatialChartSnapshot {
                id: chart,
                scale: child_scale.label().to_string(),
                name: format!("Cube surface · S{}", child_scale.label()),
                local_bounds: Some(SpatialChartBoundsSnapshot {
                    center: [0.0; 3],
                    half_extent: [1.0; 3],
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
