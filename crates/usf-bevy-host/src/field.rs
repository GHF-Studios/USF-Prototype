use bevy_ecs::prelude::Component;
use usf_core::field::{FieldId, FieldInstance, FieldRead};

use crate::SpatialScale;

/// A logical Field's scale membership is host state; its ID and sampling
/// representation remain the Core `FieldInstance` contract.
#[derive(Component)]
pub struct FieldIdentity {
    pub(crate) id: FieldId,
    pub(crate) scale: SpatialScale,
}

impl FieldIdentity {
    pub fn id(&self) -> &FieldId {
        &self.id
    }
    pub fn scale(&self) -> SpatialScale {
        self.scale
    }
}

/// Bevy storage for one scale-specific Field representation.
#[derive(Component)]
pub struct HostedField<R: FieldRead + Send + Sync + 'static> {
    pub(crate) instance: FieldInstance<R>,
}

impl<R: FieldRead + Send + Sync + 'static> HostedField<R> {
    pub fn instance(&self) -> &FieldInstance<R> {
        &self.instance
    }
    pub fn instance_mut(&mut self) -> &mut FieldInstance<R> {
        &mut self.instance
    }
    pub fn replace(&mut self, instance: FieldInstance<R>) {
        self.instance = instance;
    }
}
