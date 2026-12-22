/// Content-assigned stable identity of one logical Phenomenon.
///
/// The Core does not allocate IDs or enforce their uniqueness scope; that
/// policy belongs to the content and host that compose Phenomena.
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

/// A logical Phenomenon identity paired with content-defined state.
///
/// This value does not prescribe where the state is stored or how the
/// Phenomenon relates to other simulation participants.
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

    pub fn replace_state<U>(self, state: U) -> Phenomenon<U> {
        Phenomenon { id: self.id, state }
    }
}

#[cfg(test)]
mod tests {
    use super::{Phenomenon, PhenomenonId};

    #[test]
    fn replacing_typed_state_preserves_logical_phenomenon_identity() {
        let phenomenon = Phenomenon::new(PhenomenonId::new(17), String::from("old state"));
        let replaced = phenomenon.replace_state(23_u64);

        assert_eq!(replaced.id(), PhenomenonId::new(17));
        assert_eq!(*replaced.state(), 23);
    }
}
