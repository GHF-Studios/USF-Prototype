/// Identity of one logical Phenomenon, independent of any active representation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PhenomenonId(u64);

impl PhenomenonId {
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    pub const fn get(self) -> u64 {
        self.0
    }
}

/// A content-defined world actor exposes its representation-independent identity.
pub trait Phenomenon {
    fn id(&self) -> PhenomenonId;
}
