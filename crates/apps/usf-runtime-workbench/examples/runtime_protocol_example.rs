use std::{cell::Cell, error::Error, rc::Rc};

use usf_core::definition::DefinitionInventory;
use usf_core::field::FieldRead;
use usf_core::{FieldId, FieldInstance, Phenomenon, PhenomenonId, SemanticState, SemanticStateId};
use usf_runtime_workbench::runtime_api::{
    ObservationContext, RuntimeCommand, RuntimeCommandOutcome, RuntimeError, UniverseDefinition,
    UniverseSnapshot, UniverseState,
};

struct AnalyticField(Rc<Cell<f64>>);

impl FieldRead for AnalyticField {
    type Address = Vec<f64>;
    type Value = Rc<Cell<f64>>;
    type Error = &'static str;

    fn sample(&self, address: &Self::Address) -> Result<Option<Self::Value>, Self::Error> {
        match address.as_slice() {
            [x, y] if x.is_finite() && y.is_finite() => Ok(Some(self.0.clone())),
            [_, _] => Err("location must be finite"),
            _ => Ok(None),
        }
    }
}

struct Definition;

impl UniverseDefinition for Definition {
    fn inventory(&self) -> DefinitionInventory {
        DefinitionInventory {
            phenomenon_types: vec![],
            fields: vec![],
            kernels: vec![],
            classifiers: vec![],
            semantic_states: vec![],
        }
    }

    fn spatial_scale_traversal(&self) -> Vec<i32> {
        Vec::new()
    }

    fn instantiate(&self, seed: u64) -> Box<dyn UniverseState> {
        Box::new(State { seed, updates: 0 })
    }
}

struct State {
    seed: u64,
    updates: u64,
}

impl UniverseState for State {
    fn observe(&self, _: &ObservationContext) -> UniverseSnapshot {
        UniverseSnapshot {
            seed: self.seed,
            update_count: self.updates,
            status: "ready".into(),
            scales: vec![],
            fields: vec![],
            field_phenomenon_memberships: vec![],
            semantic_states: vec![],
            phenomena: vec![],
            computed_field_samples: vec![],
            trajectories: vec![],
        }
    }

    fn apply(&mut self, _: RuntimeCommand) -> Result<RuntimeCommandOutcome, RuntimeError> {
        Ok(RuntimeCommandOutcome::Applied)
    }

    fn step(&mut self) -> Result<(), RuntimeError> {
        self.updates += 1;
        Ok(())
    }

    fn reset(&mut self) {
        self.updates = 0;
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let phenomenon = Phenomenon::new(PhenomenonId::new(8), "authored state");
    let semantic = SemanticState::new(
        SemanticStateId::new("consumer/orbital"),
        vec![PhenomenonId::new(8)],
        vec!["stable", "typed", "state"],
    );

    let local_value = Rc::new(Cell::new(4.0));
    let field = FieldInstance::new(
        FieldId::new("consumer/analytic"),
        AnalyticField(local_value.clone()),
    );
    let sampled = field
        .sample(&vec![1.0, 2.0])?
        .ok_or("the two-dimensional address was outside the field domain")?;
    sampled.set(9.0);
    if local_value.get() != 9.0 {
        return Err("the sampled value did not retain its authored local state".into());
    }
    if !matches!(
        field.sample(&vec![f64::NAN, 2.0]),
        Err("location must be finite")
    ) {
        return Err("the field did not report its content-defined sampling error".into());
    }
    if field.sample(&vec![1.0])?.is_some() {
        return Err("the field returned a value outside its address shape".into());
    }

    let definition = Definition;
    let mut state = definition.instantiate(41);
    state.step()?;
    let after_step = state.observe(&ObservationContext::default());
    if after_step.update_count != 1 {
        return Err("the runtime state did not expose its completed step".into());
    }
    state.reset();
    let after_reset = state.observe(&ObservationContext::default());
    if after_reset.update_count != 0 {
        return Err("the runtime state did not expose reset state".into());
    }

    println!(
        "no-Bevy consumer used Phenomenon {}, Semantic State {}, Field {}, and runtime API seed {}",
        phenomenon.id().get(),
        semantic.id().as_str(),
        field.id().as_str(),
        after_reset.seed
    );
    Ok(())
}
