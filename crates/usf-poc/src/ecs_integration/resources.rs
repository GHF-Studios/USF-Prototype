//! POC-local state stored in the USF ECS World.

use std::collections::BTreeMap;

use crate::{
    runtime::transition::PocTransitionState,
    usf_content::universes::poc::{PocScale, PocScaleContent, PocScaleRelation},
};

/// Stateful POC mechanisms and update bookkeeping stored in the USF ECS.
pub(crate) struct PocTransitionResource(pub(crate) BTreeMap<PocScale, PocTransitionState>);

/// Authored domains and aggregate links consumed by the POC transition owner.
pub(crate) struct PocScaleComposition {
    pub(crate) canonical_step: f64,
    pub(crate) scales: Vec<PocScale>,
    pub(crate) relations: Vec<PocScaleRelation>,
    pub(crate) content: BTreeMap<PocScale, PocScaleContent>,
}

/// One shared causal epoch. Scale-local semantic clocks are projections of it.
pub(crate) struct PocSimulationClock(pub(crate) f64);
