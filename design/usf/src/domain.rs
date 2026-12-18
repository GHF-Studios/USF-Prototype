use crate::scale::SpatialScale;

pub trait Domain {
    type Address;
}

pub struct UniverseWide;
pub struct PerScale;

impl Domain for UniverseWide {
    type Address = ();
}

impl Domain for PerScale {
    type Address = SpatialScale;
}

impl<A: Domain, B: Domain> Domain for (A, B) {
    type Address = (A::Address, B::Address);
}
