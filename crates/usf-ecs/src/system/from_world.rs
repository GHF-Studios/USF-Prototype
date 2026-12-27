use crate::WorldMut;

/// Constructs a value from the current USF ECS world during system
/// initialization. This is useful for systems whose input is prepared once
/// when the system is installed or first run.
pub trait FromWorld: Sized {
    fn from_world(world: &mut WorldMut<'_>) -> Self;
}
