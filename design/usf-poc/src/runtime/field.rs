use std::{collections::BTreeMap, convert::Infallible};

use usf::field::FieldRead;

/// Key contract for the POC runtime's ordered, addressable Field storage.
///
/// This is one POC storage choice. Core Fields do not require ordered
/// addresses or this map representation.
pub trait FieldKey {
    type Address: Ord;
    type Value;
}

/// A POC Field represented as values indexed by ordered addresses.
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
