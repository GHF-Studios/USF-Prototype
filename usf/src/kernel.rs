use crate::{field::FieldStore, Scale, UniverseSeed};

/// Capabilities granted to one kernel invocation.
pub struct KernelContext<'a> {
    scale: Scale,
    universe_seed: UniverseSeed,
    fields: &'a mut FieldStore,
}

impl<'a> KernelContext<'a> {
    pub(crate) fn new(
        scale: Scale,
        universe_seed: UniverseSeed,
        fields: &'a mut FieldStore,
    ) -> Self {
        Self {
            scale,
            universe_seed,
            fields,
        }
    }

    pub fn scale(&self) -> Scale {
        self.scale
    }

    pub fn universe_seed(&self) -> UniverseSeed {
        self.universe_seed
    }

    pub fn read<T: Clone + Send + Sync + 'static>(
        &self,
        key: crate::FieldKey<T>,
    ) -> Result<Option<T>, crate::FieldError> {
        self.fields.read(key, self.scale)
    }

    pub fn write<T: Send + Sync + 'static>(
        &mut self,
        key: crate::FieldKey<T>,
        value: T,
    ) -> Result<(), crate::FieldError> {
        self.fields.write(key, self.scale, value)
    }
}

/// Domain behavior installed into the USF execution schedule.
pub trait Kernel: Send + Sync + 'static {
    fn run(&self, context: &mut KernelContext<'_>);
}
