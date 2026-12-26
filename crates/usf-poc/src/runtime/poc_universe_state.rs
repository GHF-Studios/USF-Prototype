use std::collections::VecDeque;

use commands::apply as apply_command;
use usf_bevy_host::definition::DefinitionInventory;
use usf_bevy_host::{
    runtime_interface::{
        InspectableValue, ObservationContext, RuntimeAccess, RuntimeCommand, RuntimeCommandOutcome,
        RuntimeError, UniverseSnapshot,
    },
    BevyEcsRuntime, SpatialScale, UniverseSeed,
};
use usf_core::{field::FieldRead, UniverseDefinition, UniverseState};

#[path = "commands.rs"]
mod commands;
#[path = "observation.rs"]
mod observation;
#[path = "semantic_state_projection.rs"]
mod semantic_state_projection;
#[path = "trajectory_observation.rs"]
mod trajectory_observation;

use crate::usf_content::relations::mass_field_sources::MassFieldSources;
use crate::usf_content::semantic_states::orbit::{
    OrbitalSemanticStateInstance, ORBITAL_CLASSIFICATION_INSTANCE_ID,
};
use crate::usf_content::universes::poc::POINT_MASS_SCALE;
use crate::{
    runtime::transition::PocTransitionState,
    usf_content::universes::poc::PocUniverseDefinition,
    usf_content::{phenomena::point_mass::PointMass, phenomena::point_mass::PointMassState},
};

fn create_runtime(seed: u64, definition: PocUniverseDefinition) -> BevyEcsRuntime {
    BevyEcsRuntime::create(
        |context| {
            context.set_spatial_scale_traversal(definition.scale_domains().iter().copied());
            crate::bevy_integration::install(context, &definition);
        },
        UniverseSeed(seed),
    )
}

impl UniverseDefinition for PocUniverseDefinition {
    type State = PocUniverseState;
    type Scale = SpatialScale;

    fn scale_domains(&self) -> &[Self::Scale] {
        PocUniverseDefinition::scale_domains(self)
    }

    fn instantiate(&self, seed: u64) -> Self::State {
        PocUniverseState::new(seed, self.clone())
    }
}

pub struct PocUniverseState {
    seed: u64,
    definition: PocUniverseDefinition,
    runtime: BevyEcsRuntime,
    update_count: u64,
    next_phenomenon_id: u64,
    history: VecDeque<trajectory_observation::Frame>,
}

impl PocUniverseState {
    fn new(seed: u64, definition: PocUniverseDefinition) -> Self {
        let next_phenomenon_id = next_phenomenon_id(&definition);
        let runtime = create_runtime(seed, definition.clone());
        Self {
            seed,
            definition,
            runtime,
            update_count: 0,
            next_phenomenon_id,
            history: VecDeque::new(),
        }
    }

    fn restart(&mut self) {
        self.runtime = create_runtime(self.seed, self.definition.clone());
        self.update_count = 0;
        self.next_phenomenon_id = next_phenomenon_id(&self.definition);
        self.history.clear();
    }

    fn selected_scale(context: &ObservationContext) -> Option<SpatialScale> {
        let label = match context.scale.as_deref() {
            Some(value) => value.parse::<i32>().ok()?,
            None => POINT_MASS_SCALE.label(),
        };
        Some(SpatialScale::new(label))
    }

    fn sample_field(
        &self,
        field_id: &str,
        scale: &str,
        location: &[f64],
    ) -> Result<Option<InspectableValue>, RuntimeError> {
        if location.len() != 3 || !location.iter().all(|coordinate| coordinate.is_finite()) {
            return Err(RuntimeError(
                "Field address must be a finite 3D position.".into(),
            ));
        }
        let scale = scale
            .parse::<i32>()
            .map(SpatialScale::new)
            .map_err(|_| RuntimeError(format!("Invalid spatial scale `{scale}`.")))?;
        let position = crate::math::Vec3([location[0], location[1], location[2]]);
        match field_id {
            crate::usf_content::fields::mass::MassField::DEFINITION_ID => {
                let id = usf_core::field::FieldId::new(field_id);
                self.runtime
                    .field_instance::<crate::usf_content::fields::mass::MassField>(&id, scale)
                    .ok_or_else(|| {
                        RuntimeError(format!("No Mass Field at scale `{}`.", scale.label()))
                    })?
                    .sample(&position)
                    .map(|value| value.map(InspectableValue::Scalar))
                    .map_err(|error| RuntimeError(format!("Mass Field sampling failed: {error:?}")))
            }
            crate::usf_content::fields::gravity::GravitationalField::DEFINITION_ID => {
                let id = usf_core::field::FieldId::new(field_id);
                self.runtime
                    .field_instance::<crate::usf_content::fields::gravity::GravitationalField>(
                        &id, scale,
                    )
                    .ok_or_else(|| {
                        RuntimeError(format!("No Gravity Field at scale `{}`.", scale.label()))
                    })?
                    .sample(&position)
                    .map(|value| value.map(|vector| InspectableValue::Vector(vector.0.to_vec())))
                    .map_err(|error| {
                        RuntimeError(format!("Gravity Field sampling failed: {error:?}"))
                    })
            }
            _ => Ok(None),
        }
    }

    fn point_masses(&self, scale: SpatialScale) -> Option<Vec<PointMass>> {
        self.runtime.phenomena::<PointMassState>(scale)
    }

    fn transition_state(&self) -> PocTransitionState {
        crate::bevy_integration::transition_state(&self.runtime)
    }

    fn coordinator(&self) -> crate::orbit::OrbitalCoordinator {
        self.transition_state().coordinator().clone()
    }

    fn mass_sources(&self) -> MassFieldSources {
        self.transition_state().mass_sources().clone()
    }

    fn replace_masses(
        &mut self,
        masses: Vec<PointMass>,
        sources: MassFieldSources,
        discontinuity_reason: Option<&str>,
    ) -> Result<(), RuntimeError> {
        let semantic = self
            .semantic_state()
            .expect("the Gravity POC installs its orbital Semantic State");
        let transition = self.transition_state();
        let prepared = transition
            .prepare_mass_edit(
                &self.point_masses(POINT_MASS_SCALE).unwrap_or_default(),
                &semantic,
                masses,
                sources,
                discontinuity_reason,
            )
            .map_err(|error| RuntimeError(error.to_string()))?;
        crate::bevy_integration::publish_transition(&mut self.runtime, prepared)
            .map_err(|error| RuntimeError(error.to_string()))
    }
}

fn next_phenomenon_id(definition: &PocUniverseDefinition) -> u64 {
    definition
        .initial_masses()
        .iter()
        .map(|phenomenon| phenomenon.id().get())
        .max()
        .unwrap_or(0)
        .saturating_add(1)
}

impl RuntimeAccess for PocUniverseState {
    fn definition_inventory(&self) -> DefinitionInventory {
        self.definition.inventory()
    }

    fn observe(&self, context: &ObservationContext) -> UniverseSnapshot {
        observation::snapshot(self, context)
    }

    fn sample_field(
        &self,
        field_id: &str,
        scale: &str,
        location: &[f64],
    ) -> Result<Option<InspectableValue>, RuntimeError> {
        PocUniverseState::sample_field(self, field_id, scale, location)
    }

    fn apply(&mut self, command: RuntimeCommand) -> Result<RuntimeCommandOutcome, RuntimeError> {
        apply_command(self, command)
    }
}

impl UniverseState for PocUniverseState {
    type Error = RuntimeError;

    fn step(&mut self) -> Result<(), Self::Error> {
        self.runtime.update();
        if let Some(error) = crate::bevy_integration::step_error(&self.runtime) {
            return Err(RuntimeError(error.to_string()));
        }
        self.update_count += 1;
        self.record_current_state();
        Ok(())
    }

    fn reset(&mut self) {
        self.restart();
    }
}

impl PocUniverseState {
    fn record_current_state(&mut self) {
        let Some(masses) = self.point_masses(POINT_MASS_SCALE) else {
            return;
        };
        let semantic = self.coordinator();
        self.history.push_back(trajectory_observation::Frame {
            simulation_time: semantic.provenance.simulation_time,
            segment_id: semantic.provenance.segment_id,
            model: semantic.active_model().identifier(),
            masses,
        });
        while self.history.len() > trajectory_observation::MAX_HISTORY_FRAMES {
            self.history.pop_front();
        }
    }

    fn require_mass_phenomenon(
        &self,
        id: usf_core::phenomenon::PhenomenonId,
    ) -> Result<(), RuntimeError> {
        let is_point_mass = self
            .point_masses(POINT_MASS_SCALE)
            .is_some_and(|bodies| bodies.iter().any(|body| body.id() == id));
        if is_point_mass {
            Ok(())
        } else {
            Err(RuntimeError(format!(
                "unknown Mass Field source Phenomenon {}",
                id.get()
            )))
        }
    }

    fn semantic_state(&self) -> Option<OrbitalSemanticStateInstance> {
        self.runtime
            .semantic_state(
                &usf_core::semantic_state::SemanticStateId::new(ORBITAL_CLASSIFICATION_INSTANCE_ID),
                POINT_MASS_SCALE,
            )
            .cloned()
    }
}
