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

/// A logical Field identity paired with one content-owned Field representation.
/// Replacing the representation preserves the Field identity.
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

    /// Replace the concrete representation while carrying forward the logical
    /// Field identity. This is only an identity-preserving move: it does not
    /// check that the new representation has compatible address/value types,
    /// procedures, or semantics. The caller must establish that compatibility
    /// as part of the content-defined transition.
    pub fn replace_representation<T: Field>(self, representation: T) -> FieldInstance<T> {
        FieldInstance {
            id: self.id,
            representation,
        }
    }
}

/// The backend-neutral contract for accessing one Field.
///
/// Every Field supports both address sampling and access to its typed backing
/// procedures. These operations are peers: Core does not prescribe that a
/// consumer use one instead of the other, nor how the procedures are evaluated,
/// combined, indexed, or stored.
///
/// `Ok(Some(value))` means the address has a value, including when that value
/// is numeric zero. `Ok(None)` means no value exists at the address. `Err`
/// means the implementation could not provide a sample, such as because the
/// request is invalid or the Field is unavailable. The error type belongs to
/// the implementation and may distinguish those failure reasons. Address and
/// value requirements also belong to the concrete implementation. Sampling
/// and procedure access are two access paths on one Field implementation. The
/// content defines how their results correspond, including any approximation
/// or update timing; Core does not require samples to be computed from the
/// exposed procedures.
pub trait Field {
    type Address;
    type Value;
    type Error;
    /// Content-owned representation of the Field's backing procedures. This
    /// may be a finite collection, a compositional expression, or another
    /// typed procedural structure; Core does not require enumeration.
    type Procedures;

    fn sample(&self, address: &Self::Address) -> Result<Option<Self::Value>, Self::Error>;

    fn procedures(&self) -> &Self::Procedures;
}

impl<R: Field> Field for FieldInstance<R> {
    type Address = R::Address;
    type Value = R::Value;
    type Error = R::Error;
    type Procedures = R::Procedures;

    fn sample(&self, address: &Self::Address) -> Result<Option<Self::Value>, Self::Error> {
        self.representation.sample(address)
    }

    fn procedures(&self) -> &Self::Procedures {
        self.representation.procedures()
    }
}
