use std::collections::BTreeMap;

pub trait FieldKey {
    type Address: Ord;
    type Value;
}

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

#[cfg(test)]
mod tests {
    use super::{Field, FieldKey};
    use std::{cell::Cell, marker::PhantomData, rc::Rc};

    struct IntegerField;

    impl FieldKey for IntegerField {
        type Address = String;
        type Value = i32;
    }

    #[test]
    fn missing_addresses_read_as_none() {
        let field = Field::<IntegerField>::default();

        assert_eq!(field.read(&String::from("missing")), None);
    }

    #[test]
    fn writing_an_address_replaces_its_value() {
        let mut field = Field::<IntegerField>::default();
        let address = String::from("point");

        field.write(address.clone(), 7);
        assert_eq!(field.read(&address), Some(&7));

        field.write(address.clone(), 11);
        assert_eq!(field.read(&address), Some(&11));
    }

    #[test]
    fn ordered_addresses_keep_independent_values_regardless_of_insertion_order() {
        let mut field = Field::<IntegerField>::default();

        field.write(String::from("z"), 30);
        field.write(String::from("a"), 10);
        field.write(String::from("m"), 20);
        field.write(String::from("m"), 21);

        assert_eq!(field.read(&String::from("a")), Some(&10));
        assert_eq!(field.read(&String::from("m")), Some(&21));
        assert_eq!(field.read(&String::from("z")), Some(&30));
        assert_eq!(field.read(&String::from("missing")), None);
    }

    struct UnorderedValue<'a> {
        label: &'a str,
        counter: Rc<Cell<i32>>,
    }

    struct UnorderedField<'a>(PhantomData<&'a Rc<()>>);

    impl<'a> FieldKey for UnorderedField<'a> {
        type Address = Rc<String>;
        type Value = UnorderedValue<'a>;
    }

    #[test]
    fn values_need_neither_ordering_nor_thread_safety_or_static_lifetimes() {
        let label = String::from("borrowed value");
        let counter = Rc::new(Cell::new(4));
        let address = Rc::new(String::from("local point"));
        let mut field = Field::<UnorderedField<'_>>::default();

        field.write(
            Rc::clone(&address),
            UnorderedValue {
                label: &label,
                counter: Rc::clone(&counter),
            },
        );
        counter.set(9);

        let value = field.read(&address).expect("value was written");
        assert_eq!(value.label, "borrowed value");
        assert_eq!(value.counter.get(), 9);
    }
}
