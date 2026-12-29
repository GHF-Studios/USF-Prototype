/// Content-assigned stable identity of one logical Phenomenon.
///
/// A repeated ID across typed or scale-specific manifestations denotes the
/// same logical Phenomenon. The Core does not allocate IDs or enforce their
/// uniqueness scope; that policy belongs to the content and host that compose
/// Phenomena.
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

/// Content-assigned stable identity of one scale-local realization of a
/// logical Phenomenon. A realization ID is not a second Phenomenon identity:
/// several realization IDs may refer to the same `PhenomenonId`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RealizationId(u64);

impl RealizationId {
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    pub const fn get(self) -> u64 {
        self.0
    }
}

/// Content-assigned stable identity of a local spatial coordinate chart.
///
/// A chart is not a Phenomenon or one of its realizations: empty/pass-through
/// charts may exist solely to define coordinate ancestry between scale domains.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SpatialChartId(u64);

impl SpatialChartId {
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    pub const fn get(self) -> u64 {
        self.0
    }
}

/// A logical Phenomenon identity paired with one content-defined typed state.
///
/// This value does not prescribe where the state is stored or how this typed
/// manifestation relates to other representations or simulation participants.
#[derive(Clone, Debug, PartialEq)]
pub struct Phenomenon<T> {
    id: PhenomenonId,
    state: T,
}

impl<T> Phenomenon<T> {
    pub const fn new(id: PhenomenonId, state: T) -> Self {
        Self { id, state }
    }

    pub const fn id(&self) -> PhenomenonId {
        self.id
    }

    pub const fn state(&self) -> &T {
        &self.state
    }

    pub fn state_mut(&mut self) -> &mut T {
        &mut self.state
    }

    /// Consume the typed value into its logical identity and content state.
    ///
    /// Storage adapters can move these parts into their own representation
    /// without cloning the state or making backend handles the identity.
    pub fn into_parts(self) -> (PhenomenonId, T) {
        (self.id, self.state)
    }

    pub fn replace_state<U>(self, state: U) -> Phenomenon<U> {
        Phenomenon { id: self.id, state }
    }
}
