use usf_ecs::__private::{
    IntoComponentLifecycleRegistration, IntoEntityComponentObserverRegistration,
    IntoEntityObserverRegistration, IntoObserverRegistration,
};
use usf_ecs::{Commands, Entity, ObserverId};

use crate::{App, SubApp};

macro_rules! component_lifecycle_observer_methods {
    ($name:ident, $with_id:ident, $world_name:ident, $pattern:ident, $description:literal) => {
        #[doc = $description]
        pub fn $name<T, Store, Marker, Handler>(&mut self, observer: Handler) -> &mut Self
        where
            T: usf_ecs::ComponentType,
            Store: usf_ecs::Storage,
            Handler:
                IntoComponentLifecycleRegistration<usf_ecs::$pattern<T, Store>, Marker> + 'static,
        {
            self.$with_id::<T, Store, Marker, Handler>(observer);
            self
        }

        #[doc = "Register this lifecycle observer and return its identity."]
        pub fn $with_id<T, Store, Marker, Handler>(&mut self, observer: Handler) -> ObserverId
        where
            T: usf_ecs::ComponentType,
            Store: usf_ecs::Storage,
            Handler:
                IntoComponentLifecycleRegistration<usf_ecs::$pattern<T, Store>, Marker> + 'static,
        {
            self.world_mut()
                .$world_name::<T, Store, Marker, Handler>(observer)
        }
    };
}

macro_rules! components_lifecycle_observer_methods {
    ($name:ident, $with_id:ident, $world_name:ident, $pattern:ident, $description:literal) => {
        #[doc = $description]
        pub fn $name<B, Marker, Handler>(&mut self, observer: Handler) -> &mut Self
        where
            B: usf_ecs::Bundle + 'static,
            Handler: IntoComponentLifecycleRegistration<usf_ecs::$pattern<B>, Marker> + 'static,
        {
            self.$with_id::<B, Marker, Handler>(observer);
            self
        }

        #[doc = "Register this bundle lifecycle observer and return its identity."]
        pub fn $with_id<B, Marker, Handler>(&mut self, observer: Handler) -> ObserverId
        where
            B: usf_ecs::Bundle + 'static,
            Handler: IntoComponentLifecycleRegistration<usf_ecs::$pattern<B>, Marker> + 'static,
        {
            self.world_mut().$world_name::<B, Marker, Handler>(observer)
        }
    };
}

macro_rules! conditioned_component_lifecycle_observer_method {
    ($app:ty) => {
        impl $app {
            /// Register a component lifecycle observer with read-only world
            /// conditions. Chain `.run_if(...)` calls before registration.
            pub fn add_component_lifecycle_observer_with_condition<P, Marker, S>(
                &mut self,
                observer: usf_ecs::ComponentLifecycleObserverWithCondition<P, Marker, S>,
            ) -> ObserverId
            where
                P: usf_ecs::ComponentLifecyclePattern,
                S: usf_ecs::IntoComponentLifecycleObserver<P, Marker>,
                usf_ecs::ComponentLifecycleObserverWithCondition<P, Marker, S>:
                    usf_ecs::__private::IntoConditionedComponentLifecycleRegistration<P>,
            {
                self.world_mut()
                    .add_component_lifecycle_observer_with_condition(observer)
            }
        }
    };
}

impl App {
    component_lifecycle_observer_methods!(
        add_component_added_observer,
        add_component_added_observer_with_id,
        add_component_added_observer,
        ComponentAdded,
        "Observe the first addition of a component to an entity."
    );
    component_lifecycle_observer_methods!(
        add_component_inserted_observer,
        add_component_inserted_observer_with_id,
        add_component_inserted_observer,
        ComponentInserted,
        "Observe every insertion of a component, including replacement."
    );
    component_lifecycle_observer_methods!(
        add_component_discarded_observer,
        add_component_discarded_observer_with_id,
        add_component_discarded_observer,
        ComponentDiscarded,
        "Observe when a component is discarded, including replacement."
    );
    component_lifecycle_observer_methods!(
        add_component_removed_observer,
        add_component_removed_observer_with_id,
        add_component_removed_observer,
        ComponentRemoved,
        "Observe when a component is removed from an entity."
    );
    component_lifecycle_observer_methods!(
        add_component_despawned_observer,
        add_component_despawned_observer_with_id,
        add_component_despawned_observer,
        ComponentDespawned,
        "Observe when an entity carrying a component is despawned."
    );
    components_lifecycle_observer_methods!(
        add_components_added_observer,
        add_components_added_observer_with_id,
        add_components_added_observer,
        ComponentsAdded,
        "Observe addition of any component represented by a bundle (OR matching)."
    );
    components_lifecycle_observer_methods!(
        add_components_inserted_observer,
        add_components_inserted_observer_with_id,
        add_components_inserted_observer,
        ComponentsInserted,
        "Observe insertion of any component represented by a bundle, including replacement (OR matching)."
    );
    components_lifecycle_observer_methods!(
        add_components_discarded_observer,
        add_components_discarded_observer_with_id,
        add_components_discarded_observer,
        ComponentsDiscarded,
        "Observe discard of any existing component represented by a bundle, including replacement (OR matching)."
    );
    components_lifecycle_observer_methods!(
        add_components_removed_observer,
        add_components_removed_observer_with_id,
        add_components_removed_observer,
        ComponentsRemoved,
        "Observe removal of any component represented by a bundle (OR matching)."
    );
    components_lifecycle_observer_methods!(
        add_components_despawned_observer,
        add_components_despawned_observer_with_id,
        add_components_despawned_observer,
        ComponentsDespawned,
        "Observe despawn of an entity carrying any component represented by a bundle (OR matching)."
    );

    /// Register a system for globally triggered event payloads of type `T`.
    /// The system takes `usf_ecs::On<T>` first, then any supported USF system
    /// parameters.
    pub fn add_observer_system<T, Marker, S>(&mut self, observer: S) -> &mut Self
    where
        T: Send + Sync + 'static,
        S: IntoObserverRegistration<T, Marker> + 'static,
    {
        self.add_observer_system_with_id(observer);
        self
    }

    /// Register a global observer system and return its identity for removal.
    pub fn add_observer_system_with_id<T, Marker, S>(&mut self, observer: S) -> ObserverId
    where
        T: Send + Sync + 'static,
        S: IntoObserverRegistration<T, Marker> + 'static,
    {
        self.world_mut().add_observer_system(observer)
    }

    /// Register a system for entity-targeted event payloads of type `T`.
    /// The system takes `usf_ecs::OnEntity<T>` first, then any supported USF
    /// system parameters.
    pub fn add_entity_observer_system<T, Marker, S>(&mut self, observer: S) -> &mut Self
    where
        T: Send + Sync + 'static,
        S: IntoEntityObserverRegistration<T, Marker> + 'static,
    {
        self.add_entity_observer_system_with_id(observer);
        self
    }

    /// Register an entity-event observer system and return its identity for
    /// removal.
    pub fn add_entity_observer_system_with_id<T, Marker, S>(&mut self, observer: S) -> ObserverId
    where
        T: Send + Sync + 'static,
        S: IntoEntityObserverRegistration<T, Marker> + 'static,
    {
        self.world_mut().add_entity_observer_system(observer)
    }

    /// Register a component-tagged entity-event observer system.
    pub fn add_entity_component_observer_system<T, B, Marker, S>(
        &mut self,
        observer: S,
    ) -> &mut Self
    where
        T: Send + Sync + 'static,
        B: usf_ecs::Bundle + 'static,
        S: IntoEntityComponentObserverRegistration<T, B, Marker> + 'static,
    {
        self.add_entity_component_observer_system_with_id(observer);
        self
    }

    /// Register the observer and return its identity for removal.
    pub fn add_entity_component_observer_system_with_id<T, B, Marker, S>(
        &mut self,
        observer: S,
    ) -> ObserverId
    where
        T: Send + Sync + 'static,
        B: usf_ecs::Bundle + 'static,
        S: IntoEntityComponentObserverRegistration<T, B, Marker> + 'static,
    {
        self.world_mut()
            .add_entity_component_observer_system(observer)
    }

    /// Register a callback for a globally triggered event payload.
    pub fn add_observer<T, F>(&mut self, observer: F) -> &mut Self
    where
        T: Send + Sync + 'static,
        F: FnMut(&mut T, Commands<'_, '_>) + Send + Sync + 'static,
    {
        self.add_observer_with_id(observer);
        self
    }

    /// Register a callback for a global event only when its payload matches a
    /// content-authored predicate.
    pub fn add_observer_if<T, F, C>(&mut self, condition: C, observer: F) -> &mut Self
    where
        T: Send + Sync + 'static,
        F: FnMut(&mut T, Commands<'_, '_>) + Send + Sync + 'static,
        C: FnMut(&T) -> bool + Send + Sync + 'static,
    {
        self.add_observer_if_with_id(condition, observer);
        self
    }

    /// Register a global observer and return its identity for later removal.
    pub fn add_observer_with_id<T, F>(&mut self, observer: F) -> ObserverId
    where
        T: Send + Sync + 'static,
        F: FnMut(&mut T, Commands<'_, '_>) + Send + Sync + 'static,
    {
        self.world_mut().add_observer(observer)
    }

    /// Register a global observer with a payload predicate and return its
    /// identity for later removal.
    pub fn add_observer_if_with_id<T, F, C>(&mut self, condition: C, observer: F) -> ObserverId
    where
        T: Send + Sync + 'static,
        F: FnMut(&mut T, Commands<'_, '_>) + Send + Sync + 'static,
        C: FnMut(&T) -> bool + Send + Sync + 'static,
    {
        self.world_mut().add_observer_if(condition, observer)
    }

    /// Register a callback for an event targeted at a USF entity.
    pub fn add_entity_observer<T, F>(&mut self, observer: F) -> &mut Self
    where
        T: Send + Sync + 'static,
        F: FnMut(usf_ecs::Entity, &mut T, Commands<'_, '_>) + Send + Sync + 'static,
    {
        self.add_entity_observer_with_id(observer);
        self
    }

    /// Register a callback for a targeted event only when its target and
    /// payload match a content-authored predicate.
    pub fn add_entity_observer_if<T, F, C>(&mut self, condition: C, observer: F) -> &mut Self
    where
        T: Send + Sync + 'static,
        F: FnMut(Entity, &mut T, Commands<'_, '_>) + Send + Sync + 'static,
        C: FnMut(Entity, &T) -> bool + Send + Sync + 'static,
    {
        self.add_entity_observer_if_with_id(condition, observer);
        self
    }

    /// Register a targeted observer and return its identity for later removal.
    pub fn add_entity_observer_with_id<T, F>(&mut self, observer: F) -> ObserverId
    where
        T: Send + Sync + 'static,
        F: FnMut(Entity, &mut T, Commands<'_, '_>) + Send + Sync + 'static,
    {
        self.world_mut().add_entity_observer(observer)
    }

    /// Register a targeted observer with a target and payload predicate and
    /// return its identity for later removal.
    pub fn add_entity_observer_if_with_id<T, F, C>(
        &mut self,
        condition: C,
        observer: F,
    ) -> ObserverId
    where
        T: Send + Sync + 'static,
        F: FnMut(Entity, &mut T, Commands<'_, '_>) + Send + Sync + 'static,
        C: FnMut(Entity, &T) -> bool + Send + Sync + 'static,
    {
        self.world_mut().add_entity_observer_if(condition, observer)
    }

    /// Remove an observer from this app's world. Returns false if its entity
    /// has already been removed.
    pub fn remove_observer(&mut self, observer: ObserverId) -> bool {
        self.world_mut().remove_observer(observer)
    }
}

conditioned_component_lifecycle_observer_method!(App);

impl SubApp {
    component_lifecycle_observer_methods!(
        add_component_added_observer,
        add_component_added_observer_with_id,
        add_component_added_observer,
        ComponentAdded,
        "Observe the first addition of a component to an entity."
    );
    component_lifecycle_observer_methods!(
        add_component_inserted_observer,
        add_component_inserted_observer_with_id,
        add_component_inserted_observer,
        ComponentInserted,
        "Observe every insertion of a component, including replacement."
    );
    component_lifecycle_observer_methods!(
        add_component_discarded_observer,
        add_component_discarded_observer_with_id,
        add_component_discarded_observer,
        ComponentDiscarded,
        "Observe when a component is discarded, including replacement."
    );
    component_lifecycle_observer_methods!(
        add_component_removed_observer,
        add_component_removed_observer_with_id,
        add_component_removed_observer,
        ComponentRemoved,
        "Observe when a component is removed from an entity."
    );
    component_lifecycle_observer_methods!(
        add_component_despawned_observer,
        add_component_despawned_observer_with_id,
        add_component_despawned_observer,
        ComponentDespawned,
        "Observe when an entity carrying a component is despawned."
    );
    components_lifecycle_observer_methods!(
        add_components_added_observer,
        add_components_added_observer_with_id,
        add_components_added_observer,
        ComponentsAdded,
        "Observe addition of any component represented by a bundle (OR matching)."
    );
    components_lifecycle_observer_methods!(
        add_components_inserted_observer,
        add_components_inserted_observer_with_id,
        add_components_inserted_observer,
        ComponentsInserted,
        "Observe insertion of any component represented by a bundle, including replacement (OR matching)."
    );
    components_lifecycle_observer_methods!(
        add_components_discarded_observer,
        add_components_discarded_observer_with_id,
        add_components_discarded_observer,
        ComponentsDiscarded,
        "Observe discard of any existing component represented by a bundle, including replacement (OR matching)."
    );
    components_lifecycle_observer_methods!(
        add_components_removed_observer,
        add_components_removed_observer_with_id,
        add_components_removed_observer,
        ComponentsRemoved,
        "Observe removal of any component represented by a bundle (OR matching)."
    );
    components_lifecycle_observer_methods!(
        add_components_despawned_observer,
        add_components_despawned_observer_with_id,
        add_components_despawned_observer,
        ComponentsDespawned,
        "Observe despawn of an entity carrying any component represented by a bundle (OR matching)."
    );

    /// Register a system for globally triggered event payloads of type `T`.
    /// The system takes `usf_ecs::On<T>` first, then any supported USF system
    /// parameters.
    pub fn add_observer_system<T, Marker, S>(&mut self, observer: S) -> &mut Self
    where
        T: Send + Sync + 'static,
        S: IntoObserverRegistration<T, Marker> + 'static,
    {
        self.add_observer_system_with_id(observer);
        self
    }

    /// Register a global observer system and return its identity for removal.
    pub fn add_observer_system_with_id<T, Marker, S>(&mut self, observer: S) -> ObserverId
    where
        T: Send + Sync + 'static,
        S: IntoObserverRegistration<T, Marker> + 'static,
    {
        self.world_mut().add_observer_system(observer)
    }

    /// Register a system for entity-targeted event payloads of type `T`.
    /// The system takes `usf_ecs::OnEntity<T>` first, then any supported USF
    /// system parameters.
    pub fn add_entity_observer_system<T, Marker, S>(&mut self, observer: S) -> &mut Self
    where
        T: Send + Sync + 'static,
        S: IntoEntityObserverRegistration<T, Marker> + 'static,
    {
        self.add_entity_observer_system_with_id(observer);
        self
    }

    /// Register an entity-event observer system and return its identity for
    /// removal.
    pub fn add_entity_observer_system_with_id<T, Marker, S>(&mut self, observer: S) -> ObserverId
    where
        T: Send + Sync + 'static,
        S: IntoEntityObserverRegistration<T, Marker> + 'static,
    {
        self.world_mut().add_entity_observer_system(observer)
    }

    /// Register a component-tagged entity-event observer system.
    pub fn add_entity_component_observer_system<T, B, Marker, S>(
        &mut self,
        observer: S,
    ) -> &mut Self
    where
        T: Send + Sync + 'static,
        B: usf_ecs::Bundle + 'static,
        S: IntoEntityComponentObserverRegistration<T, B, Marker> + 'static,
    {
        self.add_entity_component_observer_system_with_id(observer);
        self
    }

    /// Register the observer and return its identity for removal.
    pub fn add_entity_component_observer_system_with_id<T, B, Marker, S>(
        &mut self,
        observer: S,
    ) -> ObserverId
    where
        T: Send + Sync + 'static,
        B: usf_ecs::Bundle + 'static,
        S: IntoEntityComponentObserverRegistration<T, B, Marker> + 'static,
    {
        self.world_mut()
            .add_entity_component_observer_system(observer)
    }

    /// Register a callback for a globally triggered event payload.
    pub fn add_observer<T, F>(&mut self, observer: F) -> &mut Self
    where
        T: Send + Sync + 'static,
        F: FnMut(&mut T, Commands<'_, '_>) + Send + Sync + 'static,
    {
        self.add_observer_with_id(observer);
        self
    }

    /// Register a callback for a global event only when its payload matches a
    /// content-authored predicate.
    pub fn add_observer_if<T, F, C>(&mut self, condition: C, observer: F) -> &mut Self
    where
        T: Send + Sync + 'static,
        F: FnMut(&mut T, Commands<'_, '_>) + Send + Sync + 'static,
        C: FnMut(&T) -> bool + Send + Sync + 'static,
    {
        self.add_observer_if_with_id(condition, observer);
        self
    }

    /// Register a global observer and return its identity for later removal.
    pub fn add_observer_with_id<T, F>(&mut self, observer: F) -> ObserverId
    where
        T: Send + Sync + 'static,
        F: FnMut(&mut T, Commands<'_, '_>) + Send + Sync + 'static,
    {
        self.world_mut().add_observer(observer)
    }

    /// Register a global observer with a payload predicate and return its
    /// identity for later removal.
    pub fn add_observer_if_with_id<T, F, C>(&mut self, condition: C, observer: F) -> ObserverId
    where
        T: Send + Sync + 'static,
        F: FnMut(&mut T, Commands<'_, '_>) + Send + Sync + 'static,
        C: FnMut(&T) -> bool + Send + Sync + 'static,
    {
        self.world_mut().add_observer_if(condition, observer)
    }

    /// Register a callback for an event targeted at a USF entity.
    pub fn add_entity_observer<T, F>(&mut self, observer: F) -> &mut Self
    where
        T: Send + Sync + 'static,
        F: FnMut(Entity, &mut T, Commands<'_, '_>) + Send + Sync + 'static,
    {
        self.add_entity_observer_with_id(observer);
        self
    }

    /// Register a callback for a targeted event only when its target and
    /// payload match a content-authored predicate.
    pub fn add_entity_observer_if<T, F, C>(&mut self, condition: C, observer: F) -> &mut Self
    where
        T: Send + Sync + 'static,
        F: FnMut(Entity, &mut T, Commands<'_, '_>) + Send + Sync + 'static,
        C: FnMut(Entity, &T) -> bool + Send + Sync + 'static,
    {
        self.add_entity_observer_if_with_id(condition, observer);
        self
    }

    /// Register a targeted observer and return its identity for later removal.
    pub fn add_entity_observer_with_id<T, F>(&mut self, observer: F) -> ObserverId
    where
        T: Send + Sync + 'static,
        F: FnMut(Entity, &mut T, Commands<'_, '_>) + Send + Sync + 'static,
    {
        self.world_mut().add_entity_observer(observer)
    }

    /// Register a targeted observer with a target and payload predicate and
    /// return its identity for later removal.
    pub fn add_entity_observer_if_with_id<T, F, C>(
        &mut self,
        condition: C,
        observer: F,
    ) -> ObserverId
    where
        T: Send + Sync + 'static,
        F: FnMut(Entity, &mut T, Commands<'_, '_>) + Send + Sync + 'static,
        C: FnMut(Entity, &T) -> bool + Send + Sync + 'static,
    {
        self.world_mut().add_entity_observer_if(condition, observer)
    }

    /// Remove an observer from this sub-app's world. Returns false if its
    /// entity has already been removed.
    pub fn remove_observer(&mut self, observer: ObserverId) -> bool {
        self.world_mut().remove_observer(observer)
    }
}

conditioned_component_lifecycle_observer_method!(SubApp);
