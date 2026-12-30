//! POC-local state stored in the USF ECS World.

use std::collections::BTreeMap;

use crate::{
    runtime::transition::PocTransitionState,
    usf_content::{
        relations::gravity_scale::PocGravityScaleRelation,
        universes::poc::{PocScale, ScaleSpacetime},
    },
};

/// Stateful POC mechanisms and update bookkeeping stored in the USF ECS.
pub(crate) struct PocTransitionResource(pub(crate) BTreeMap<PocScale, PocTransitionState>);

/// Minimal immutable metadata consumed by the POC transition owner.
/// Full authored content remains owned by the definition and is not cloned
/// into the ECS as a second content catalog.
pub(crate) struct PocScaleComposition {
    pub(crate) canonical_step: f64,
    pub(crate) scales: Vec<PocScale>,
    pub(crate) gravity_relations: Vec<PocGravityScaleRelation>,
    /// Runtime copy of authored `PocScaleDomain::parent` topology. This is
    /// distinct from content-authored, domain-specific scale relations.
    pub(crate) scale_parents: BTreeMap<PocScale, Option<PocScale>>,
    pub(crate) spacetime: BTreeMap<PocScale, ScaleSpacetime>,
}

/// One shared causal epoch. Scale-local semantic clocks are projections of it.
pub(crate) struct PocSimulationClock(pub(crate) f64);
