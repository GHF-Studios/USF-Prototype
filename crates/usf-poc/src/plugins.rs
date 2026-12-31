//! Explicit installation of a prepared Universe and its runtime capabilities.
use usf_app::{
    exclusive_system, App, IntoSystemConfigs, Plugin, PluginGroup, PluginGroupBuilder, Update,
};
use usf_core::RuntimeError;
use usf_ecs::SystemSet;

use crate::{materialization, PocUniverseDefinition};

/// Configured, validated POC installation. Materializes before the first update.
pub struct PocPlugins {
    definition: PocUniverseDefinition,
    seed: u64,
}

impl PocPlugins {
    pub fn new(definition: PocUniverseDefinition, seed: u64) -> Result<Self, RuntimeError> {
        materialization::validate(&definition)?;
        Ok(Self { definition, seed })
    }
}

impl PluginGroup for PocPlugins {
    fn build(self) -> PluginGroupBuilder {
        PluginGroupBuilder::start::<Self>()
            .add(UniverseModelsPlugin {
                definition: self.definition,
                seed: self.seed,
            })
            .add(PocRuntimePlugin)
    }
}

struct UniverseModelsPlugin {
    definition: PocUniverseDefinition,
    seed: u64,
}
struct PocRuntimePlugin;

#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
enum PocSet {
    Materialize,
    CountUpdate,
}

impl Plugin for UniverseModelsPlugin {
    fn build(&self, app: &mut App) {
        materialization::install(&mut app.world_mut(), self.definition.clone(), self.seed);
        app.add_systems(
            Update,
            exclusive_system(materialization::apply_navigation).in_set(PocSet::Materialize),
        );
    }
}

impl Plugin for PocRuntimePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            exclusive_system(materialization::count_update)
                .in_set(PocSet::CountUpdate)
                .after(PocSet::Materialize),
        );
    }
}
