use bevy_ecs::prelude::Resource;
use std::{collections::BTreeMap, marker::PhantomData};
use crate::domain::Domain;

pub trait FieldKey: Send + Sync + 'static {
    type Value: Send + Sync + 'static;
    type Domain: Domain;
}

pub struct FieldHandle<K: FieldKey>(PhantomData<K>);

impl<K: FieldKey> FieldHandle<K> {
    pub(crate) fn new() -> Self {
        Self(PhantomData)
    }
}

#[derive(Resource)]
pub struct Field<K: FieldKey> {
    values: BTreeMap<<K::Domain as Domain>::Address, K::Value>,
}

impl<K: FieldKey> Default for Field<K> {
    fn default() -> Self {
        Self { values: BTreeMap::new() }
    }
}

impl<K: FieldKey> Field<K> {
    pub fn read(&self, address: <K::Domain as Domain>::Address) -> Option<&K::Value> {
        self.values.get(&address)
    }

    pub fn write(&mut self, address: <K::Domain as Domain>::Address, value: K::Value) {
        self.values.insert(address, value);
    }
}
