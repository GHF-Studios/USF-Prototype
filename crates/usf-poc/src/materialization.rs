//! Selected-path traversal, clipping, and ECS realization of one geometry.
use std::collections::HashMap;

use usf_core::{ChildCell, LocalPosition, RealizationId, RuntimeError, Scale, ScalePathAddress};
use usf_ecs::{Entity, TableStorage, WorldMut};

use crate::{geometry::GeometryBounds, model::PhenomenonModel, PocUniverseDefinition};

pub(crate) struct InstalledUniverse {
    pub definition: PocUniverseDefinition,
    pub entities: Vec<Entity>,
    // One POC Phenomenon: an address identifies its scale-local realization.
    // Keep associations when entities leave the selected path so revisits
    // restore identity without deriving it from a scale slot or ECS handle.
    realization_ids: HashMap<ScalePathAddress, RealizationId>,
    pub selected_scale: Scale,
    pub pending_anchor: Option<LocalPosition>,
}

pub(crate) fn validate(definition: &PocUniverseDefinition) -> Result<(), RuntimeError> {
    let phenomenon = &definition.phenomenon;
    let bounds = phenomenon
        .geometry
        .bounds()
        .ok_or_else(|| RuntimeError("geometry extent must be positive and finite".into()))?;
    if phenomenon.name.trim().is_empty() || phenomenon.geometry.scale != Scale::COARSEST {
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
    world.insert_resource(InstalledUniverse {
        definition,
        entities: Vec::new(),
        realization_ids: HashMap::new(),
        selected_scale: Scale::COARSEST,
        pending_anchor: None,
    });
    rebuild_from(world, 0, anchor);
}

/// All callers validate the anchor against the existing local subvolume first.
/// Preserve the prefix and rebuild only this scale and its selected finer tail.
fn rebuild_from(world: &mut WorldMut<'_>, start: usize, anchor: LocalPosition) {
    let state = world
        .get_resource::<InstalledUniverse>()
        .expect("installed Universe");
    let phenomenon = state.definition.phenomenon.clone();
    let selected_scale = state.selected_scale;
    let old_entities = state.entities.clone();
    let (mut address, mut bounds) = if start == 0 {
        (
            ScalePathAddress::root(Scale::COARSEST),
            phenomenon.geometry.bounds().unwrap(),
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
            parent_anchor.coordinates()[axis].clamp(
                physical.min[axis],
                f64::from_bits(physical.max[axis].to_bits() - 1),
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
        let realization = {
            let mut state = world.get_resource_mut::<InstalledUniverse>().unwrap();
            let next_id = RealizationId::new(state.realization_ids.len() as u64 + 1);
            *state
                .realization_ids
                .entry(address.clone())
                .or_insert(next_id)
        };
        let model = PhenomenonModel {
            phenomenon: phenomenon.id,
            realization,
            scale: address.scale(),
            address: address.clone(),
            anchor: local_anchor,
            parent: entities.last().copied(),
        };
        let mesh = if address.scale() == selected_scale {
            phenomenon.geometry.mesh(&address, bounds)
        } else {
            Default::default()
        };
        let entity = if let Some(&entity) = old_entities.get(index).filter(|&&entity| {
            world
                .get::<PhenomenonModel, TableStorage>(entity)
                .unwrap()
                .address
                == address
        }) {
            world.entity_mut(entity).insert((model, bounds, mesh));
            entity
        } else {
            if let Some(&old) = old_entities.get(index) {
                world.despawn(old);
            }
            world.spawn((model, bounds, mesh)).id()
        };
        entities.push(entity);
        if address.scale().finer().is_none() {
            break;
        }
        let (cell, next_anchor) = ChildCell::select(local_anchor).expect("bounded local anchor");
        bounds = clip_child(bounds, cell);
        address = address.child(cell).expect("finer scale exists");
        local_anchor = next_anchor;
    }
    world
        .get_resource_mut::<InstalledUniverse>()
        .unwrap()
        .entities = entities;
}

pub(crate) fn select_scale(world: &mut WorldMut<'_>, scale: Scale) {
    let (definition, entities) = {
        let state = world
            .get_resource::<InstalledUniverse>()
            .expect("installed Universe");
        (
            state.definition.phenomenon.geometry.clone(),
            state.entities.clone(),
        )
    };
    let index = (Scale::COARSEST.exponent() - scale.exponent()) as usize;
    for &entity in &entities {
        world
            .entity_mut(entity)
            .insert(crate::geometry::SurfaceMesh::default());
    }
    let entity = entities[index];
    let address = world
        .get::<PhenomenonModel, TableStorage>(entity)
        .expect("scale realization exists")
        .address
        .clone();
    let bounds = *world
        .get::<GeometryBounds, TableStorage>(entity)
        .expect("scale realization bounds exist");
    let mesh = definition.mesh(&address, bounds);
    world.entity_mut(entity).insert(mesh);
}

fn clip_child(bounds: GeometryBounds, cell: ChildCell) -> GeometryBounds {
    let digits = cell.digits();
    let lower = digits.map(|digit| f64::from(digit) / 10.0);
    let upper = digits.map(|digit| f64::from(digit + 1) / 10.0);
    let min: [f64; 3] = std::array::from_fn(|axis| bounds.min[axis].max(lower[axis]));
    let max: [f64; 3] = std::array::from_fn(|axis| bounds.max[axis].min(upper[axis]));
    GeometryBounds {
        min: std::array::from_fn(|axis| ((min[axis] - lower[axis]) * 10.0).clamp(0.0, 1.0)),
        max: std::array::from_fn(|axis| ((max[axis] - lower[axis]) * 10.0).clamp(0.0, 1.0)),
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
