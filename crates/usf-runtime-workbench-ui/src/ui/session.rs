use crate::runtime::{
    DefinitionInventory, ObservationContext, RuntimeAccess, RuntimeCommand, RuntimeCommandOutcome,
    ScaleSelection, UniverseSnapshot,
};
use std::sync::Arc;

/// A workbench session owns the host interaction handle and presentation context.
pub struct WorkbenchSession {
    state: Box<dyn RuntimeAccess>,
    context: ObservationContext,
    last_error: Option<SessionError>,
    state_revision: u64,
    cached_observation: Option<CachedObservation>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum SessionError {
    Operation(String),
    ViewService(String),
}

impl SessionError {
    fn message(&self) -> &str {
        match self {
            Self::Operation(message) | Self::ViewService(message) => message,
        }
    }
}

struct CachedObservation {
    state_revision: u64,
    context: ObservationContext,
    last_error: Option<SessionError>,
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
                location: vec![0.0, 0.0, 0.0],
                radius: 2.0,
                view_demand: None,
                selected_phenomenon: None,
                selected_realization: None,
            },
            last_error: None,
            state_revision: 0,
            cached_observation: None,
        }
    }

    pub fn observe(&mut self) -> Arc<UniverseSnapshot> {
        if let Some(cached) = &self.cached_observation {
            if cached.state_revision == self.state_revision
                && cached.context == self.context
                && cached.last_error == self.last_error
            {
                return Arc::clone(&cached.snapshot);
            }
        }

        let mut snapshot = self.state.observe(&self.context);
        if let Some(error) = &self.last_error {
            snapshot.status = error.message().to_owned();
        }
        let snapshot = Arc::new(snapshot);
        self.cached_observation = Some(CachedObservation {
            state_revision: self.state_revision,
            context: self.context.clone(),
            last_error: self.last_error.clone(),
            snapshot: Arc::clone(&snapshot),
        });
        snapshot
    }

    /// Process the current camera/view demand as an explicit runtime action.
    /// This is kept outside `observe` because a POC may materialize accepted
    /// content while fulfilling demand.
    pub fn service_view_demand(&mut self) {
        match self.state.service_view(&self.context) {
            Ok(changed) => {
                if changed {
                    self.state_revision = self.state_revision.wrapping_add(1);
                }
                if matches!(&self.last_error, Some(SessionError::ViewService(_))) {
                    self.last_error = None;
                }
            }
            Err(error) => self.last_error = Some(SessionError::ViewService(error.to_string())),
        }
    }

    pub fn context(&self) -> &ObservationContext {
        &self.context
    }

    pub fn context_mut(&mut self) -> &mut ObservationContext {
        &mut self.context
    }

    pub fn observation_and_state_mut(&mut self) -> (&mut ObservationContext, &dyn RuntimeAccess) {
        (&mut self.context, self.state.as_ref())
    }

    pub fn step(&mut self) {
        self.last_error = self
            .state
            .step()
            .err()
            .map(|error| SessionError::Operation(error.to_string()));
        self.state_revision = self.state_revision.wrapping_add(1);
    }

    pub fn apply(&mut self, command: RuntimeCommand) -> Result<(), String> {
        let removed = match &command {
            RuntimeCommand::RemovePhenomenon { phenomenon_id } => Some(*phenomenon_id),
            _ => None,
        };
        match self.state.apply(command) {
            Ok(outcome) => {
                self.state_revision = self.state_revision.wrapping_add(1);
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
                self.last_error = Some(SessionError::Operation(message.clone()));
                Err(message)
            }
        }
    }

    pub fn reset(&mut self) {
        self.state.reset();
        self.last_error = None;
        self.state_revision = self.state_revision.wrapping_add(1);
    }

    /// Replace the active run with a fully constructed candidate state.
    /// Scenario construction remains with the caller; this session only
    /// resets the generic observation context around the accepted new state.
    pub fn replace_state(&mut self, state: Box<dyn RuntimeAccess>) {
        self.state = state;
        self.state_revision = self.state_revision.wrapping_add(1);
        self.context = ObservationContext {
            scale: ScaleSelection::Default,
            location: vec![0.0, 0.0, 0.0],
            radius: 2.0,
            view_demand: None,
            selected_phenomenon: None,
            selected_realization: None,
        };
        self.last_error = None;
    }
}
