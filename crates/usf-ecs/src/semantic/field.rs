use crate::ComponentType;
use usf_core::{Field, FieldInstance};

/// A storage payload for one logical Field and one chosen representation.
///
/// Stores the Field's typed backing procedures and forwards address sampling
/// through the same Core Field contract.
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
    type Address = R::Address;
    type Value = R::Value;
    type Error = R::Error;
    type Procedure = R::Procedure;

    fn sample(&self, address: &Self::Address) -> Result<Option<Self::Value>, Self::Error> {
        self.0.sample(address)
    }

    fn procedures(&self) -> impl Iterator<Item = &Self::Procedure> {
        self.0.procedures()
    }
}
