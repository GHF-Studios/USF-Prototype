/// Identity of one content-defined Semantic State instance, distinct from the
/// definition describing its value.
///
/// The Core does not allocate identities or define what the state concerns.
/// Content owns both policies.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SemanticStateId(String);

impl SemanticStateId {
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A logical Semantic State identity paired with its content-defined value.
///
/// Subject association, derivation, authority, validity, and storage are
/// content and runtime concerns; this value gives the state a stable identity
/// independent of those policies.
#[derive(Clone, Debug, PartialEq)]
pub struct SemanticState<T> {
    id: SemanticStateId,
    state: T,
}

impl<T> SemanticState<T> {
    pub fn new(id: SemanticStateId, state: T) -> Self {
        Self { id, state }
    }

    pub fn id(&self) -> &SemanticStateId {
        &self.id
    }

    pub const fn state(&self) -> &T {
        &self.state
    }

    pub fn state_mut(&mut self) -> &mut T {
        &mut self.state
    }

    pub fn replace_state<U>(self, state: U) -> SemanticState<U> {
        SemanticState { id: self.id, state }
    }
}

#[cfg(test)]
mod tests {
    use super::{SemanticState, SemanticStateId};

    #[test]
    fn replacing_typed_state_preserves_semantic_state_identity() {
        let semantic = SemanticState::new(
            SemanticStateId::new("orbital-semantics"),
            String::from("trajectory"),
        );
        let replaced = semantic.replace_state(23_u64);

        assert_eq!(replaced.id().as_str(), "orbital-semantics");
        assert_eq!(*replaced.state(), 23);
    }
}
