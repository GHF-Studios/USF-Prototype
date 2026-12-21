#[cfg(test)]
use usf_runtime_api::UniverseDefinition;
use usf_runtime_api::{
    ObservationContext, RuntimeCommand, RuntimeCommandOutcome, UniverseSnapshot, UniverseState,
};

/// A runtime-workbench session owns only Core contracts and their snapshots.
pub struct WorkbenchSession {
    state: Box<dyn UniverseState>,
    context: ObservationContext,
    last_error: Option<String>,
}

impl WorkbenchSession {
    #[cfg(test)]
    pub fn new(definition: impl UniverseDefinition + 'static, seed: u64) -> Self {
        Self::from_state(definition.instantiate(seed))
    }

    pub fn from_state(state: Box<dyn UniverseState>) -> Self {
        Self {
            state,
            context: ObservationContext {
                scale: Some("0".into()),
                location: vec![0.0, 0.0, 0.0],
                radius: 2.0,
                selected_phenomenon: None,
                field_probes: Vec::new(),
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
}
