use std::{any::Any, collections::HashMap, marker::PhantomData};

use bevy_ecs::prelude::Resource;

/// A computational scale used by the first slice.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Scale {
    /// The universe-wide generative context.
    HectoSkibida = 35,
    DecaSkibida = 34,
    Skibida = 33,
    HectoQuetta = 32,
    DecaQuetta = 31,
    Quetta = 30,
    HectoRonna = 29,
    DecaRonna = 28,
    Ronna = 27,
    HectoYotta = 26,
    DecaYotta = 25,
    Yotta = 24,
    HectoZetta = 23,
    DecaZetta = 22,
    Zetta = 21,
    HectoExa = 20,
    DecaExa = 19,
    Exa = 18,
    HectoPeta = 17,
    DecaPeta = 16,
    Peta = 15,
    HectoTera = 14,
    DecaTera = 13,
    Tera = 12,
    HectoGiga = 11,
    DecaGiga = 10,
    Giga = 9,
    HectoMega = 8,
    DecaMega = 7,
    Mega = 6,
    HectoKilo = 5,
    DecaKilo = 4,
    Kilo = 3,
    Hecto = 2,
    Deca = 1,
    BaseUnit = 0,
    Deci = -1,
    Centi = -2,
    Milli = -3,
    DeciMilli = -4,
    CentiMilli = -5,
    Micro = -6,
    DeciMicro = -7,
    CentiMicro = -8,
    Nano = -9,
    DeciNano = -10,
    CentiNano = -11,
    Pico = -12,
    DeciPico = -13,
    CentiPico = -14,
    Femto = -15,
    DeciFemto = -16,
    CentiFemto = -17,
    Atto = -18,
    DeciAtto = -19,
    CentiAtto = -20,
    Zepto = -21,
    DeciZepto = -22,
    CentiZepto = -23,
    Yocto = -24,
    DeciYocto = -25,
    CentiYocto = -26,
    Ronto = -27,
    DeciRonto = -28,
    CentiRonto = -29,
    Quecto = -30,
    DeciQuecto = -31,
    CentiQuecto = -32,
    Skibido = -33,
    DeciSkibido = -34,
    CentiSkibido = -35,
}

impl Scale {
    pub const MAX: Self = Scale::HectoSkibida;
    pub const MID: Self = Scale::BaseUnit;
    pub const MIN: Self = Scale::CentiSkibido;
}

/// A named field identity whose payload type is part of the public contract.
///
/// The name distinguishes fields even when their payload types are identical.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct FieldKey<T: Send + Sync + 'static> {
    name: &'static str,
    marker: PhantomData<fn() -> T>,
}

impl<T: Send + Sync + 'static> FieldKey<T> {
    pub const fn new(name: &'static str) -> Self {
        Self {
            name,
            marker: PhantomData,
        }
    }

    pub const fn name(self) -> &'static str {
        self.name
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
struct FieldAddress {
    name: &'static str,
    scale: Scale,
}

struct StoredField {
    value: Option<Box<dyn Any + Send + Sync>>,
}

/// ECS-owned storage for registered fields.
#[derive(Default, Resource)]
pub struct FieldStore {
    fields: HashMap<FieldAddress, StoredField>,
}

/// Field lookup errors deliberately distinguish unavailable from unset.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FieldError {
    /// No field with this name is available at the requested scale.
    Unavailable,
    /// The registered field has a different payload type than the requested key.
    TypeMismatch,
}

impl FieldStore {
    pub fn register<T: Send + Sync + 'static>(&mut self, key: FieldKey<T>, scale: Scale) {
        self.fields
            .entry(FieldAddress {
                name: key.name,
                scale,
            })
            .or_insert(StoredField { value: None });
    }

    pub fn read<T: Clone + Send + Sync + 'static>(
        &self,
        key: FieldKey<T>,
        scale: Scale,
    ) -> Result<Option<T>, FieldError> {
        let field = self
            .fields
            .get(&FieldAddress {
                name: key.name,
                scale,
            })
            .ok_or(FieldError::Unavailable)?;

        field
            .value
            .as_ref()
            .map(|value| {
                value
                    .downcast_ref::<T>()
                    .cloned()
                    .ok_or(FieldError::TypeMismatch)
            })
            .transpose()
    }

    pub fn write<T: Send + Sync + 'static>(
        &mut self,
        key: FieldKey<T>,
        scale: Scale,
        value: T,
    ) -> Result<(), FieldError> {
        let field = self
            .fields
            .get_mut(&FieldAddress {
                name: key.name,
                scale,
            })
            .ok_or(FieldError::Unavailable)?;

        if field.value.is_some() {
            let existing = field.value.as_ref().expect("checked above");
            if existing.downcast_ref::<T>().is_none() {
                return Err(FieldError::TypeMismatch);
            }
        }

        field.value = Some(Box::new(value));
        Ok(())
    }
}
