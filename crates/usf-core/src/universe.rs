/// A content-authored Universe that can create one concrete runtime state.
///
/// Core defines this lifecycle boundary without prescribing an ECS backend.
/// The separate `RuntimeAccess` contract defines an optional app-facing
/// observation and command exchange; it is not part of this definition trait.
pub trait UniverseDefinition {
    type State: UniverseState;
    /// Scale identity type authored by this Universe. Core gives it no
    /// spatial, hierarchical, or scheduling meaning.
    type Scale;

    /// The scales this Universe Definition declares for its content.
    fn scale_domains(&self) -> &[Self::Scale];

    fn instantiate(&self, seed: u64) -> Self::State;
}

/// The authoritative state of one instantiated Universe.
pub trait UniverseState {
    type Error: std::error::Error + 'static;

    /// Advance the Universe by one content-defined update.
    fn step(&mut self) -> Result<(), Self::Error>;

    /// Restore the initial state of this Universe instance.
    fn reset(&mut self);
}
