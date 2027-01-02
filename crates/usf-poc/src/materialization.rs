//! Selected-path traversal, clipping, and ECS realization of one geometry.
use std::collections::HashMap;

use usf_core::{
    AddressedPosition, ChildCell, LocalPosition, RealizationId, RuntimeError, Scale,
    ScalePathAddress,
};
use usf_ecs::{Entity, TableStorage, WorldMut};

use crate::{
    PocUniverseDefinition,
    geometry::GeometryBounds,
    model::{Phenomenon, PhenomenonModel},
};

pub(crate) struct InstalledUniverse {
    pub definition: PocUniverseDefinition,
    pub phenomenon: Option<Entity>,
    pub entities: Vec<Entity>,
    // One POC Phenomenon: an address identifies its scale-local realization.
    // Keep associations when entities leave the selected path so revisits
    // restore identity without deriving it from a scale slot or ECS handle.
    realization_ids: HashMap<ScalePathAddress, RealizationId>,
    pub selected_scale: Scale,
    pub pending_anchor: Option<LocalPosition>,
}

pub(crate) fn validate(definition: &PocUniverseDefinition) -> Result<(), RuntimeError> {
    let Some(phenomenon) = &definition.phenomenon else {
        return Ok(());
    };
    let bounds = phenomenon
        .model
        .geometry
        .bounds()
        .ok_or_else(|| RuntimeError("geometry extent must be positive and finite".into()))?;
    if phenomenon.name.trim().is_empty() || phenomenon.model.geometry.scale != Scale::COARSEST {
        return Err(RuntimeError(
            "the named POC geometry must be authored at S+35".into(),
        ));
    }
    if !(0..3).all(|axis| bounds.min[axis] >= 0.0 && bounds.max[axis] <= 1.0)
        || !bounds.contains(definition.initial_anchor)
    {
        return Err(RuntimeError(
            "root geometry envelope must fit its local cell and contain the anchor".into(),
        ));
    }
    Ok(())
}

pub(crate) fn install(world: &mut WorldMut<'_>, definition: PocUniverseDefinition) {
    let anchor = definition.initial_anchor;
    let phenomenon = definition.phenomenon.as_ref().map(|definition| {
        world
            .spawn(Phenomenon {
                id: definition.id,
                name: definition.name.clone(),
            })
            .id()
    });
    world.insert_resource(InstalledUniverse {
        definition,
        phenomenon,
        entities: Vec::new(),
        realization_ids: HashMap::new(),
        selected_scale: Scale::COARSEST,
        pending_anchor: None,
    });
    if world
        .get_resource::<InstalledUniverse>()
        .unwrap()
        .phenomenon
        .is_some()
    {
        rebuild_from(world, 0, anchor);
    }
}

/// All callers validate the anchor against the existing local subvolume first.
/// Preserve the prefix and rebuild only this scale and its selected finer tail.
fn rebuild_from(world: &mut WorldMut<'_>, start: usize, anchor: LocalPosition) {
    let active_scale = world
        .get_resource::<InstalledUniverse>()
        .expect("installed Universe")
        .selected_scale;
    let last_scale = active_scale.finer().unwrap_or(active_scale);
    rebuild_path(world, start, anchor, None, last_scale);
}

/// Rebuild the one realized path for an exact addressed camera observation.
/// The camera's path selects each already known ancestor cell; its local point
/// then selects the finer tail below the active scale.
pub(crate) fn rebuild_addressed(
    world: &mut WorldMut<'_>,
    position: &AddressedPosition,
    start: usize,
) {
    let last_scale = position.scale().finer().unwrap_or(position.scale());
    let last_position = position
        .at_scale(last_scale)
        .expect("the adjacent finer scale is representable");
    let start_scale = Scale::new(Scale::COARSEST.exponent() - start as i8)
        .expect("materialized path index has a scale");
    let start_position = position
        .at_scale(start_scale)
        .expect("materialized path has an address at its start scale");
    rebuild_path(
        world,
        start,
        start_position.local(),
        Some((
            last_position.address().path(),
            position.scale(),
            position.local(),
        )),
        last_scale,
    );
}

fn rebuild_path(
    world: &mut WorldMut<'_>,
    start: usize,
    anchor: LocalPosition,
    addressed: Option<(&[ChildCell], Scale, LocalPosition)>,
    last_scale: Scale,
) {
    let state = world
        .get_resource::<InstalledUniverse>()
        .expect("installed Universe");
    let phenomenon = state
        .definition
        .phenomenon
        .clone()
        .expect("only a populated Universe can rebuild its realization path");
    let owner = state.phenomenon.expect("populated Phenomenon entity");
    let old_entities = state.entities.clone();
    let (mut address, mut bounds) = if start == 0 {
        (
            ScalePathAddress::root(Scale::COARSEST),
            phenomenon.model.geometry.bounds().unwrap(),
        )
    } else {
        let entity = old_entities[start];
        (
            world
                .get::<PhenomenonModel, TableStorage>(entity)
                .unwrap()
                .address
                .clone(),
            *world.get::<GeometryBounds, TableStorage>(entity).unwrap(),
        )
    };
    // Update coarser observation anchors via inverse rebasing without changing
    // their addresses. A selected-scale anchor stays within its current cell.
    let mut parent_anchor = anchor;
    for index in (0..start).rev() {
        parent_anchor = address
            .path()
            .get(index)
            .unwrap()
            .to_parent(parent_anchor)
            .unwrap();
        let entity = old_entities[index];
        // Core rebasing respects the address cell, but this model's physical
        // subvolume can end earlier. Keep rounding below its excluded maximum.
        let physical = world.get::<GeometryBounds, TableStorage>(entity).unwrap();
        parent_anchor = LocalPosition::new(std::array::from_fn(|axis| {
            let max_inside = last_inside(physical.min[axis], physical.max[axis]);
            parent_anchor.coordinates()[axis].clamp(
                physical.min[axis],
                max_inside,
            )
        }))
        .expect("finite physical bounds");
        let mut model = world
            .get::<PhenomenonModel, TableStorage>(entity)
            .unwrap()
            .clone();
        model.anchor = parent_anchor;
        world.entity_mut(entity).insert(model);
    }
    let mut entities = old_entities[..start].to_vec();
    let mut local_anchor = anchor;
    loop {
        let index = entities.len();
        if let Some((_, target_scale, target_local)) = addressed {
            if address.scale() == target_scale {
                local_anchor = target_local;
            }
        }
        let realization = {
            let mut state = world.get_resource_mut::<InstalledUniverse>().unwrap();
            let next_id = RealizationId::new(state.realization_ids.len() as u64 + 1);
            *state
                .realization_ids
                .entry(address.clone())
                .or_insert(next_id)
        };
        let model = PhenomenonModel {
            owner,
            realization,
            scale: address.scale(),
            address: address.clone(),
            anchor: local_anchor,
            parent: entities.last().copied(),
        };
        let entity = if let Some(&entity) = old_entities.get(index).filter(|&&entity| {
            world
                .get::<PhenomenonModel, TableStorage>(entity)
                .unwrap()
                .address
                == address
        }) {
            world.entity_mut(entity).insert((model, bounds));
            entity
        } else {
            if let Some(&old) = old_entities.get(index) {
                world.despawn(old);
            }
            world.spawn((model, bounds)).id()
        };
        entities.push(entity);
        if address.scale() == last_scale {
            break;
        }
        let forced_cell = addressed
            .and_then(|(path, _, _)| path.get(index).copied());
        let (cell, next_anchor) = forced_cell.map_or_else(
            || ChildCell::select(local_anchor).expect("bounded local anchor"),
            |cell| (cell, cell.from_parent(local_anchor).expect("addressed anchor belongs to its child")),
        );
        bounds = clip_child(bounds, cell, next_anchor);
        address = address.child(cell).expect("finer scale exists");
        local_anchor = next_anchor;
    }
    for &old in old_entities.iter().skip(entities.len()) {
        world.despawn(old);
    }
    world
        .get_resource_mut::<InstalledUniverse>()
        .unwrap()
        .entities = entities;
}

fn clip_child(bounds: GeometryBounds, cell: ChildCell, anchor: LocalPosition) -> GeometryBounds {
    match cell.clip_bounds_from_parent([bounds.min, bounds.max]) {
        Some([min, max]) => GeometryBounds { min, max },
        None => {
            // The address path follows the observer, not the shape's AABB.
            // A valid child chart can therefore contain no part of this
            // Phenomenon. Keep that empty realization instead of panicking or
            // fabricating a volume; the addressed shape sampler will return
            // no surface for it.
            let point = anchor.coordinates();
            GeometryBounds {
                min: point,
                max: point,
            }
        }
    }
}

fn last_inside(min: f64, exclusive_max: f64) -> f64 {
    debug_assert!(min <= exclusive_max);
    if min == exclusive_max {
        min
    } else {
        exclusive_max.next_down()
    }
}

pub(crate) fn apply_navigation(world: &mut WorldMut<'_>) {
    let mut state = world
        .get_resource_mut::<InstalledUniverse>()
        .expect("installed Universe");
    let pending = state.pending_anchor.take();
    let start = (Scale::COARSEST.exponent() - state.selected_scale.exponent()) as usize;
    drop(state);
    if let Some(anchor) = pending {
        rebuild_from(world, start, anchor);
    }
}

#[cfg(test)]
mod tests {
    use super::last_inside;

    #[test]
    fn exclusive_bound_clamp_handles_empty_and_negative_regions() {
        assert_eq!(last_inside(0.0, 0.0), 0.0);
        assert!(last_inside(-2.0, -1.0) < -1.0);
        assert!(last_inside(-1.0, 0.0) < 0.0);
    }
}
