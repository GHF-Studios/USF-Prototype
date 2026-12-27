use core::marker::PhantomData;

use crate::ComponentType;
use usf_core::PhenomenonId;

/// Content marker for a kind of Phenomenon.
///
/// The marker identifies the semantic kind. Position, velocity, extent,
/// density, and other properties remain independent component payloads.
pub trait PhenomenonKind: Send + Sync + 'static {}

/// One ECS realization of a logical Phenomenon.
///
/// `PhenomenonId` is the content identity; the entity carrying this component
/// is only a world-local realization. Multiple entities can carry the same ID
/// when content represents the same logical Phenomenon in multiple ways.
pub struct Phenomenon<K: PhenomenonKind> {
    id: PhenomenonId,
    kind: PhantomData<fn() -> K>,
}

impl<K: PhenomenonKind> Phenomenon<K> {
    pub const fn new(id: PhenomenonId) -> Self {
        Self {
            id,
            kind: PhantomData,
        }
    }

    pub const fn id(&self) -> PhenomenonId {
        self.id
    }
}

impl<K: PhenomenonKind> ComponentType for Phenomenon<K> {}
