//! Runtime contract implementation for the POC's authored Universe.

pub(crate) mod gravity_relations;
mod poc_universe_state;
pub(crate) mod transition;
pub(crate) mod transition_tick;
pub use poc_universe_state::PocUniverseState;

pub(crate) fn install_geometry(
    world: &mut usf_ecs::WorldMut<'_>,
    definition: &crate::usf_content::scenarios::cubes::CubeContent,
    scales: &[crate::usf_content::universes::poc::PocScaleDomain],
) {
    poc_universe_state::geometry_runtime::host_install::install(world, definition, scales);
}
