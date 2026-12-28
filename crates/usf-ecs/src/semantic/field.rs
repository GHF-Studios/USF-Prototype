use crate::ComponentType;
use usf_core::{Field, FieldInstance, FieldRead};

/// A storage payload for one logical Field and one chosen representation.
///
/// Stores a logical Field and its typed backing procedures in the ECS. Sample
/// access is available only when the representation also implements
/// `FieldRead`.
pub struct FieldRepresentation<R: Field>(FieldInstance<R>);

impl<R: Field> FieldRepresentation<R> {
    pub const fn new(instance: FieldInstance<R>) -> Self {
        Self(instance)
    }

    pub fn id(&self) -> &usf_core::FieldId {
        self.0.id()
    }

    pub const fn representation(&self) -> &R {
        self.0.representation()
    }

    pub fn representation_mut(&mut self) -> &mut R {
        self.0.representation_mut()
    }

    pub fn into_instance(self) -> FieldInstance<R> {
        self.0
    }
}

impl<R> ComponentType for FieldRepresentation<R> where R: Field + Send + Sync + 'static {}

impl<R: Field> Field for FieldRepresentation<R> {
    type Procedure = R::Procedure;

    fn procedures(&self) -> impl Iterator<Item = &Self::Procedure> {
        self.0.procedures()
    }
}

impl<R: Field + FieldRead> FieldRead for FieldRepresentation<R> {
    type Address = R::Address;
    type Value = R::Value;
    type Error = R::Error;

    fn sample(&self, address: &Self::Address) -> Result<Option<Self::Value>, Self::Error> {
        self.0.sample(address)
    }
}
