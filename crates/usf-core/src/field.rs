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

/// A logical Field identity paired with one content-owned procedural
/// representation. Replacing the representation preserves the Field identity.
pub struct FieldInstance<R: Field> {
    id: FieldId,
    representation: R,
}

impl<R: Field> FieldInstance<R> {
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

    pub fn replace_representation<T: Field>(self, representation: T) -> FieldInstance<T> {
        FieldInstance {
            id: self.id,
            representation,
        }
    }
}

/// The primary contract for a Field's authored backing procedures.
///
/// A procedure is a content-defined value that participates in the Field's
/// meaning. It may be data describing an analytical function, a stateful
/// influence, a stored region, or another domain-specific unit. Core does not
/// prescribe how procedures are evaluated, combined, indexed, or stored.
///
/// Sampling is a separate optional capability: a Field can expose procedures
/// without implementing [`FieldRead`].
pub trait Field {
    type Procedure;

    fn procedures(&self) -> impl Iterator<Item = &Self::Procedure>;
}

/// Optionally sample a Field at one address without prescribing its
/// representation.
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

impl<R: Field> Field for FieldInstance<R> {
    type Procedure = R::Procedure;

    fn procedures(&self) -> impl Iterator<Item = &Self::Procedure> {
        self.representation.procedures()
    }
}

impl<R: Field + FieldRead> FieldRead for FieldInstance<R> {
    type Address = R::Address;
    type Value = R::Value;
    type Error = R::Error;

    fn sample(&self, address: &Self::Address) -> Result<Option<Self::Value>, Self::Error> {
        self.representation.sample(address)
    }
}
