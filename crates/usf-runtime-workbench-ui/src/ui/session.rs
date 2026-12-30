use crate::runtime::{
    DefinitionInventory, ObservationContext, RuntimeAccess, RuntimeCommand, RuntimeCommandOutcome,
    ScaleSelection, UniverseSnapshot,
};
use std::sync::Arc;

/// A workbench session owns the host interaction handle and presentation context.
pub struct WorkbenchSession {
    state: Box<dyn RuntimeAccess>,
    context: ObservationContext,
    operation_error: Option<String>,
    view_service_error: Option<String>,
    state_revision: u64,
    cached_observation: Option<CachedObservation>,
}

struct CachedObservation {
    state_revision: u64,
    context: ObservationContext,
    operation_error: Option<String>,
    view_service_error: Option<String>,
    snapshot: Arc<UniverseSnapshot>,
}

fn initial_context() -> ObservationContext {
    ObservationContext {
        scale: ScaleSelection::Default,
        location: vec![0.0, 0.0, 0.0],
        radius: 2.0,
        view_demand: None,
        selected_phenomenon: None,
        selected_realization: None,
    }
}

impl WorkbenchSession {
    pub fn definition_inventory(&self) -> DefinitionInventory {
        self.state.definition_inventory()
    }

    pub fn from_state(state: Box<dyn RuntimeAccess>) -> Self {
        Self {
            state,
            context: initial_context(),
            operation_error: None,
            view_service_error: None,
            state_revision: 0,
            cached_observation: None,
        }
    }

    pub fn observe(&mut self) -> Arc<UniverseSnapshot> {
        if let Some(cached) = &self.cached_observation {
            if cached.state_revision == self.state_revision
                && cached.context == self.context
                && cached.operation_error == self.operation_error
                && cached.view_service_error == self.view_service_error
            {
                return Arc::clone(&cached.snapshot);
            }
        }

        let mut snapshot = self.state.observe(&self.context);
        match (&self.operation_error, &self.view_service_error) {
            (Some(operation), Some(view)) => {
                snapshot.status =
                    format!("Operation failed: {operation} · View update failed: {view}");
            }
            (Some(error), None) => snapshot.status = format!("Operation failed: {error}"),
            (None, Some(error)) => snapshot.status = format!("View update failed: {error}"),
            (None, None) => {}
        }
        let snapshot = Arc::new(snapshot);
        self.cached_observation = Some(CachedObservation {
            state_revision: self.state_revision,
            context: self.context.clone(),
            operation_error: self.operation_error.clone(),
            view_service_error: self.view_service_error.clone(),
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
                self.view_service_error = None;
            }
            Err(error) => self.view_service_error = Some(error.to_string()),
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
        self.operation_error = self.state.step().err().map(|error| error.to_string());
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
                self.operation_error = None;
                Ok(())
            }
            Err(error) => {
                let message = error.to_string();
                self.operation_error = Some(message.clone());
                Err(message)
            }
        }
    }

    /// Apply a command group in order and retain every failure in the session
    /// status. Earlier successful commands remain applied if a later command
    /// fails; the group is deliberately not an atomic transaction.
    pub fn apply_batch(&mut self, commands: Vec<RuntimeCommand>) -> Vec<Result<(), String>> {
        if commands.is_empty() {
            return Vec::new();
        }
        let results = commands
            .into_iter()
            .map(|command| self.apply(command))
            .collect::<Vec<_>>();
        let failures = results
            .iter()
            .enumerate()
            .filter_map(|(index, result)| {
                result
                    .as_ref()
                    .err()
                    .map(|error| format!("command {}: {error}", index + 1))
            })
            .collect::<Vec<_>>();
        self.operation_error = if failures.is_empty() {
            None
        } else {
            Some(format!(
                "{} of {} commands failed ({})",
                failures.len(),
                results.len(),
                failures.join("; ")
            ))
        };
        results
    }

    pub fn reset(&mut self) {
        self.state.reset();
        self.operation_error = None;
        self.view_service_error = None;
        self.state_revision = self.state_revision.wrapping_add(1);
    }

    /// Replace the active run with a fully constructed candidate state.
    /// Scenario construction remains with the caller; this session only
    /// resets the generic observation context around the accepted new state.
    pub fn replace_state(&mut self, state: Box<dyn RuntimeAccess>) {
        self.state = state;
        self.state_revision = self.state_revision.wrapping_add(1);
        self.context = initial_context();
        self.operation_error = None;
        self.view_service_error = None;
    }
}
