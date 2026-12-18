use std::marker::PhantomData;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Scale<P> {
    index: i32,
    property: PhantomData<P>,
}

impl<P> Scale<P> {
    pub fn new(index: i32) -> Self {
        Self { index, property: PhantomData }
    }

    pub fn index(&self) -> i32 {
        self.index
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Length;

pub type SpatialScale = Scale<Length>;
