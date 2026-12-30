use crate::{Commands, Component, ComponentType, Entity, Storage, WorldMut};

/// A group of USF component carriers that can be spawned or inserted together.
/// Implementations are provided for a single carrier and tuples of carriers.
pub trait Bundle {
    /// Opaque backend bundle produced by this authored bundle.
    #[doc(hidden)]
    type Backend: crate::__private::BackendBundle;
    #[doc(hidden)]
    fn into_backend(self) -> Self::Backend;

    /// Materialize a reserved entity with this bundle.
    ///
    /// The default path first creates the empty entity and then inserts the
    /// bundle through its ordinary USF insertion contract. Backends may
    /// override this when they can construct the complete entity directly.
    fn spawn_at_into<'w>(
        self,
        world: &'w mut WorldMut<'_>,
        entity: Entity,
    ) -> Result<crate::EntityMut<'w>, crate::EntitySpawnError>
    where
        Self: Sized,
    {
        {
            let _entity = world.spawn_empty_at(entity)?;
        }
        if !self.insert_into(world, entity) {
            return Err(crate::EntitySpawnError::Disappeared(entity));
        }
        Ok(world.entity_mut(entity))
    }

    /// Spawn a sequence through this bundle's internal backend conversion.
    /// Implementations may use a native batch path without exposing its type.
    fn spawn_many_into<I>(bundles: I, world: &mut WorldMut<'_>) -> Vec<Entity>
    where
        I: IntoIterator<Item = Self>,
        Self: Sized,
    {
        bundles
            .into_iter()
            .map(|bundle| bundle.spawn_into(world))
            .collect()
    }
    #[doc(hidden)]
    fn spawn_into(self, world: &mut WorldMut<'_>) -> Entity;
    #[doc(hidden)]
    fn insert_into(self, world: &mut WorldMut<'_>, entity: Entity) -> bool;
    #[doc(hidden)]
    fn command_spawn(self, commands: &mut Commands<'_, '_>) -> Entity;
    #[doc(hidden)]
    fn command_insert(self, commands: &mut Commands<'_, '_>, entity: Entity);
    #[doc(hidden)]
    /// Insert only when this entity does not already have the bundle's
    /// component types. Custom bundle implementations that need this command
    /// to preserve non-replacing semantics should override the default.
    #[doc(hidden)]
    fn command_try_insert_if_new(self, commands: &mut Commands<'_, '_>, entity: Entity)
    where
        Self: Sized,
    {
        self.command_insert(commands, entity);
    }
}

impl<T: ComponentType, S: Storage> Bundle for Component<T, S> {
    type Backend = Self;

    fn into_backend(self) -> Self::Backend {
        self
    }

    fn spawn_many_into<I>(bundles: I, world: &mut WorldMut<'_>) -> Vec<Entity>
    where
        I: IntoIterator<Item = Self>,
    {
        world
            .inner
            .spawn_batch(bundles)
            .map(Entity::from_backend)
            .collect()
    }
    fn spawn_into(self, world: &mut WorldMut<'_>) -> Entity {
        Entity::from_backend(world.inner.spawn(self).id())
    }
    fn insert_into(self, world: &mut WorldMut<'_>, entity: Entity) -> bool {
        match world.inner.get_entity_mut(entity.backend()) {
            Ok(mut target) => {
                target.insert(self);
                true
            }
            Err(_) => false,
        }
    }
    fn command_spawn(self, commands: &mut Commands<'_, '_>) -> Entity {
        Entity::from_backend(commands.inner.spawn(self).id())
    }
    fn command_insert(self, commands: &mut Commands<'_, '_>, entity: Entity) {
        commands.inner.entity(entity.backend()).insert(self);
    }
    fn command_try_insert_if_new(self, commands: &mut Commands<'_, '_>, entity: Entity) {
        commands
            .inner
            .entity(entity.backend())
            .try_insert_if_new(self);
    }
}

/// A component payload is also a one-component bundle. This matches the usual
/// ECS authoring shape: `world.spawn(Position(...))` without spelling the
/// storage carrier at each call site.
impl<T: ComponentType> Bundle for T {
    type Backend = Component<T>;

    fn into_backend(self) -> Self::Backend {
        Component::new(self)
    }

    fn spawn_many_into<I>(bundles: I, world: &mut WorldMut<'_>) -> Vec<Entity>
    where
        I: IntoIterator<Item = Self>,
    {
        world
            .inner
            .spawn_batch(bundles.into_iter().map(Component::new))
            .map(Entity::from_backend)
            .collect()
    }

    fn spawn_into(self, world: &mut WorldMut<'_>) -> Entity {
        Entity::from_backend(world.inner.spawn(Component::new(self)).id())
    }

    fn insert_into(self, world: &mut WorldMut<'_>, entity: Entity) -> bool {
        match world.inner.get_entity_mut(entity.backend()) {
            Ok(mut target) => {
                target.insert(Component::new(self));
                true
            }
            Err(_) => false,
        }
    }

    fn command_spawn(self, commands: &mut Commands<'_, '_>) -> Entity {
        Entity::from_backend(commands.inner.spawn(Component::new(self)).id())
    }

    fn command_insert(self, commands: &mut Commands<'_, '_>, entity: Entity) {
        commands
            .inner
            .entity(entity.backend())
            .insert(Component::new(self));
    }
    fn command_try_insert_if_new(self, commands: &mut Commands<'_, '_>, entity: Entity) {
        commands
            .inner
            .entity(entity.backend())
            .try_insert_if_new(Component::new(self));
    }
}

macro_rules! tuple_bundle {
    ($($value:ident : $storage:ident),+ $(,)?) => {
        impl<$($value: ComponentType, $storage: Storage),+> Bundle
            for ($(Component<$value, $storage>,)+) {
            type Backend = Self;

            fn into_backend(self) -> Self::Backend {
                self
            }

            fn spawn_many_into<I>(bundles: I, world: &mut WorldMut<'_>) -> Vec<Entity>
            where I: IntoIterator<Item = Self> {
                world.inner.spawn_batch(bundles).map(Entity::from_backend).collect()
            }
            fn spawn_into(self, world: &mut WorldMut<'_>) -> Entity {
                Entity::from_backend(world.inner.spawn(self).id())
            }
            fn insert_into(self, world: &mut WorldMut<'_>, entity: Entity) -> bool {
                match world.inner.get_entity_mut(entity.backend()) {
                    Ok(mut target) => { target.insert(self); true }
                    Err(_) => false,
                }
            }
            fn command_spawn(self, commands: &mut Commands<'_, '_>) -> Entity {
                Entity::from_backend(commands.inner.spawn(self).id())
            }
            fn command_insert(self, commands: &mut Commands<'_, '_>, entity: Entity) {
                commands.inner.entity(entity.backend()).insert(self);
            }
            fn command_try_insert_if_new(self, commands: &mut Commands<'_, '_>, entity: Entity) {
                commands.inner.entity(entity.backend()).try_insert_if_new(self);
            }
        }
    };
}

tuple_bundle!(A: SA, B: SB);
tuple_bundle!(A: SA, B: SB, C: SC);
tuple_bundle!(A: SA, B: SB, C: SC, D: SD);
tuple_bundle!(A: SA, B: SB, C: SC, D: SD, E: SE);
tuple_bundle!(A: SA, B: SB, C: SC, D: SD, E: SE, F: SF);
tuple_bundle!(A: SA, B: SB, C: SC, D: SD, E: SE, F: SF, G: SG);
tuple_bundle!(A: SA, B: SB, C: SC, D: SD, E: SE, F: SF, G: SG, H: SH);

macro_rules! tuple_payload_bundle {
    ($($type:ident : $value:ident),+ $(,)?) => {
        impl<$($type: ComponentType),+> Bundle for ($($type,)+) {
            type Backend = ($(Component<$type>,)+);

            fn into_backend(self) -> Self::Backend {
                let ($($value,)+) = self;
                ($(Component::new($value),)+)
            }

            fn spawn_many_into<I>(bundles: I, world: &mut WorldMut<'_>) -> Vec<Entity>
            where I: IntoIterator<Item = Self> {
                world.inner.spawn_batch(bundles.into_iter().map(|($($value,)+)|
                    ($(Component::new($value),)+)
                )).map(Entity::from_backend).collect()
            }
            fn spawn_into(self, world: &mut WorldMut<'_>) -> Entity {
                let ($($value,)+) = self;
                Entity::from_backend(world.inner.spawn(($(Component::new($value),)+)).id())
            }
            fn insert_into(self, world: &mut WorldMut<'_>, entity: Entity) -> bool {
                let ($($value,)+) = self;
                match world.inner.get_entity_mut(entity.backend()) {
                    Ok(mut target) => { target.insert(($(Component::new($value),)+)); true }
                    Err(_) => false,
                }
            }
            fn command_spawn(self, commands: &mut Commands<'_, '_>) -> Entity {
                let ($($value,)+) = self;
                Entity::from_backend(commands.inner.spawn(($(Component::new($value),)+)).id())
            }
            fn command_insert(self, commands: &mut Commands<'_, '_>, entity: Entity) {
                let ($($value,)+) = self;
                commands.inner.entity(entity.backend()).insert(($(Component::new($value),)+));
            }
            fn command_try_insert_if_new(self, commands: &mut Commands<'_, '_>, entity: Entity) {
                let ($($value,)+) = self;
                commands.inner.entity(entity.backend()).try_insert_if_new(($(Component::new($value),)+));
            }
        }
    };
}

tuple_payload_bundle!(A: a, B: b);
tuple_payload_bundle!(A: a, B: b, C: c);
tuple_payload_bundle!(A: a, B: b, C: c, D: d);
tuple_payload_bundle!(A: a, B: b, C: c, D: d, E: e);
tuple_payload_bundle!(A: a, B: b, C: c, D: d, E: e, F: f);
tuple_payload_bundle!(A: a, B: b, C: c, D: d, E: e, F: f, G: g);
tuple_payload_bundle!(A: a, B: b, C: c, D: d, E: e, F: f, G: g, H: h);
