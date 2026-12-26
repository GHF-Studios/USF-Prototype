//! Typed Bevy storage for scale-associated Semantic State.

use bevy_ecs::prelude::*;
use usf_core::semantic_state::{SemanticState, SemanticStateId};

use crate::{BevyEcsRuntime, DefinitionContext, SpatialScale, SpatialScaleTraversal};

#[derive(Component)]
pub struct SemanticStateIdentity {
    id: SemanticStateId,
    scale: SpatialScale,
}

impl SemanticStateIdentity {
    pub fn id(&self) -> &SemanticStateId {
        &self.id
    }
    pub fn scale(&self) -> SpatialScale {
        self.scale
    }
}

#[derive(Component)]
pub struct HostedSemanticState<T, Subject> {
    value: SemanticState<T, Subject>,
}

impl<T, Subject> HostedSemanticState<T, Subject> {
    pub fn value(&self) -> &SemanticState<T, Subject> {
        &self.value
    }
    pub fn value_mut(&mut self) -> &mut SemanticState<T, Subject> {
        &mut self.value
    }
    pub fn replace(&mut self, value: SemanticState<T, Subject>) {
        self.value = value;
    }
}

impl DefinitionContext<'_> {
    /// Install one logical Semantic State instance at its authored scale.
    pub fn install_semantic_state<T, Subject>(
        &mut self,
        scale: SpatialScale,
        value: SemanticState<T, Subject>,
    ) where
        T: Send + Sync + 'static,
        Subject: Send + Sync + 'static,
    {
        let scales = &self
            .0
            .world()
            .get_resource::<SpatialScaleTraversal>()
            .expect("Set spatial-scale traversal before installing Semantic State");
        assert!(
            scales.0.contains(&scale),
            "Semantic State scale {scale:?} is outside the configured spatial-scale traversal"
        );
        let id = value.id().clone();
        assert!(
            !self.0.world().iter_entities().any(|entity| {
                entity
                    .get::<SemanticStateIdentity>()
                    .is_some_and(|identity| identity.id == id && identity.scale == scale)
            }),
            "Semantic State identity is already installed at this scale"
        );
        self.0.world_mut().spawn((
            SemanticStateIdentity { id, scale },
            HostedSemanticState { value },
        ));
    }
}

impl BevyEcsRuntime {
    pub fn semantic_state<T, Subject>(
        &self,
        id: &SemanticStateId,
        scale: SpatialScale,
    ) -> Option<&SemanticState<T, Subject>>
    where
        T: Send + Sync + 'static,
        Subject: Send + Sync + 'static,
    {
        self.app.world().iter_entities().find_map(|entity| {
            let identity = entity.get::<SemanticStateIdentity>()?;
            (identity.id == *id && identity.scale == scale)
                .then(|| {
                    entity
                        .get::<HostedSemanticState<T, Subject>>()
                        .map(HostedSemanticState::value)
                })
                .flatten()
        })
    }
}
