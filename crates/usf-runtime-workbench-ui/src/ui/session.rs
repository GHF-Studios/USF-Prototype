use crate::runtime::{
    DefinitionInventory, ObservationContext, RuntimeAccess, RuntimeCommand, RuntimeCommandOutcome,
    ScaleSelection, UniverseSnapshot,
};
use std::sync::Arc;
use usf_core::phenomenon::{PhenomenonId, RealizationId};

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
    projection: ObservationProjection,
    last_error: Option<String>,
    snapshot: Arc<UniverseSnapshot>,
}

#[derive(Clone, Debug, PartialEq)]
struct ObservationProjection {
    scale: ScaleSelection,
    composite_scale_floor: Option<String>,
    selected_phenomenon: Option<PhenomenonId>,
    selected_realization: Option<RealizationId>,
}

impl From<&ObservationContext> for ObservationProjection {
    fn from(context: &ObservationContext) -> Self {
        // Camera pose/radius/frustum are serviced before this projection key is
        // checked. A changed accepted residency increments `state_revision`;
        // when it does not, camera motion alone cannot change either current
        // POC's UniverseSnapshot.
        Self {
            scale: context.scale.clone(),
            composite_scale_floor: context
                .scale
                .is_all()
                .then(|| {
                    context
                        .view_demand
                        .as_ref()
                        .and_then(|demand| demand.scale_floor.clone())
                })
                .flatten(),
            selected_phenomenon: context.selected_phenomenon,
            selected_realization: context.selected_realization,
        }
    }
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
        let projection = ObservationProjection::from(&self.context);
        if let Some(cached) = &self.cached_observation {
            if cached.state_revision == self.state_revision
                && cached.projection == projection
                && cached.last_error == self.last_error
            {
                return Arc::clone(&cached.snapshot);
            }
        }

        let mut snapshot = self.state.observe(&self.context);
        if let Some(error) = &self.last_error {
            snapshot.status = error.clone();
        }
        let snapshot = Arc::new(snapshot);
        self.cached_observation = Some(CachedObservation {
            state_revision: self.state_revision,
            projection,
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
            Ok(true) => self.state_revision = self.state_revision.wrapping_add(1),
            Ok(false) => {}
            Err(error) => self.last_error = Some(error.to_string()),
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
        self.last_error = self.state.step().err().map(|error| error.to_string());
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
                self.last_error = Some(message.clone());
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
            scale: ScaleSelection::Specific("0".into()),
            location: vec![0.0, 0.0, 0.0],
            radius: 2.0,
            view_demand: None,
            selected_phenomenon: None,
            selected_realization: None,
        };
        self.last_error = None;
    }
}
