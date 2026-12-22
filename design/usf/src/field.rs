use std::{collections::BTreeMap, convert::Infallible};

/// Identity of one logical Field, independent of how it is represented.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FieldId(String);

impl FieldId {
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A logical Field identity paired with one content-owned sampling
/// representation. Replacing the representation preserves the Field identity.
pub struct FieldInstance<R> {
    id: FieldId,
    representation: R,
}

impl<R> FieldInstance<R> {
    pub const fn new(id: FieldId, representation: R) -> Self {
        Self { id, representation }
    }

    pub fn id(&self) -> &FieldId {
        &self.id
    }

    pub const fn representation(&self) -> &R {
        &self.representation
    }

    pub fn representation_mut(&mut self) -> &mut R {
        &mut self.representation
    }

    pub fn replace_representation<T>(self, representation: T) -> FieldInstance<T> {
        FieldInstance {
            id: self.id,
            representation,
        }
    }
}

/// Read a stored or computed Field without prescribing its representation.
///
/// `Ok(Some(value))` means the address has a value, including when that value
/// is numeric zero. `Ok(None)` means no value exists at the address. `Err`
/// means the implementation could not provide a sample, such as because the
/// request is invalid or the Field is unavailable. The error type belongs to
/// the implementation and may distinguish those failure reasons. Address and
/// value requirements also belong to the concrete implementation.
pub trait FieldRead {
    type Address;
    type Value;
    type Error;

    fn sample(&self, address: &Self::Address) -> Result<Option<Self::Value>, Self::Error>;
}

impl<R: FieldRead> FieldRead for FieldInstance<R> {
    type Address = R::Address;
    type Value = R::Value;
    type Error = R::Error;

    fn sample(&self, address: &Self::Address) -> Result<Option<Self::Value>, Self::Error> {
        self.representation.sample(address)
    }
}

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

#[cfg(test)]
mod tests {
    use super::{Field, FieldKey};
    use crate::FieldRead;
    use std::{cell::Cell, marker::PhantomData, rc::Rc};

    // Floating addresses deliberately have no Ord implementation, and neither
    // addresses nor values need Clone for a computed Field.
    struct Position(f64);
    #[derive(Debug, PartialEq)]
    struct Sample(f64);
    #[derive(Debug, PartialEq)]
    enum SampleError {
        NonFinite,
    }
    struct LinearField;

    impl FieldRead for LinearField {
        type Address = Position;
        type Value = Sample;
        type Error = SampleError;

        fn sample(&self, address: &Position) -> Result<Option<Sample>, SampleError> {
            if !address.0.is_finite() {
                Err(SampleError::NonFinite)
            } else if address.0 < 0.0 {
                Ok(None)
            } else {
                Ok(Some(Sample(2.0 * address.0 + 1.0)))
            }
        }
    }

    fn double_sample<F>(field: &F, position: &Position) -> Result<Option<f64>, F::Error>
    where
        F: FieldRead<Address = Position, Value = Sample>,
    {
        field
            .sample(position)
            .map(|value| value.map(|sample| sample.0 * 2.0))
    }

    #[test]
    fn typed_kernel_consumes_computed_field_without_map_or_ordered_addresses() {
        assert_eq!(double_sample(&LinearField, &Position(3.0)), Ok(Some(14.0)));
    }

    #[test]
    fn missing_samples_and_failed_samples_remain_distinct() {
        assert_eq!(double_sample(&LinearField, &Position(-1.0)), Ok(None));
        assert_eq!(
            double_sample(&LinearField, &Position(f64::NAN)),
            Err(SampleError::NonFinite)
        );
    }

    #[test]
    fn field_identity_is_separate_from_sampling_representation() {
        use super::{FieldId, FieldInstance};

        struct OffsetField;
        impl FieldRead for OffsetField {
            type Address = Position;
            type Value = Sample;
            type Error = SampleError;

            fn sample(&self, address: &Position) -> Result<Option<Sample>, SampleError> {
                if !address.0.is_finite() {
                    Err(SampleError::NonFinite)
                } else {
                    Ok(Some(Sample(address.0 + 10.0)))
                }
            }
        }

        let first = FieldInstance::new(FieldId::new("mass-a"), LinearField);
        let second = FieldInstance::new(FieldId::new("mass-b"), LinearField);
        assert_ne!(first.id().as_str(), second.id().as_str());
        assert_eq!(first.sample(&Position(2.0)), Ok(Some(Sample(5.0))));

        let replacement = first.replace_representation(OffsetField);
        assert_eq!(replacement.id().as_str(), "mass-a");
        assert_eq!(replacement.sample(&Position(2.0)), Ok(Some(Sample(12.0))));
        assert_eq!(second.sample(&Position(2.0)), Ok(Some(Sample(5.0))));
    }

    struct IntegerField;

    impl FieldKey for IntegerField {
        type Address = String;
        type Value = i32;
    }

    #[test]
    fn map_sampling_clones_values_and_preserves_missing_addresses() {
        struct TextField;
        impl FieldKey for TextField {
            type Address = String;
            type Value = String;
        }

        fn sample_text<
            F: FieldRead<Address = String, Value = String, Error = std::convert::Infallible>,
        >(
            field: &F,
            address: &String,
        ) -> Result<Option<String>, std::convert::Infallible> {
            field.sample(address)
        }

        let mut field = Field::<TextField>::default();
        let address = String::from("point");
        field.write(address.clone(), String::from("original"));
        let mut sample = sample_text(&field, &address).unwrap().unwrap();
        sample.push_str(" changed");
        assert_eq!(sample, "original changed");
        assert_eq!(sample_text(&field, &String::from("missing")), Ok(None));
        assert_eq!(field.read(&address).map(String::as_str), Some("original"));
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
