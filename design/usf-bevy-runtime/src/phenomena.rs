//! Mapping between logical Phenomena and per-Phenomenon Bevy entities.
//!
//! Stable `PhenomenonId` values identify content actors. Bevy `Entity` values
//! are private host handles and must not escape this adapter as USF identity.

use std::{
    collections::{BTreeMap, BTreeSet},
    marker::PhantomData,
};

use bevy_ecs::prelude::{Component, Entity, Query, Resource, World};
use usf::phenomenon::{Phenomenon, PhenomenonId};

use super::SpatialScale;

/// Logical identity copied onto each typed, scale-specific manifestation.
///
/// The stable Core ID is the content-facing identity; Bevy entities remain
/// private storage handles. Separate typed representations of one logical
/// Phenomenon may therefore carry the same ID in different domains/scales.
#[derive(Component)]
pub(super) struct PhenomenonIdentity {
    pub(super) id: PhenomenonId,
}

/// Content-authored state stored separately from its logical identity.
#[derive(Component)]
pub(super) struct PhenomenonState<T> {
    pub(super) value: T,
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
        let (id, value) = value.into_parts();
        world.spawn((PhenomenonIdentity { id }, PhenomenonState { value }));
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
        .filter_map(|entity| {
            Some(Phenomenon::new(
                entity.get::<PhenomenonIdentity>()?.id,
                entity.get::<PhenomenonState<T>>()?.value.clone(),
            ))
        })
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
            entity.get::<PhenomenonState<T>>()?;
            Some((entity.get::<PhenomenonIdentity>()?.id, entity.id()))
        })
        .collect();
    let next_ids: BTreeSet<_> = values.iter().map(Phenomenon::id).collect();

    for value in values {
        let (id, state) = value.into_parts();
        if let Some(entity) = existing.get(&id) {
            world
                .entity_mut(*entity)
                .insert(PhenomenonState { value: state });
        } else {
            world.spawn((PhenomenonIdentity { id }, PhenomenonState { value: state }));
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
    instances: &mut Query<'_, '_, (Entity, &PhenomenonIdentity, &mut PhenomenonState<T>)>,
    values: Vec<Phenomenon<T>>,
) where
    T: Clone + Send + Sync + 'static,
{
    validate_existing_phenomena(instances, &values);
    let mut next_values: BTreeMap<_, _> = values.into_iter().map(Phenomenon::into_parts).collect();
    for (_, identity, mut state) in instances.iter_mut() {
        state.value = next_values
            .remove(&identity.id)
            .expect("the candidate identity set was validated");
    }
}

/// Verify candidate lifecycle constraints before any associated resource is
/// committed. Publication repeats this check at its own boundary.
pub(super) fn validate_existing_phenomena<T>(
    instances: &Query<'_, '_, (Entity, &PhenomenonIdentity, &mut PhenomenonState<T>)>,
    values: &[Phenomenon<T>],
) where
    T: Clone + Send + Sync + 'static,
{
    assert_unique_ids(values);
    let existing_ids: BTreeSet<_> = instances
        .iter()
        .map(|(_, identity, _)| identity.id)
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
