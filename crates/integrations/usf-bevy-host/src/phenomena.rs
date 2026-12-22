//! Mapping between logical Phenomena and per-Phenomenon Bevy entities.
//!
//! Stable `PhenomenonId` values identify content actors. Bevy `Entity` values
//! are private host handles and must not escape this adapter as USF identity.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use bevy_ecs::prelude::{Component, Entity, Query, Resource, World};
use usf_core::phenomenon::{Phenomenon, PhenomenonId};

use super::SpatialScale;

/// Logical identity copied onto each typed, scale-specific manifestation.
///
/// The stable Core ID is the content-facing identity; Bevy entities remain
/// private storage handles. Separate typed representations of one logical
/// Phenomenon may therefore carry the same ID in different domains/scales.
#[derive(Component)]
pub(super) struct PhenomenonIdentity {
    pub(super) id: PhenomenonId,
    pub(super) scale: SpatialScale,
}

/// Content-authored state stored separately from its logical identity.
#[derive(Component)]
pub(super) struct PhenomenonState<T> {
    pub(super) value: T,
}

/// Host registration of authored typed Phenomenon collections. The set may
/// contain several scales for one Rust state type, including empty sets.
#[derive(Resource)]
pub(super) struct PhenomenonDomains<T: 'static> {
    pub(super) scales: HashSet<SpatialScale>,
    marker: std::marker::PhantomData<fn() -> T>,
}

pub(super) fn install_phenomena<T>(
    world: &mut World,
    scale: SpatialScale,
    values: Vec<Phenomenon<T>>,
) where
    T: Clone + Send + Sync + 'static,
{
    assert_unique_ids(&values);
    let already_installed = world
        .get_resource::<PhenomenonDomains<T>>()
        .is_some_and(|domains| domains.scales.contains(&scale));
    assert!(
        !already_installed,
        "Phenomena are already installed at this scale"
    );
    if let Some(mut domains) = world.get_resource_mut::<PhenomenonDomains<T>>() {
        domains.scales.insert(scale);
    } else {
        world.insert_resource(PhenomenonDomains::<T> {
            scales: HashSet::from([scale]),
            marker: std::marker::PhantomData,
        });
    }
    for value in values {
        let (id, value) = value.into_parts();
        world.spawn((PhenomenonIdentity { id, scale }, PhenomenonState { value }));
    }
}

/// Clone a typed domain into stable logical-identity order for deterministic
/// content algorithms that prepare a complete candidate before publication.
pub(super) fn collect_phenomena<T>(world: &World, scale: SpatialScale) -> Vec<Phenomenon<T>>
where
    T: Clone + Send + Sync + 'static,
{
    let mut values: Vec<_> = world
        .iter_entities()
        .filter_map(|entity| {
            let identity = entity.get::<PhenomenonIdentity>()?;
            if identity.scale != scale {
                return None;
            }
            Some(Phenomenon::new(
                identity.id,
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
pub(super) fn replace_phenomena<T>(
    world: &mut World,
    scale: SpatialScale,
    values: Vec<Phenomenon<T>>,
) where
    T: Clone + Send + Sync + 'static,
{
    assert_unique_ids(&values);
    assert!(
        world
            .get_resource::<PhenomenonDomains<T>>()
            .is_some_and(|domains| domains.scales.contains(&scale)),
        "Phenomena are not installed at this scale"
    );
    let existing: BTreeMap<_, _> = world
        .iter_entities()
        .filter_map(|entity| {
            entity.get::<PhenomenonState<T>>()?;
            let identity = entity.get::<PhenomenonIdentity>()?;
            (identity.scale == scale).then_some((identity.id, entity.id()))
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
            world.spawn((
                PhenomenonIdentity { id, scale },
                PhenomenonState { value: state },
            ));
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
    scale: SpatialScale,
    values: Vec<Phenomenon<T>>,
) where
    T: Clone + Send + Sync + 'static,
{
    validate_existing_phenomena(instances, scale, &values);
    let mut next_values: BTreeMap<_, _> = values.into_iter().map(Phenomenon::into_parts).collect();
    for (_, identity, mut state) in instances
        .iter_mut()
        .filter(|(_, identity, _)| identity.scale == scale)
    {
        state.value = next_values
            .remove(&identity.id)
            .expect("the candidate identity set was validated");
    }
}

/// Verify candidate lifecycle constraints before any associated resource is
/// committed. Publication repeats this check at its own boundary.
pub(super) fn validate_existing_phenomena<T>(
    instances: &Query<'_, '_, (Entity, &PhenomenonIdentity, &mut PhenomenonState<T>)>,
    scale: SpatialScale,
    values: &[Phenomenon<T>],
) where
    T: Clone + Send + Sync + 'static,
{
    assert_unique_ids(values);
    let existing_ids: BTreeSet<_> = instances
        .iter()
        .filter(|(_, identity, _)| identity.scale == scale)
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
