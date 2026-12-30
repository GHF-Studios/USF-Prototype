use crate::Point3;
use usf_ecs::Component;

/// A point-valued spatial capability.
///
/// This value intentionally carries no chart ID. The current gravity content
/// supplies one local chart through its scale-domain context; Cube
/// realizations already carry explicit chart identity separately.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct Position(pub Point3);
