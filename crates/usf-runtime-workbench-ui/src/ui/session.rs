use crate::runtime::{
    DefinitionInventory, ObservationContext, RuntimeAccess, RuntimeCommand, RuntimeCommandOutcome,
    ScaleSelection, UniverseSnapshot,
};

/// A workbench session owns the host interaction handle and presentation context.
pub struct WorkbenchSession {
    state: Box<dyn RuntimeAccess>,
    context: ObservationContext,
    last_error: Option<String>,
}

impl WorkbenchSession {
    pub fn definition_inventory(&self) -> DefinitionInventory {
        self.state.definition_inventory()
    }

    pub fn from_state(state: Box<dyn RuntimeAccess>) -> Self {
        Self {
            state,
            context: ObservationContext {
                scale: ScaleSelection::Specific("0".into()),
                location: vec![0.0, 0.0, 0.0],
                radius: 2.0,
                selected_phenomenon: None,
                selected_realization: None,
            },
            last_error: None,
        }
    }

    pub fn observe(&self) -> UniverseSnapshot {
        let mut snapshot = self.state.observe(&self.context);
        if let Some(error) = &self.last_error {
            snapshot.status = error.clone();
        }
        snapshot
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
        self.last_error = self.state.step().err().map(|error| error.to_string());
    }

    pub fn apply(&mut self, command: RuntimeCommand) -> Result<(), String> {
        let removed = match &command {
            RuntimeCommand::RemovePhenomenon { phenomenon_id } => Some(*phenomenon_id),
            _ => None,
        };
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
        self.state.reset();
        self.last_error = None;
    }

    /// Replace the active run with a fully constructed candidate state.
    /// Scenario construction remains with the caller; this session only
    /// resets the generic observation context around the accepted new state.
    pub fn replace_state(&mut self, state: Box<dyn RuntimeAccess>) {
        self.state = state;
        self.context = ObservationContext {
            scale: ScaleSelection::Specific("0".into()),
            location: vec![0.0, 0.0, 0.0],
            radius: 2.0,
            selected_phenomenon: None,
            selected_realization: None,
        };
        self.last_error = None;
    }
}
