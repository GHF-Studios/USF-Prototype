use crate::ComponentType;
use usf_core::{FieldInstance, FieldRead};

/// A storage payload for one logical Field and one chosen representation.
///
/// The Field contract remains `usf_core::FieldRead`; this wrapper only makes
/// the ID/representation pair storable as a component. It does not impose a
/// grid or make the Field's representation the Field's identity.
pub struct FieldRepresentation<R: FieldRead>(FieldInstance<R>);

impl<R: FieldRead> FieldRepresentation<R> {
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

impl<R> ComponentType for FieldRepresentation<R> where R: FieldRead + Send + Sync + 'static {}

impl<R: FieldRead> FieldRead for FieldRepresentation<R> {
    type Address = R::Address;
    type Value = R::Value;
    type Error = R::Error;

    fn sample(&self, address: &Self::Address) -> Result<Option<Self::Value>, Self::Error> {
        self.0.sample(address)
    }
}
