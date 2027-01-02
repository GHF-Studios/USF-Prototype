//! POC-owned model contracts; authored files supply values, never ECS machinery.
use usf_core::{LocalPosition, PhenomenonId, RealizationId, Scale, ScalePathAddress};
use usf_ecs::{Component, Entity};

use crate::geometry::GeometryDefinition;

#[derive(Clone, Debug)]
pub struct PhenomenonDefinition {
    pub id: PhenomenonId,
    pub name: String,
    /// Scale-local model content attached to this logical Phenomenon.
    pub model: PhenomenonModelDefinition,
}

/// Authored model data for one Phenomenon. A model describes how the
/// Phenomenon is represented; `PhenomenonModel` below is one runtime
/// realization of that model at a particular scale and address.
#[derive(Clone, Debug)]
pub struct PhenomenonModelDefinition {
    pub geometry: GeometryDefinition,
}

/// Logical runtime Phenomenon. Scale-local model entities refer back to this
/// entity rather than copying the Phenomenon's identity into each model.
#[derive(Component, Clone, Debug)]
pub struct Phenomenon {
    pub id: PhenomenonId,
    pub name: String,
}

/// One scale-local realization. The logical identity is shared across scales;
/// the carrier entity and address are engine state, never content identity.
#[derive(Component, Clone, Debug)]
pub struct PhenomenonModel {
    pub owner: Entity,
    pub realization: RealizationId,
    pub scale: Scale,
    pub address: ScalePathAddress,
    pub anchor: LocalPosition,
    pub parent: Option<Entity>,
}
