use crate::scale::SpatialScale;

pub trait Domain: 'static {
    type Address: Ord + Send + Sync + 'static;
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
