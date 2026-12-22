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

/// A logical Semantic State identity paired with a content-defined subject
/// and value.
///
/// `Subject` may describe one Phenomenon, a relationship, a collection, a
/// region, or another content-defined scope. The Core does not prescribe that
/// subject model, nor derivation, authority, validity, or storage policy.
#[derive(Clone, Debug, PartialEq)]
pub struct SemanticState<T, Subject> {
    id: SemanticStateId,
    subject: Subject,
    state: T,
}

impl<T, Subject> SemanticState<T, Subject> {
    pub fn new(id: SemanticStateId, subject: Subject, state: T) -> Self {
        Self { id, subject, state }
    }

    pub fn id(&self) -> &SemanticStateId {
        &self.id
    }

    pub const fn subject(&self) -> &Subject {
        &self.subject
    }

    pub fn subject_mut(&mut self) -> &mut Subject {
        &mut self.subject
    }

    pub const fn state(&self) -> &T {
        &self.state
    }

    pub fn state_mut(&mut self) -> &mut T {
        &mut self.state
    }

    pub fn replace_subject<NextSubject>(
        self,
        subject: NextSubject,
    ) -> SemanticState<T, NextSubject> {
        SemanticState {
            id: self.id,
            subject,
            state: self.state,
        }
    }

    pub fn replace_state<U>(self, state: U) -> SemanticState<U, Subject> {
        SemanticState {
            id: self.id,
            subject: self.subject,
            state,
        }
    }
}
