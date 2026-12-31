//! POC-owned model contracts; authored files supply values, never ECS machinery.
use usf_core::{LocalPosition, PhenomenonId, RealizationId, Scale, ScalePathAddress};
use usf_ecs::{Component, Entity};

use crate::geometry::GeometryDefinition;

#[derive(Clone, Debug)]
pub struct PhenomenonDefinition {
    pub id: PhenomenonId,
    pub name: String,
    pub geometry: GeometryDefinition,
}

/// One scale-local realization. The logical identity is shared across scales;
/// the carrier entity and address are engine state, never content identity.
#[derive(Component, Clone, Debug)]
pub struct PhenomenonModel {
    pub phenomenon: PhenomenonId,
    pub realization: RealizationId,
    pub scale: Scale,
    pub address: ScalePathAddress,
    pub anchor: LocalPosition,
    pub parent: Option<Entity>,
}
