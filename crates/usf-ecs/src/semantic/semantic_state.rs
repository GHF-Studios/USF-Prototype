use crate::ComponentType;
use usf_core::SemanticState;

/// An accepted Core Semantic State stored as a component payload.
///
/// Classifier working memory is not wrapped by this type; it remains a
/// separately authored state value. This wrapper only gives an accepted
/// Semantic State an ECS component manifestation.
pub struct AcceptedSemanticState<T, Subject>(SemanticState<T, Subject>);

impl<T, Subject> AcceptedSemanticState<T, Subject> {
    pub const fn new(state: SemanticState<T, Subject>) -> Self {
        Self(state)
    }

    pub const fn state(&self) -> &SemanticState<T, Subject> {
        &self.0
    }

    pub fn state_mut(&mut self) -> &mut SemanticState<T, Subject> {
        &mut self.0
    }

    pub fn into_inner(self) -> SemanticState<T, Subject> {
        self.0
    }
}

impl<T: Send + Sync + 'static, Subject: Send + Sync + 'static> ComponentType
    for AcceptedSemanticState<T, Subject>
{
}
