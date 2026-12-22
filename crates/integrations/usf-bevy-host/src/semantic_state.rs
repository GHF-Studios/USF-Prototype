//! Scale-associated Semantic State storage and staged host integration.

use bevy_ecs::prelude::*;
use usf_core::semantic_state::{SemanticState, SemanticStateId};

use crate::{
    DefinitionContext, PhenomenonDomains, PhenomenonIdentity, PhenomenonState, ScaleContext,
    ScaleUpdate, SpatialScale, SpatialScaleTraversal, Universe,
    phenomena::{publish_existing_phenomena, validate_existing_phenomena},
};

#[derive(Component)]
pub(crate) struct SemanticStateIdentity {
    id: SemanticStateId,
    scale: SpatialScale,
}

#[derive(Component)]
pub(crate) struct HostedSemanticState<T, Subject> {
    value: SemanticState<T, Subject>,
}

impl DefinitionContext<'_> {
    /// Register staged evolution over one mutable Phenomenon domain while
    /// reading a second typed domain at the same scale. The read-only domain
    /// remains authoritative in its own hosted Phenomenon components. The
    /// callback only receives shared references, but `Other::clone` must not
    /// share interior-mutable state with the hosted values if that distinction
    /// is required by the content.
    pub fn add_phenomenon_system_with_readonly_phenomena_and_resource_and_semantic_state<
        T,
        Other,
        R,
        S,
        Subject,
    >(
        &mut self,
        phenomenon_scale: SpatialScale,
        semantic_state_id: SemanticStateId,
        semantic_state_scale: SpatialScale,
        mut run: impl FnMut(
            &mut [usf_core::phenomenon::Phenomenon<T>],
            &[usf_core::phenomenon::Phenomenon<Other>],
            &mut R,
            &mut SemanticState<S, Subject>,
        ) + Send
        + Sync
        + 'static,
    ) where
        T: Clone + Send + Sync + 'static,
        Other: Clone + Send + Sync + 'static,
        R: Resource<Mutability = bevy_ecs::component::Mutable> + Clone,
        S: Clone + Send + Sync + 'static,
        Subject: Clone + Send + Sync + 'static,
    {
        assert_ne!(
            std::any::TypeId::of::<T>(),
            std::any::TypeId::of::<Other>(),
            "mutable and read-only Phenomenon state types must be distinct"
        );
        assert!(
            self.0
                .world()
                .get_resource::<PhenomenonDomains<T>>()
                .is_some_and(|domains| domains.scales.contains(&phenomenon_scale)),
            "Mutable Phenomena are not installed at the requested scale"
        );
        assert!(
            self.0
                .world()
                .get_resource::<PhenomenonDomains<Other>>()
                .is_some_and(|domains| domains.scales.contains(&phenomenon_scale)),
            "Read-only Phenomena are not installed at the requested scale"
        );
        assert!(
            self.0.world().contains_resource::<R>(),
            "Install the integration resource before registering evolution"
        );
        assert!(
            self.0.world().iter_entities().any(|entity| {
                entity
                    .get::<SemanticStateIdentity>()
                    .is_some_and(|identity| {
                        identity.id == semantic_state_id && identity.scale == semantic_state_scale
                    })
                    && entity.contains::<HostedSemanticState<S, Subject>>()
            }),
            "Install the target Semantic State before registering evolution"
        );
        self.0.add_systems(
            ScaleUpdate,
            move |context: Res<ScaleContext>,
                  mut instances: Query<(Entity, &PhenomenonIdentity, &mut PhenomenonState<T>)>,
                  readonly: Query<(&PhenomenonIdentity, &PhenomenonState<Other>)>,
                  mut semantic_states: Query<(
                Entity,
                &SemanticStateIdentity,
                &mut HostedSemanticState<S, Subject>,
            )>,
                  mut resource: ResMut<R>| {
                if context.scale != phenomenon_scale {
                    return;
                }
                let Some((_, _, mut hosted_state)) =
                    semantic_states.iter_mut().find(|(_, identity, _)| {
                        identity.id == semantic_state_id && identity.scale == semantic_state_scale
                    })
                else {
                    return;
                };
                let mut values: Vec<_> = instances
                    .iter_mut()
                    .filter(|(_, identity, _)| identity.scale == phenomenon_scale)
                    .map(|(_, identity, state)| {
                        usf_core::phenomenon::Phenomenon::new(identity.id, state.value.clone())
                    })
                    .collect();
                values.sort_by_key(usf_core::phenomenon::Phenomenon::id);
                let mut other_values: Vec<_> = readonly
                    .iter()
                    .filter(|(identity, _)| identity.scale == phenomenon_scale)
                    .map(|(identity, state)| {
                        usf_core::phenomenon::Phenomenon::new(identity.id, state.value.clone())
                    })
                    .collect();
                other_values.sort_by_key(usf_core::phenomenon::Phenomenon::id);
                let mut resource_candidate = (*resource).clone();
                let mut semantic_candidate = hosted_state.value.clone();
                run(
                    &mut values,
                    &other_values,
                    &mut resource_candidate,
                    &mut semantic_candidate,
                );
                assert_eq!(
                    semantic_candidate.id(),
                    &semantic_state_id,
                    "Semantic State identity cannot change during evolution"
                );
                validate_existing_phenomena(&instances, phenomenon_scale, &values);
                publish_existing_phenomena(&mut instances, phenomenon_scale, values);
                *resource = resource_candidate;
                hosted_state.value = semantic_candidate;
            },
        );
    }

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

    /// Stage related Phenomenon, resource, and Semantic State changes and
    /// publish them together after the Phenomenon identity check succeeds.
    /// The simulation system runs at the Phenomenon domain's scale; the
    /// separately supplied scale identifies the Semantic State participant.
    pub fn add_phenomenon_system_with_resource_and_semantic_state<T, R, S, Subject>(
        &mut self,
        phenomenon_scale: SpatialScale,
        semantic_state_id: SemanticStateId,
        semantic_state_scale: SpatialScale,
        mut run: impl FnMut(
            &mut [usf_core::phenomenon::Phenomenon<T>],
            &mut R,
            &mut SemanticState<S, Subject>,
        ) + Send
        + Sync
        + 'static,
    ) where
        T: Clone + Send + Sync + 'static,
        R: Resource<Mutability = bevy_ecs::component::Mutable> + Clone,
        S: Clone + Send + Sync + 'static,
        Subject: Clone + Send + Sync + 'static,
    {
        assert!(
            self.0
                .world()
                .get_resource::<PhenomenonDomains<T>>()
                .is_some_and(|domains| domains.scales.contains(&phenomenon_scale)),
            "Phenomena are not installed at the requested scale"
        );
        assert!(
            self.0.world().contains_resource::<R>(),
            "Install the integration resource before registering evolution"
        );
        assert!(
            self.0.world().iter_entities().any(|entity| {
                entity
                    .get::<SemanticStateIdentity>()
                    .is_some_and(|identity| {
                        identity.id == semantic_state_id && identity.scale == semantic_state_scale
                    })
                    && entity.contains::<HostedSemanticState<S, Subject>>()
            }),
            "Install the target Semantic State before registering evolution"
        );
        self.0.add_systems(
            ScaleUpdate,
            move |context: Res<ScaleContext>,
                  mut instances: Query<(Entity, &PhenomenonIdentity, &mut PhenomenonState<T>)>,
                  mut semantic_states: Query<(
                Entity,
                &SemanticStateIdentity,
                &mut HostedSemanticState<S, Subject>,
            )>,
                  mut resource: ResMut<R>| {
                if context.scale != phenomenon_scale {
                    return;
                }
                let Some((_, _, mut hosted_state)) =
                    semantic_states.iter_mut().find(|(_, identity, _)| {
                        identity.id == semantic_state_id && identity.scale == semantic_state_scale
                    })
                else {
                    return;
                };
                let mut values: Vec<_> = instances
                    .iter_mut()
                    .filter(|(_, identity, _)| identity.scale == phenomenon_scale)
                    .map(|(_, identity, state)| {
                        usf_core::phenomenon::Phenomenon::new(identity.id, state.value.clone())
                    })
                    .collect();
                values.sort_by_key(usf_core::phenomenon::Phenomenon::id);
                let mut resource_candidate = (*resource).clone();
                let mut semantic_candidate = hosted_state.value.clone();
                run(
                    &mut values,
                    &mut resource_candidate,
                    &mut semantic_candidate,
                );
                assert_eq!(
                    semantic_candidate.id(),
                    &semantic_state_id,
                    "Semantic State identity cannot change during evolution"
                );
                validate_existing_phenomena(&instances, phenomenon_scale, &values);
                publish_existing_phenomena(&mut instances, phenomenon_scale, values);
                *resource = resource_candidate;
                hosted_state.value = semantic_candidate;
            },
        );
    }
}

impl Universe {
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
                        .map(|state| &state.value)
                })
                .flatten()
        })
    }

    pub fn replace_semantic_state<T, Subject>(
        &mut self,
        scale: SpatialScale,
        value: SemanticState<T, Subject>,
    ) -> bool
    where
        T: Send + Sync + 'static,
        Subject: Send + Sync + 'static,
    {
        let id = value.id().clone();
        let existing = self.app.world().iter_entities().find_map(|entity| {
            entity
                .get::<SemanticStateIdentity>()
                .is_some_and(|identity| identity.id == id && identity.scale == scale)
                .then_some((
                    entity.id(),
                    entity.contains::<HostedSemanticState<T, Subject>>(),
                ))
        });
        let Some((entity, matching_type)) = existing else {
            return false;
        };
        if !matching_type {
            return false;
        }
        self.app
            .world_mut()
            .entity_mut(entity)
            .insert(HostedSemanticState { value });
        true
    }
}
