//! Mapping between logical Phenomena and per-Phenomenon Bevy entities.
//!
//! Stable `PhenomenonId` values identify content actors. Bevy `Entity` values
//! are private host handles and must not escape this adapter as USF identity.

use std::collections::{BTreeSet, HashSet};

use bevy_ecs::prelude::{Component, Resource, World};
use usf_core::phenomenon::{Phenomenon, PhenomenonId};

use super::SpatialScale;

/// Logical identity copied onto each typed, scale-specific manifestation.
///
/// The stable Core ID is the content-facing identity; Bevy entities remain
/// private storage handles. Separate typed representations of one logical
/// Phenomenon may therefore carry the same ID in different domains/scales.
#[derive(Component)]
pub struct PhenomenonIdentity {
    id: PhenomenonId,
    scale: SpatialScale,
}

impl PhenomenonIdentity {
    pub fn id(&self) -> PhenomenonId {
        self.id
    }
    pub fn scale(&self) -> SpatialScale {
        self.scale
    }
}

/// Content-authored state stored separately from its logical identity.
#[derive(Component)]
pub struct PhenomenonState<T> {
    value: T,
}

impl<T> PhenomenonState<T> {
    pub fn value(&self) -> &T {
        &self.value
    }
    pub fn value_mut(&mut self) -> &mut T {
        &mut self.value
    }
    pub fn replace(&mut self, value: T) {
        self.value = value;
    }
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

fn assert_unique_ids<T>(values: &[Phenomenon<T>]) {
    let mut ids = BTreeSet::new();
    assert!(
        values.iter().all(|value| ids.insert(value.id())),
        "Phenomenon IDs must be unique within an installed domain"
    );
}
