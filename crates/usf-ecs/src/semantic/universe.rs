use crate::WorldMut;

/// ECS installation behavior for one content-owned Universe composition.
///
/// The composition value itself is installed, so a separate inventory or
/// runtime registry cannot select different content. A content type may also
/// implement Core's backend-neutral `UniverseDefinition`, but ECS installation
/// does not pretend that its `UniverseState::step` is automatically the ECS
/// transition authority.
pub trait UniverseComposition {
    type Scale;
    type InstallError;

    fn scale_domains(&self) -> &[Self::Scale];

    /// Install this composition's initial state into one ECS world.
    ///
    /// Implementations should prepare and validate before mutating `world`.
    /// Returning `Err` after a partial installation is a contract violation;
    /// this trait does not provide rollback or enforce atomicity.
    fn install(&self, seed: u64, world: &mut WorldMut<'_>) -> Result<(), Self::InstallError>;
}
