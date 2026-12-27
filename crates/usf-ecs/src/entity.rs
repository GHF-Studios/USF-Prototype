/// Opaque identity for an entity in a USF ECS world.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Entity(bevy_ecs::entity::Entity);

/// A lookup from identities in one entity set to their corresponding
/// identities in another. Unmapped entities remain unchanged.
#[derive(Debug, Clone, Default)]
pub struct EntityMap(std::collections::HashMap<Entity, Entity>);

impl EntityMap {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert(&mut self, source: Entity, target: Entity) -> Option<Entity> {
        self.0.insert(source, target)
    }

    pub fn get(&self, source: Entity) -> Option<Entity> {
        self.0.get(&source).copied()
    }

    pub fn map(&self, source: Entity) -> Entity {
        self.get(source).unwrap_or(source)
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// Supplies entity remapping to content-authored data.
pub trait EntityMapper {
    fn get_mapped(&mut self, source: Entity) -> Entity;
    fn set_mapped(&mut self, source: Entity, target: Entity);
}

impl EntityMapper for EntityMap {
    fn get_mapped(&mut self, source: Entity) -> Entity {
        self.map(source)
    }

    fn set_mapped(&mut self, source: Entity, target: Entity) {
        self.insert(source, target);
    }
}

impl bevy_ecs::entity::EntityMapper for EntityMap {
    fn get_mapped(&mut self, source: bevy_ecs::entity::Entity) -> bevy_ecs::entity::Entity {
        self.map(Entity::from_backend(source)).backend()
    }

    fn set_mapped(&mut self, source: bevy_ecs::entity::Entity, target: bevy_ecs::entity::Entity) {
        self.insert(Entity::from_backend(source), Entity::from_backend(target));
    }
}

/// Updates entity references held by an authored value.
pub trait MapEntities {
    fn map_entities<M: EntityMapper>(&mut self, mapper: &mut M);
}

impl MapEntities for Entity {
    fn map_entities<M: EntityMapper>(&mut self, mapper: &mut M) {
        *self = mapper.get_mapped(*self);
    }
}

impl<T: MapEntities> MapEntities for Option<T> {
    fn map_entities<M: EntityMapper>(&mut self, mapper: &mut M) {
        if let Some(value) = self {
            value.map_entities(mapper);
        }
    }
}

impl<T: MapEntities> MapEntities for Vec<T> {
    fn map_entities<M: EntityMapper>(&mut self, mapper: &mut M) {
        for value in self {
            value.map_entities(mapper);
        }
    }
}

impl<T: MapEntities, const N: usize> MapEntities for [T; N] {
    fn map_entities<M: EntityMapper>(&mut self, mapper: &mut M) {
        for value in self {
            value.map_entities(mapper);
        }
    }
}

impl<T: MapEntities> MapEntities for Box<T> {
    fn map_entities<M: EntityMapper>(&mut self, mapper: &mut M) {
        (**self).map_entities(mapper);
    }
}

/// A collection of entity identities with duplicates removed.
///
/// Iteration follows entity ordering, not insertion order. Use this when a
/// query operation needs to visit each requested entity at most once.
#[derive(Debug, Clone, Default)]
pub struct UniqueEntities(std::collections::BTreeSet<bevy_ecs::entity::Entity>);

impl UniqueEntities {
    pub fn new(entities: impl IntoIterator<Item = Entity>) -> Self {
        Self(entities.into_iter().map(Entity::backend).collect())
    }

    pub fn insert(&mut self, entity: Entity) -> bool {
        self.0.insert(entity.backend())
    }

    pub fn contains(&self, entity: Entity) -> bool {
        self.0.contains(&entity.backend())
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = Entity> + '_ {
        self.0.iter().copied().map(Entity::from_backend)
    }

    pub(crate) fn backend(&self) -> &std::collections::BTreeSet<bevy_ecs::entity::Entity> {
        &self.0
    }
}

impl Entity {
    pub(crate) fn from_backend(entity: bevy_ecs::entity::Entity) -> Self {
        Self(entity)
    }
    pub(crate) fn backend(self) -> bevy_ecs::entity::Entity {
        self.0
    }
    pub fn to_bits(self) -> u64 {
        self.0.to_bits()
    }
    /// Reconstructs an entity identity previously captured with `to_bits`.
    /// The result is only useful for the same running world/session.
    pub fn from_bits(bits: u64) -> Self {
        Self(bevy_ecs::entity::Entity::from_bits(bits))
    }
    /// Compact index within the current world. Reused after an entity is removed.
    pub fn index(self) -> u32 {
        self.0.index_u32()
    }
}

/// A failure while materializing a reserved entity identity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntitySpawnError {
    /// The identity was not allocated by this world's entity allocator.
    Invalid(Entity),
    /// The identity already has a live entity.
    AlreadySpawned,
    /// The entity was removed while its bundle was being inserted.
    Disappeared(Entity),
}

impl From<bevy_ecs::entity::SpawnError> for EntitySpawnError {
    fn from(error: bevy_ecs::entity::SpawnError) -> Self {
        match error {
            bevy_ecs::entity::SpawnError::Invalid(error) => {
                Self::Invalid(Entity::from_backend(error.entity))
            }
            bevy_ecs::entity::SpawnError::AlreadySpawned => Self::AlreadySpawned,
        }
    }
}

impl core::fmt::Display for EntitySpawnError {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Invalid(entity) => write!(
                formatter,
                "entity {entity:?} was not allocated by this world"
            ),
            Self::AlreadySpawned => formatter.write_str("entity is already spawned"),
            Self::Disappeared(entity) => write!(
                formatter,
                "entity {entity:?} disappeared while being materialized"
            ),
        }
    }
}

impl std::error::Error for EntitySpawnError {}
