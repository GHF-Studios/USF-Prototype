use std::{collections::BTreeMap, convert::Infallible};

use bevy_ecs::prelude::Component;
use usf_core::field::{FieldId, FieldInstance, FieldRead};

use crate::SpatialScale;

/// A logical Field's scale membership is host state; its ID and sampling
/// representation remain the Core `FieldInstance` contract.
#[derive(Component)]
pub(crate) struct FieldIdentity {
    pub(crate) id: FieldId,
    pub(crate) scale: SpatialScale,
}

/// Bevy storage for one scale-specific Field representation.
#[derive(Component)]
pub(crate) struct HostedField<R: FieldRead + Send + Sync + 'static> {
    pub(crate) instance: FieldInstance<R>,
}

/// Key contract for the host's ordered, addressable Field storage.
///
/// This is one backend storage choice. Core Fields do not require ordered
/// addresses or this map representation.
pub trait FieldKey {
    type Address: Ord;
    type Value;
}

/// A Field represented as values indexed by ordered addresses.
pub struct Field<K: FieldKey> {
    values: BTreeMap<K::Address, K::Value>,
}

impl<K: FieldKey> Default for Field<K> {
    fn default() -> Self {
        Self {
            values: BTreeMap::new(),
        }
    }
}

impl<K: FieldKey> Field<K> {
    pub fn read(&self, address: &K::Address) -> Option<&K::Value> {
        self.values.get(address)
    }

    pub fn write(&mut self, address: K::Address, value: K::Value) {
        self.values.insert(address, value);
    }
}

impl<K: FieldKey> FieldRead for Field<K>
where
    K::Value: Clone,
{
    type Address = K::Address;
    type Value = K::Value;
    type Error = Infallible;

    fn sample(&self, address: &Self::Address) -> Result<Option<Self::Value>, Self::Error> {
        Ok(self.read(address).cloned())
    }
}
