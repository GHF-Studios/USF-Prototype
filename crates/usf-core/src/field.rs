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
