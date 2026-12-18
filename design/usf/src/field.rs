use std::collections::BTreeMap;
use crate::domain::Domain;

pub struct Field<T, D: Domain> {
    values: BTreeMap<D::Address, T>,
}

impl<T, D: Domain> Default for Field<T, D> {
    fn default() -> Self {
        Self { values: BTreeMap::new() }
    }
}

impl<T, D: Domain> Field<T, D>
where
    D::Address: Ord,
{
    pub fn read(&self, address: D::Address) -> Option<&T> {
        self.values.get(&address)
    }

    pub fn write(&mut self, address: D::Address, value: T) {
        self.values.insert(address, value);
    }
}
