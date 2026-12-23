use usf_bevy_host::DefinitionContext;

use usf_poc::{
    fields::mass_contributors::MassFieldContributors, gravity::GravitySettings,
    orbital::OrbitalClassifierDefinition, phenomena::PointMassPhenomenon,
};

pub(super) struct Context<'borrow, 'world> {
    pub(super) definition: &'borrow mut DefinitionContext<'world>,
    pub(crate) settings: GravitySettings,
    pub(crate) initial_masses: Vec<PointMassPhenomenon>,
    pub(crate) mass_contributors: MassFieldContributors,
    pub(crate) orbital_classifier: OrbitalClassifierDefinition,
}

pub(crate) fn register(
    definition: &mut DefinitionContext<'_>,
    settings: GravitySettings,
    initial_masses: Vec<PointMassPhenomenon>,
    mass_contributors: MassFieldContributors,
    orbital_classifier: OrbitalClassifierDefinition,
) {
    let mut context = Context {
        definition,
        settings,
        initial_masses,
        mass_contributors,
        orbital_classifier,
    };
    apply_graph(&mut context);
}

include!(concat!(env!("OUT_DIR"), "/gravity_graph.rs"));
