use std::sync::Arc;

use crate::runtime::{
    DefinitionInventory, ObservationContext, RuntimeAccess, RuntimeCommand, RuntimeCommandOutcome,
    ScaleSelection, UniverseSnapshot,
};

/// A workbench session owns the host interaction handle and presentation context.
pub struct WorkbenchSession {
    state: Box<dyn RuntimeAccess>,
    context: ObservationContext,
    last_error: Option<String>,
    state_revision: u64,
    cached_observation: Option<CachedObservation>,
}

struct CachedObservation {
    state_revision: u64,
    context: ObservationContext,
    status_override: Option<String>,
    snapshot: Arc<UniverseSnapshot>,
}

impl WorkbenchSession {
    pub fn definition_inventory(&self) -> DefinitionInventory {
        self.state.definition_inventory()
    }

    pub fn from_state(state: Box<dyn RuntimeAccess>) -> Self {
        Self {
            state,
            context: ObservationContext {
                scale: ScaleSelection::Default,
                presentation: crate::runtime::ScalePresentation::Nested,
                include_spatial_geometry: false,
                addressed_location: None,
                location: vec![0.0, 0.0, 0.0],
                radius: 2.0,
                selected_phenomenon: None,
                selected_realization: None,
            },
            last_error: None,
            state_revision: 0,
            cached_observation: None,
        }
    }

    pub fn observe(&mut self) -> Arc<UniverseSnapshot> {
        #[cfg(feature = "profiling-tracy")]
        let _prepare_span = bevy::log::info_span!(
            "usf.runtime.prepare_observation",
            scale = ?self.context.scale,
            geometry = self.context.include_spatial_geometry,
        )
        .entered();
        if self.state.prepare_observation(&self.context) {
            self.state_revision = self.state_revision.wrapping_add(1);
            self.cached_observation = None;
        }
        #[cfg(feature = "profiling-tracy")]
        drop(_prepare_span);
        if let Some(cached) = &self.cached_observation {
            if cached.state_revision == self.state_revision
                && cached.context == self.context
                && cached.status_override == self.last_error
            {
                return Arc::clone(&cached.snapshot);
            }
        }

        #[cfg(feature = "profiling-tracy")]
        let _observe_span = bevy::log::info_span!(
            "usf.runtime.observe_snapshot",
            scale = ?self.context.scale,
            geometry = self.context.include_spatial_geometry,
        )
        .entered();
        let mut snapshot = self.state.observe(&self.context);
        if let Some(error) = &self.last_error {
            snapshot.status = error.clone();
        }
        let snapshot = Arc::new(snapshot);
        self.cached_observation = Some(CachedObservation {
            state_revision: self.state_revision,
            context: self.context.clone(),
            status_override: self.last_error.clone(),
            snapshot: Arc::clone(&snapshot),
        });
        snapshot
    }

    pub fn context(&self) -> &ObservationContext {
        &self.context
    }

    pub fn context_mut(&mut self) -> &mut ObservationContext {
        &mut self.context
    }

    pub fn observation_and_state_mut(
        &mut self,
    ) -> (&mut ObservationContext, &mut dyn RuntimeAccess) {
        (&mut self.context, self.state.as_mut())
    }

    pub fn step(&mut self) {
        self.state_revision = self.state_revision.wrapping_add(1);
        self.last_error = self.state.step().err().map(|error| error.to_string());
    }

    pub fn apply(&mut self, command: RuntimeCommand) -> Result<(), String> {
        let removed = match &command {
            RuntimeCommand::RemovePhenomenon { phenomenon_id } => Some(*phenomenon_id),
            _ => None,
        };
        self.state_revision = self.state_revision.wrapping_add(1);
        match self.state.apply(command) {
            Ok(outcome) => {
                // Content allocates identity; selection follows the successful outcome.
                // Rejected mutations leave the current focus intact.
                if let RuntimeCommandOutcome::PhenomenonCreated(id) = outcome {
                    self.context.selected_phenomenon = Some(id);
                } else if removed.is_some() && self.context.selected_phenomenon == removed {
                    self.context.selected_phenomenon = None;
                }
                self.last_error = None;
                Ok(())
            }
            Err(error) => {
                let message = error.to_string();
                self.last_error = Some(message.clone());
                Err(message)
            }
        }
    }

    pub fn reset(&mut self) {
        self.state_revision = self.state_revision.wrapping_add(1);
        self.state.reset();
        self.last_error = None;
    }

    pub fn replace_state(&mut self, state: Box<dyn RuntimeAccess>, initial_scale: Option<&str>) {
        self.state = state;
        self.state_revision = self.state_revision.wrapping_add(1);
        self.cached_observation = None;
        self.context = ObservationContext {
            scale: initial_scale.map_or(ScaleSelection::Default, |scale| {
                ScaleSelection::Specific(scale.to_owned())
            }),
            presentation: crate::runtime::ScalePresentation::Nested,
            include_spatial_geometry: false,
            addressed_location: None,
            location: vec![0.0, 0.0, 0.0],
            radius: 2.0,
            selected_phenomenon: None,
            selected_realization: None,
        };
        self.last_error = None;
    }
}
