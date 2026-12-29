//! POC-local state stored in the USF ECS World.

use std::collections::BTreeMap;

use crate::{
    runtime::transition::PocTransitionState,
    usf_content::universes::poc::{PocScale, PocScaleRelation, ScaleSpacetime},
};

/// Stateful POC mechanisms and update bookkeeping stored in the USF ECS.
pub(crate) struct PocTransitionResource(pub(crate) BTreeMap<PocScale, PocTransitionState>);

/// Minimal immutable metadata consumed by the POC transition owner.
/// Full authored content remains owned by the definition and is not cloned
/// into the ECS as a second content catalog.
pub(crate) struct PocScaleComposition {
    pub(crate) canonical_step: f64,
    pub(crate) scales: Vec<PocScale>,
    pub(crate) relations: Vec<PocScaleRelation>,
    pub(crate) parents: BTreeMap<PocScale, Option<PocScale>>,
    pub(crate) spacetime: BTreeMap<PocScale, ScaleSpacetime>,
}

/// One shared causal epoch. Scale-local semantic clocks are projections of it.
pub(crate) struct PocSimulationClock(pub(crate) f64);
