//! Explicit installation of a prepared Universe and its runtime capabilities.
use usf_app::{exclusive_system, App, Plugin, PluginGroup, PluginGroupBuilder, Update};
use usf_core::RuntimeError;

use crate::{materialization, PocUniverseDefinition};

/// Configured, validated POC installation. Materializes before the first update.
pub struct PocPlugins {
    definition: PocUniverseDefinition,
}

impl PocPlugins {
    pub fn new(definition: PocUniverseDefinition) -> Result<Self, RuntimeError> {
        materialization::validate(&definition)?;
        Ok(Self { definition })
    }
}

impl PluginGroup for PocPlugins {
    fn build(self) -> PluginGroupBuilder {
        PluginGroupBuilder::start::<Self>()
            .add(UniverseModelsPlugin {
                definition: self.definition,
            })
            .add(PocRuntimePlugin)
    }
}

struct UniverseModelsPlugin {
    definition: PocUniverseDefinition,
}
struct PocRuntimePlugin;

impl Plugin for UniverseModelsPlugin {
    fn build(&self, app: &mut App) {
        materialization::install(&mut app.world_mut(), self.definition.clone());
    }
}

impl Plugin for PocRuntimePlugin {
    fn build(&self, app: &mut App) {
        // One authoritative system needs no artificial ordering dependency.
        app.add_systems(Update, exclusive_system(materialization::apply_navigation));
    }
}
