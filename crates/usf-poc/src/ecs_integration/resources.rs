//! POC-local state stored in the USF ECS World.

use crate::runtime::transition::PocTransitionState;

/// Stateful POC mechanisms and update bookkeeping stored in the USF ECS.
pub(crate) struct PocTransitionResource(pub(crate) PocTransitionState);
