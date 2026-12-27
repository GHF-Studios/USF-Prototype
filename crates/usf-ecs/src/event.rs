/// A typed, immediately-triggered event payload. It is distinct from a buffered
/// [`crate::Message`]: triggering runs matching observers during this transition.
#[repr(transparent)]
pub struct Event<T>(pub(crate) T);

impl<T> Event<T> {
    pub fn new(value: T) -> Self {
        Self(value)
    }
    pub fn into_inner(self) -> T {
        self.0
    }
    pub fn as_inner(&self) -> &T {
        &self.0
    }
    pub fn as_inner_mut(&mut self) -> &mut T {
        &mut self.0
    }
}
impl<T: Send + Sync + 'static> bevy_ecs::event::Event for Event<T> {
    type Trigger<'a> = bevy_ecs::event::GlobalTrigger;
}

/// An immediately-triggered event addressed to one entity.
pub struct EntityEvent<T> {
    target: crate::Entity,
    pub(crate) value: T,
}
impl<T> EntityEvent<T> {
    pub fn new(target: crate::Entity, value: T) -> Self {
        Self { target, value }
    }
    pub fn target(&self) -> crate::Entity {
        self.target
    }
    pub fn into_inner(self) -> T {
        self.value
    }
    pub fn as_inner(&self) -> &T {
        &self.value
    }
    pub fn as_inner_mut(&mut self) -> &mut T {
        &mut self.value
    }
}
impl<T: Send + Sync + 'static> bevy_ecs::event::Event for EntityEvent<T> {
    type Trigger<'a> = bevy_ecs::event::EntityTrigger;
}
impl<T: Send + Sync + 'static> bevy_ecs::event::EntityEvent for EntityEvent<T> {
    fn event_target(&self) -> bevy_ecs::entity::Entity {
        self.target.backend()
    }
}

/// An entity-targeted event whose observers may additionally match an
/// authored bundle of component types.
pub struct EntityComponentEvent<T> {
    target: crate::Entity,
    pub(crate) value: T,
}

impl<T> EntityComponentEvent<T> {
    pub(crate) fn new(target: crate::Entity, value: T) -> Self {
        Self { target, value }
    }
    pub fn target(&self) -> crate::Entity {
        self.target
    }
    pub fn into_inner(self) -> T {
        self.value
    }
    pub fn as_inner(&self) -> &T {
        &self.value
    }
    pub fn as_inner_mut(&mut self) -> &mut T {
        &mut self.value
    }
}

impl<T: Send + Sync + 'static> bevy_ecs::event::Event for EntityComponentEvent<T> {
    type Trigger<'a> = bevy_ecs::event::EntityComponentsTrigger<'a>;
}

impl<T: Send + Sync + 'static> bevy_ecs::event::EntityEvent for EntityComponentEvent<T> {
    fn event_target(&self) -> bevy_ecs::entity::Entity {
        self.target.backend()
    }
}
