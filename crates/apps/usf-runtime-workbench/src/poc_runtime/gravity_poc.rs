use std::collections::VecDeque;

use crate::runtime_api::{
    ObservationContext, RuntimeCommand, RuntimeCommandOutcome, RuntimeError, UniverseDefinition,
    UniverseSnapshot, UniverseState,
};
use commands::apply as apply_command;
use usf_bevy_host::{SpatialScale, Universe, UniverseSeed};
use usf_core::field::FieldRead;

#[path = "gravity_poc_commands.rs"]
mod commands;
#[path = "gravity_poc_observation.rs"]
mod observation;
#[path = "gravity_poc_trajectory.rs"]
mod trajectory;

use usf_poc::fields::mass_contributors::MassFieldContributors;
use usf_poc::orbital::{OrbitalSemanticStateInstance, ORBITAL_STATE_INSTANCE_ID};
use usf_poc::{
    definition::GravityDefinition,
    gravity::PointMass,
    gravity_runtime::{GravityRuntime, PreparedGravityTransition},
    phenomena::PointMassState,
};

use usf_poc::bevy::gravity as gravity_host;
use usf_poc::bevy::gravity::POINT_MASS_SCALE;

fn create_universe(seed: u64, definition: GravityDefinition, scales: &[SpatialScale]) -> Universe {
    Universe::create(
        |context| {
            context.set_spatial_scale_traversal(scales.iter().copied());
            usf_poc::bevy::gravity::install(context, &definition);
        },
        UniverseSeed(seed),
    )
}

/// The gravity UniverseDefinition shipped by this POC.
#[derive(Clone, Debug)]
pub struct GravityPoc {
    definition: GravityDefinition,
}

impl GravityPoc {
    pub fn new(definition: GravityDefinition) -> Self {
        Self { definition }
    }

    pub fn definition(&self) -> &GravityDefinition {
        &self.definition
    }
}

impl Default for GravityPoc {
    fn default() -> Self {
        Self::new(GravityDefinition::default())
    }
}

/// Selects the statically linked gravity POC content through the Core contract.
pub fn gravity_poc() -> GravityPoc {
    GravityPoc::default()
}

impl UniverseDefinition for GravityPoc {
    fn inventory(&self) -> crate::runtime_api::DefinitionInventory {
        GravityDefinition::inventory()
    }

    fn spatial_scale_traversal(&self) -> Vec<i32> {
        vec![POINT_MASS_SCALE.label()]
    }

    fn instantiate(&self, seed: u64) -> Box<dyn UniverseState> {
        let scales = self
            .spatial_scale_traversal()
            .into_iter()
            .map(SpatialScale::new)
            .collect();
        Box::new(GravityState::new(seed, self.definition.clone(), scales))
    }
}

struct GravityState {
    seed: u64,
    definition: GravityDefinition,
    scales: Vec<SpatialScale>,
    universe: Universe,
    update_count: u64,
    next_phenomenon_id: u64,
    history: VecDeque<trajectory::Frame>,
}

impl GravityState {
    fn new(seed: u64, definition: GravityDefinition, scales: Vec<SpatialScale>) -> Self {
        let initial_masses = definition.initial_masses().to_vec();
        let next_phenomenon_id = initial_masses
            .iter()
            .map(|body| body.id().get())
            .max()
            .unwrap_or(0)
            .saturating_add(1);
        let universe = create_universe(seed, definition.clone(), &scales);
        Self {
            seed,
            definition,
            scales,
            universe,
            update_count: 0,
            next_phenomenon_id,
            history: VecDeque::new(),
        }
    }

    fn restart(&mut self) {
        self.universe = create_universe(self.seed, self.definition.clone(), &self.scales);
        self.update_count = 0;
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
    ) -> Result<Option<crate::runtime_api::InspectableValue>, RuntimeError> {
        if location.len() != 3 || !location.iter().all(|coordinate| coordinate.is_finite()) {
            return Err(RuntimeError(
                "Field address must be a finite 3D position.".into(),
            ));
        }
        let scale = scale
            .parse::<i32>()
            .map(SpatialScale::new)
            .map_err(|_| RuntimeError(format!("Invalid spatial scale `{scale}`.")))?;
        let position = usf_poc::gravity::Vec3([location[0], location[1], location[2]]);
        match field_id {
            usf_poc::fields::mass::MassField::DEFINITION_ID => {
                let id = usf_core::field::FieldId::new(field_id);
                self.universe
                    .field_instance::<usf_poc::fields::mass::MassField>(&id, scale)
                    .ok_or_else(|| {
                        RuntimeError(format!("No Mass Field at scale `{}`.", scale.label()))
                    })?
                    .sample(&position)
                    .map(|value| value.map(crate::runtime_api::InspectableValue::Scalar))
                    .map_err(|error| RuntimeError(format!("Mass Field sampling failed: {error:?}")))
            }
            usf_poc::fields::gravity::GravitationalField::DEFINITION_ID => {
                let id = usf_core::field::FieldId::new(field_id);
                self.universe
                    .field_instance::<usf_poc::fields::gravity::GravitationalField>(&id, scale)
                    .ok_or_else(|| {
                        RuntimeError(format!("No Gravity Field at scale `{}`.", scale.label()))
                    })?
                    .sample(&position)
                    .map(|value| {
                        value.map(|vector| {
                            crate::runtime_api::InspectableValue::Vector(vector.0.to_vec())
                        })
                    })
                    .map_err(|error| {
                        RuntimeError(format!("Gravity Field sampling failed: {error:?}"))
                    })
            }
            _ => Ok(None),
        }
    }

    fn point_masses(&self, scale: SpatialScale) -> Option<Vec<PointMass>> {
        self.universe.phenomena::<PointMassState>(scale)
    }

    fn gravity_runtime(&self) -> GravityRuntime {
        self.universe.with_resource(Clone::clone)
    }

    fn coordinator(&self) -> usf_poc::orbital::OrbitalCoordinator {
        self.gravity_runtime().coordinator().clone()
    }

    fn mass_contributors(&self) -> MassFieldContributors {
        self.gravity_runtime().mass_contributors().clone()
    }

    fn replace_masses(
        &mut self,
        masses: Vec<PointMass>,
        contributors: MassFieldContributors,
        discontinuity_reason: Option<&str>,
    ) -> Result<(), RuntimeError> {
        let semantic = self
            .semantic_state()
            .expect("the Gravity POC installs its orbital Semantic State");
        let runtime = self.gravity_runtime();
        let prepared = runtime
            .prepare_mass_edit(
                &self.point_masses(POINT_MASS_SCALE).unwrap_or_default(),
                &semantic,
                masses,
                contributors,
                discontinuity_reason,
            )
            .map_err(|error| RuntimeError(error.to_string()))?;
        self.publish_transition(prepared)
    }

    fn publish_transition(
        &mut self,
        prepared: PreparedGravityTransition,
    ) -> Result<(), RuntimeError> {
        let fields = gravity_host::prepare_fields(
            &prepared.masses,
            &prepared.mass_contributors,
            self.definition.settings(),
            prepared.semantic_state.state().active_model,
        )
        .map_err(|error| RuntimeError(format!("Field update failed: {error:?}")))?;
        if !gravity_host::can_publish_fields(&self.universe) {
            return Err(RuntimeError(format!(
                "Field representation type changed at scale {}",
                POINT_MASS_SCALE.label()
            )));
        }

        if !self
            .universe
            .replace_semantic_state(POINT_MASS_SCALE, prepared.semantic_state.clone())
        {
            return Err(RuntimeError(
                "orbital Semantic State representation changed".into(),
            ));
        }
        self.universe
            .replace_phenomena(POINT_MASS_SCALE, prepared.masses.clone());
        assert!(gravity_host::publish_fields(&mut self.universe, fields));
        self.universe
            .with_resource_mut::<GravityRuntime, _>(|runtime| {
                runtime.accept(&prepared);
            });
        Ok(())
    }
}

impl UniverseState for GravityState {
    fn observe(&self, context: &ObservationContext) -> UniverseSnapshot {
        observation::snapshot(self, context)
    }

    fn sample_field(
        &self,
        field_id: &str,
        scale: &str,
        location: &[f64],
    ) -> Result<Option<crate::runtime_api::InspectableValue>, RuntimeError> {
        GravityState::sample_field(self, field_id, scale, location)
    }

    fn step(&mut self) -> Result<(), RuntimeError> {
        self.universe.update();
        if let Some(error) = self
            .universe
            .with_resource::<GravityRuntime, _>(|runtime| runtime.step_error().copied())
        {
            return Err(RuntimeError(error.to_string()));
        }
        let masses = self
            .point_masses(POINT_MASS_SCALE)
            .expect("the Gravity POC installs PointMass Phenomena at Scale 0");
        let runtime = self.gravity_runtime();
        let fields = gravity_host::prepare_fields(
            &masses,
            &runtime.mass_contributors(),
            runtime.settings(),
            self.semantic_state()
                .expect("the Gravity POC installs its orbital Semantic State")
                .state()
                .active_model,
        )
        .map_err(|error| RuntimeError(format!("Field update failed: {error:?}")))?;
        if !gravity_host::publish_fields(&mut self.universe, fields) {
            return Err(RuntimeError(format!(
                "Field representation type changed at scale {}",
                POINT_MASS_SCALE.label()
            )));
        }
        self.update_count += 1;
        self.record_current_state();
        Ok(())
    }

    fn apply(&mut self, command: RuntimeCommand) -> Result<RuntimeCommandOutcome, RuntimeError> {
        apply_command(self, command)
    }

    fn reset(&mut self) {
        self.restart();
    }
}

impl GravityState {
    fn record_current_state(&mut self) {
        let Some(masses) = self.point_masses(POINT_MASS_SCALE) else {
            return;
        };
        let semantic = self.coordinator();
        let semantic_state = self
            .semantic_state()
            .expect("the Gravity POC installs its orbital Semantic State");
        self.history.push_back(trajectory::Frame {
            simulation_time: semantic.provenance.simulation_time,
            segment_id: semantic.provenance.segment_id,
            model: semantic_state.state().active_model.identifier(),
            masses,
        });
        while self.history.len() > trajectory::MAX_HISTORY_FRAMES {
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
                "unknown mass Field contributor Phenomenon {}",
                id.get()
            )))
        }
    }

    fn semantic_state(&self) -> Option<OrbitalSemanticStateInstance> {
        self.universe
            .semantic_state(
                &usf_core::semantic_state::SemanticStateId::new(ORBITAL_STATE_INSTANCE_ID),
                POINT_MASS_SCALE,
            )
            .cloned()
    }
}
