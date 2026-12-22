use std::{cell::Cell, rc::Rc};

use usf::field::FieldRead;
use usf::{FieldId, FieldInstance, Phenomenon, PhenomenonId, SemanticState, SemanticStateId};
use usf_runtime_api::{
    definition::DefinitionInventory, ObservationContext, RuntimeCommand, RuntimeCommandOutcome,
    RuntimeError, UniverseDefinition, UniverseSnapshot, UniverseState,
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

#[test]
fn consumer_can_use_unordered_computed_field_values_and_runtime_api() {
    let phenomenon = Phenomenon::new(PhenomenonId::new(8), "authored state");
    assert_eq!(phenomenon.id(), PhenomenonId::new(8));
    assert_eq!(phenomenon.state(), &"authored state");

    let semantic = SemanticState::new(
        SemanticStateId::new("consumer/orbital"),
        vec!["stable", "typed", "state"],
    );
    assert_eq!(semantic.id().as_str(), "consumer/orbital");
    assert_eq!(semantic.state(), &["stable", "typed", "state"]);

    let local_value = Rc::new(Cell::new(4.0));
    let field = FieldInstance::new(
        FieldId::new("consumer/analytic"),
        AnalyticField(local_value.clone()),
    );
    assert_eq!(field.id().as_str(), "consumer/analytic");
    let sampled = field.sample(&vec![1.0, 2.0]).unwrap().unwrap();
    sampled.set(9.0);
    assert_eq!(local_value.get(), 9.0);
    assert_eq!(
        field.sample(&vec![f64::NAN, 2.0]),
        Err("location must be finite")
    );
    assert_eq!(field.sample(&vec![1.0]), Ok(None));

    let definition = Definition;
    let mut state = definition.instantiate(41);
    state.step().unwrap();
    assert_eq!(
        state.observe(&ObservationContext::default()).update_count,
        1
    );
    state.reset();
    assert_eq!(
        state.observe(&ObservationContext::default()).update_count,
        0
    );
}
