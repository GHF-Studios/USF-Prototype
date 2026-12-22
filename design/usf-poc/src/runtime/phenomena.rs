//! POC mapping between logical Phenomena and per-Phenomenon Bevy entities.
//!
//! Stable `PhenomenonId` values identify content actors. Bevy `Entity` values
//! are private host handles and must not escape this adapter as USF identity.

use std::{
    collections::{BTreeMap, BTreeSet},
    marker::PhantomData,
};

use bevy_ecs::prelude::{Component, Entity, Query, Resource, World};
use usf::phenomenon::Phenomenon;

use super::SpatialScale;

/// A POC-local Bevy manifestation of one logical Phenomenon.
#[derive(Component)]
pub(super) struct PhenomenonInstance<T> {
    pub(super) value: Phenomenon<T>,
}

/// Declares the scale at which this authored Phenomenon type participates.
#[derive(Resource)]
pub(super) struct PhenomenonDomain<T: 'static> {
    pub(super) scale: SpatialScale,
    marker: PhantomData<fn() -> T>,
}

pub(super) fn install_phenomena<T>(
    world: &mut World,
    scale: SpatialScale,
    values: Vec<Phenomenon<T>>,
) where
    T: Clone + Send + Sync + 'static,
{
    assert_unique_ids(&values);
    world.insert_resource(PhenomenonDomain::<T> {
        scale,
        marker: PhantomData,
    });
    for value in values {
        world.spawn(PhenomenonInstance { value });
    }
}

/// Clone a typed domain into stable logical-identity order for deterministic
/// content algorithms that prepare a complete candidate before publication.
pub(super) fn collect_phenomena<T>(world: &World) -> Vec<Phenomenon<T>>
where
    T: Clone + Send + Sync + 'static,
{
    let mut values: Vec<_> = world
        .iter_entities()
        .filter_map(|entity| entity.get::<PhenomenonInstance<T>>())
        .map(|instance| instance.value.clone())
        .collect();
    values.sort_by_key(Phenomenon::id);
    values
}

/// Publish a complete domain candidate while retaining existing ECS entities
/// for identities that remain present. Other components attached to those
/// entities therefore survive a content-state replacement.
pub(super) fn replace_phenomena<T>(world: &mut World, values: Vec<Phenomenon<T>>)
where
    T: Clone + Send + Sync + 'static,
{
    assert_unique_ids(&values);
    assert!(
        world.contains_resource::<PhenomenonDomain<T>>(),
        "Phenomena are not installed"
    );
    let existing: BTreeMap<_, _> = world
        .iter_entities()
        .filter_map(|entity| {
            entity
                .get::<PhenomenonInstance<T>>()
                .map(|instance| (instance.value.id(), entity.id()))
        })
        .collect();
    let next_ids: BTreeSet<_> = values.iter().map(Phenomenon::id).collect();

    for value in values {
        if let Some(entity) = existing.get(&value.id()) {
            world
                .entity_mut(*entity)
                .insert(PhenomenonInstance { value });
        } else {
            world.spawn(PhenomenonInstance { value });
        }
    }

    for (id, entity) in existing {
        if !next_ids.contains(&id) {
            world.despawn(entity);
        }
    }
}

/// Publish an evolution candidate into the existing typed ECS entities.
/// Scheduled evolution cannot create or remove Phenomena; those lifecycle
/// changes use the runtime command path and `replace_phenomena` above.
pub(super) fn publish_existing_phenomena<T>(
    instances: &mut Query<'_, '_, (Entity, &mut PhenomenonInstance<T>)>,
    values: Vec<Phenomenon<T>>,
) where
    T: Clone + Send + Sync + 'static,
{
    validate_existing_phenomena(instances, &values);
    let mut next_values: BTreeMap<_, _> = values
        .into_iter()
        .map(|value| (value.id(), value))
        .collect();
    for (_, mut instance) in instances.iter_mut() {
        let id = instance.value.id();
        instance.value = next_values
            .remove(&id)
            .expect("the candidate identity set was validated");
    }
}

/// Verify candidate lifecycle constraints before any associated resource is
/// committed. Publication repeats this check at its own boundary.
pub(super) fn validate_existing_phenomena<T>(
    instances: &Query<'_, '_, (Entity, &mut PhenomenonInstance<T>)>,
    values: &[Phenomenon<T>],
) where
    T: Clone + Send + Sync + 'static,
{
    assert_unique_ids(values);
    let existing_ids: BTreeSet<_> = instances
        .iter()
        .map(|(_, instance)| instance.value.id())
        .collect();
    let next_ids: BTreeSet<_> = values.iter().map(Phenomenon::id).collect();
    assert_eq!(
        existing_ids, next_ids,
        "scheduled Phenomenon evolution must preserve its identity set"
    );
}

fn assert_unique_ids<T>(values: &[Phenomenon<T>]) {
    let mut ids = BTreeSet::new();
    assert!(
        values.iter().all(|value| ids.insert(value.id())),
        "Phenomenon IDs must be unique within an installed domain"
    );
}
