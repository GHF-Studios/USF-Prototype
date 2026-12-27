use core::ops::{Deref, DerefMut};

/// Input supplied by a caller when a system is run manually.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct In<T>(pub T);

impl<T: 'static> crate::__private::SystemInput for In<T> {
    type Param<'i> = In<T>;
    type Inner<'i> = T;

    fn wrap(this: Self::Inner<'_>) -> Self::Param<'_> {
        In(this)
    }
}

impl<T: 'static> SystemInput for In<T> {
    type Param<'i> = In<T>;
    type Inner<'i> = T;

    fn wrap(this: Self::Inner<'_>) -> Self::Param<'_> {
        In(this)
    }
}

impl<T> Deref for In<T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.0
    }
}

impl<T> DerefMut for In<T> {
    fn deref_mut(&mut self) -> &mut T {
        &mut self.0
    }
}

/// A borrowed read-only value supplied to a system that is run manually.
#[derive(Debug)]
pub struct InRef<'i, T: ?Sized>(pub &'i T);

impl<T: ?Sized + 'static> crate::__private::SystemInput for InRef<'_, T> {
    type Param<'i> = InRef<'i, T>;
    type Inner<'i> = &'i T;

    fn wrap(this: Self::Inner<'_>) -> Self::Param<'_> {
        InRef(this)
    }
}

impl<T: ?Sized + 'static> SystemInput for InRef<'_, T> {
    type Param<'i> = InRef<'i, T>;
    type Inner<'i> = &'i T;

    fn wrap(this: Self::Inner<'_>) -> Self::Param<'_> {
        InRef(this)
    }
}

impl<T: ?Sized> Deref for InRef<'_, T> {
    type Target = T;

    fn deref(&self) -> &T {
        self.0
    }
}

/// A borrowed mutable value supplied to a system that is run manually.
#[derive(Debug)]
pub struct InMut<'i, T: ?Sized>(pub &'i mut T);

impl<T: ?Sized + 'static> crate::__private::SystemInput for InMut<'_, T> {
    type Param<'i> = InMut<'i, T>;
    type Inner<'i> = &'i mut T;

    fn wrap(this: Self::Inner<'_>) -> Self::Param<'_> {
        InMut(this)
    }
}

impl<T: ?Sized + 'static> SystemInput for InMut<'_, T> {
    type Param<'i> = InMut<'i, T>;
    type Inner<'i> = &'i mut T;

    fn wrap(this: Self::Inner<'_>) -> Self::Param<'_> {
        InMut(this)
    }
}

impl<T: ?Sized> Deref for InMut<'_, T> {
    type Target = T;

    fn deref(&self) -> &T {
        self.0
    }
}

impl<T: ?Sized> DerefMut for InMut<'_, T> {
    fn deref_mut(&mut self) -> &mut T {
        self.0
    }
}

/// The function-argument and caller-input forms of a value accepted by a
/// system. The associated types mirror Bevy's input contract without
/// requiring content to name its trait path.
pub trait SystemInput {
    type Param<'i>: SystemInput + crate::__private::SystemInput;
    type Inner<'i>;

    fn wrap(this: Self::Inner<'_>) -> Self::Param<'_>;
}

/// Converts one caller-supplied system input into the input shape accepted by
/// a system function. Implement this when a function's input wrapper differs
/// from the type callers should provide.
pub trait FromInput<Source: SystemInput>: SystemInput {
    /// Convert the source input's inner value into this input's inner value.
    fn from_inner<'i>(
        inner: <Source as SystemInput>::Inner<'i>,
    ) -> <Self as SystemInput>::Inner<'i>;
}

impl<Source: SystemInput> FromInput<Source> for Source {
    fn from_inner<'i>(
        inner: <Source as SystemInput>::Inner<'i>,
    ) -> <Source as SystemInput>::Inner<'i> {
        inner
    }
}

impl SystemInput for () {
    type Param<'i> = ();
    type Inner<'i> = ();

    fn wrap(this: Self::Inner<'_>) -> Self::Param<'_> {
        this
    }
}

/// Adapts an input to a form whose parameter and inner types stay generic.
pub struct StaticSystemInput<'a, I: SystemInput + crate::__private::SystemInput>(
    pub <I as SystemInput>::Inner<'a>,
);

impl<'a, I: SystemInput + crate::__private::SystemInput> crate::__private::SystemInput
    for StaticSystemInput<'a, I>
{
    type Param<'i> = StaticSystemInput<'i, I>;
    type Inner<'i> = <I as SystemInput>::Inner<'i>;

    fn wrap(this: Self::Inner<'_>) -> Self::Param<'_> {
        StaticSystemInput(this)
    }
}

impl<'a, I: SystemInput + crate::__private::SystemInput> SystemInput for StaticSystemInput<'a, I> {
    type Param<'i> = StaticSystemInput<'i, I>;
    type Inner<'i> = <I as SystemInput>::Inner<'i>;

    fn wrap(this: Self::Inner<'_>) -> Self::Param<'_> {
        StaticSystemInput(this)
    }
}

impl<'a, I: SystemInput + crate::__private::SystemInput> FromInput<I> for StaticSystemInput<'a, I> {
    fn from_inner<'i>(
        inner: <I as SystemInput>::Inner<'i>,
    ) -> <StaticSystemInput<'a, I> as SystemInput>::Inner<'i> {
        inner
    }
}

impl<I: SystemInput + crate::__private::SystemInput> SystemInput for Option<I> {
    type Param<'i> = Option<<I as SystemInput>::Param<'i>>;
    type Inner<'i> = Option<<I as SystemInput>::Inner<'i>>;

    fn wrap(this: Self::Inner<'_>) -> Self::Param<'_> {
        this.map(<I as SystemInput>::wrap)
    }
}

macro_rules! impl_system_input_tuple {
    ($($name:ident),+) => {
        impl<$($name: SystemInput + crate::__private::SystemInput),+> SystemInput for ($($name,)+) {
            type Param<'i> = ($(<$name as SystemInput>::Param<'i>,)+);
            type Inner<'i> = ($(<$name as SystemInput>::Inner<'i>,)+);

            #[allow(non_snake_case)]
            fn wrap(this: Self::Inner<'_>) -> Self::Param<'_> {
                let ($($name,)+) = this;
                ($(<$name as SystemInput>::wrap($name),)+)
            }
        }
    };
}

impl_system_input_tuple!(A);
impl_system_input_tuple!(A, B);
impl_system_input_tuple!(A, B, C);
impl_system_input_tuple!(A, B, C, D);
impl_system_input_tuple!(A, B, C, D, E);
impl_system_input_tuple!(A, B, C, D, E, F);
impl_system_input_tuple!(A, B, C, D, E, F, G);
impl_system_input_tuple!(A, B, C, D, E, F, G, H);
