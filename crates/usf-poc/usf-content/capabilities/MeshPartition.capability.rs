use crate::math::geometry::{Frustum3, OrientedBox3};

/// A finite region of a mesh mapped into a parent chart.
#[derive(Clone, Debug, PartialEq)]
pub struct MeshPartition<Address> {
    pub address: Address,
    pub source_units_in_target: f64,
    pub mapping_region: OrientedBox3,
    pub source_half_extent: crate::Vec3,
}

/// Content-owned ability to describe visible, finite subregions of a mesh.
/// Implementations define partition meaning and address stability. Runtime
/// supplies view demand and owns chart IDs, residency, and publication.
pub trait MeshPartitionCapability {
    type Address;
    type Policy;

    fn visible_partitions(
        &self,
        policy: Self::Policy,
        parent: Option<Self::Address>,
        child_units_in_parent: f64,
        frustum: &Frustum3,
    ) -> Result<Vec<MeshPartition<Self::Address>>, &'static str>;
}
