use std::collections::{BTreeMap, VecDeque};

use commands::apply as apply_command;
use usf_app::{App, Update};
use usf_core::{
    definition::DefinitionInventory,
    runtime::{
        InspectableValue, ObservationContext, RuntimeAccess, RuntimeCommand, RuntimeCommandOutcome,
        RuntimeError, ScaleSelection, UniverseSnapshot,
    },
};
use usf_core::{UniverseDefinition, UniverseState};
use usf_ecs::semantic::UniverseComposition;

#[path = "commands.rs"]
mod commands;
#[path = "observation.rs"]
mod observation;
#[path = "semantic_state_projection.rs"]
mod semantic_state_projection;
#[path = "trajectory_observation.rs"]
mod trajectory_observation;

use crate::usf_content::semantic_states::orbit::OrbitalSemanticStateInstance;
use crate::{
    runtime::transition::PocTransitionState,
    usf_content::phenomena::point_mass::PointMassBody,
    usf_content::universes::poc::{PocScale, PocUniverseDefinition, POC_SCALE},
};

fn create_runtime(seed: u64, definition: PocUniverseDefinition) -> App {
    let mut app = App::new();
    definition
        .install(seed, &mut app.world_mut())
        .expect("validated POC composition installs into a fresh USF App");
    crate::ecs_integration::register(&mut app);
    app
}

impl UniverseDefinition for PocUniverseDefinition {
    type State = PocUniverseState;
    type Scale = PocScale;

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
    runtime: App,
    update_count: u64,
    next_phenomenon_id: u64,
    history: BTreeMap<PocScale, VecDeque<trajectory_observation::Frame>>,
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
            history: BTreeMap::new(),
        }
    }

    fn restart(&mut self) {
        self.runtime = create_runtime(self.seed, self.definition.clone());
        self.update_count = 0;
        self.next_phenomenon_id = next_phenomenon_id(&self.definition);
        self.history.clear();
    }

    fn selected_scale(&self, context: &ObservationContext) -> Option<PocScale> {
        let label = match &context.scale {
            ScaleSelection::Specific(value) => value.parse::<i32>().ok()?,
            ScaleSelection::Default => POC_SCALE.label(),
            ScaleSelection::All => return None,
        };
        let scale = PocScale::new(label);
        self.definition.scale_content(scale).map(|_| scale)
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
            .map(PocScale::new)
            .map_err(|_| RuntimeError(format!("Invalid spatial scale `{scale}`.")))?;
        if self.definition.scale_content(scale).is_none() {
            return Err(RuntimeError(format!(
                "No fields are installed at POC scale `{}`.",
                scale.label()
            )));
        }
        let position = crate::math::Vec3([location[0], location[1], location[2]]);
        match field_id {
            crate::usf_content::fields::mass::MassField::DEFINITION_ID => {
                crate::ecs_integration::sample_field::<crate::usf_content::fields::mass::MassField>(
                    &self.runtime.world(),
                    field_id,
                    &position,
                    scale,
                )
                .ok_or_else(|| {
                    RuntimeError(format!("No Mass Field at scale `{}`.", scale.label()))
                })?
                .map_err(|error| RuntimeError(format!("Mass Field sampling failed: {error:?}")))
                .map(|value| value.map(InspectableValue::Scalar))
            }
            crate::usf_content::fields::gravity::GravitationalField::DEFINITION_ID => {
                crate::ecs_integration::sample_field::<
                    crate::usf_content::fields::gravity::GravitationalField,
                >(&self.runtime.world(), field_id, &position, scale)
                .ok_or_else(|| {
                    RuntimeError(format!("No Gravity Field at scale `{}`.", scale.label()))
                })?
                .map_err(|error| RuntimeError(format!("Gravity Field sampling failed: {error:?}")))
                .map(|value| value.map(|vector| InspectableValue::Vector(vector.0.to_vec())))
            }
            _ => Ok(None),
        }
    }

    fn sample_field_batch(
        &self,
        field_id: &str,
        scale: &str,
        locations: &[&[f64]],
    ) -> Result<Vec<Option<InspectableValue>>, RuntimeError> {
        let scale = scale
            .parse::<i32>()
            .map(PocScale::new)
            .map_err(|_| RuntimeError(format!("Invalid spatial scale `{scale}`.")))?;
        if self.definition.scale_content(scale).is_none() {
            return Err(RuntimeError(format!(
                "No fields are installed at POC scale `{}`.",
                scale.label()
            )));
        }
        let positions = locations
            .iter()
            .map(|location| {
                if location.len() != 3 || !location.iter().all(|coordinate| coordinate.is_finite())
                {
                    return Err(RuntimeError(
                        "Field address must be a finite 3D position.".into(),
                    ));
                }
                Ok(crate::math::Vec3([location[0], location[1], location[2]]))
            })
            .collect::<Result<Vec<_>, _>>()?;
        let world = self.runtime.world();
        match field_id {
            crate::usf_content::fields::mass::MassField::DEFINITION_ID => {
                crate::ecs_integration::sample_field_batch::<
                    crate::usf_content::fields::mass::MassField,
                >(&world, field_id, positions, scale)
                .ok_or_else(|| {
                    RuntimeError(format!("No Mass Field at scale `{}`.", scale.label()))
                })?
                .map_err(|error| RuntimeError(format!("Mass Field sampling failed: {error:?}")))
                .map(|values| {
                    values
                        .into_iter()
                        .map(|value| value.map(InspectableValue::Scalar))
                        .collect()
                })
            }
            crate::usf_content::fields::gravity::GravitationalField::DEFINITION_ID => {
                crate::ecs_integration::sample_field_batch::<
                    crate::usf_content::fields::gravity::GravitationalField,
                >(&world, field_id, positions, scale)
                .ok_or_else(|| {
                    RuntimeError(format!("No Gravity Field at scale `{}`.", scale.label()))
                })?
                .map_err(|error| RuntimeError(format!("Gravity Field sampling failed: {error:?}")))
                .map(|values| {
                    values
                        .into_iter()
                        .map(|value| {
                            value.map(|vector| InspectableValue::Vector(vector.0.to_vec()))
                        })
                        .collect()
                })
            }
            _ => Ok(vec![None; locations.len()]),
        }
    }

    fn point_masses(&self, scale: PocScale) -> Option<Vec<PointMassBody>> {
        self.definition.scale_content(scale).map(|_| {
            crate::ecs_integration::point_masses_from_semantics(self.runtime.world(), scale)
        })
    }

    fn scale_domains(&self) -> &[PocScale] {
        self.definition.scale_domains()
    }

    fn scale_for_phenomenon(&self, id: usf_core::phenomenon::PhenomenonId) -> Option<PocScale> {
        self.scale_domains().iter().copied().find(|&scale| {
            self.point_masses(scale)
                .is_some_and(|bodies| bodies.iter().any(|body| body.id() == id))
        })
    }

    fn scale_for_semantic_state(
        &self,
        id: &usf_core::semantic_state::SemanticStateId,
    ) -> Option<PocScale> {
        self.scale_domains().iter().copied().find(|&scale| {
            self.semantic_state_at(scale)
                .is_some_and(|state| state.id() == id)
        })
    }

    fn transition_state_at(&self, scale: PocScale) -> PocTransitionState {
        crate::ecs_integration::transition_state_at(&self.runtime, scale)
    }

    fn replace_masses(
        &mut self,
        scale: PocScale,
        masses: Vec<PointMassBody>,
        discontinuity_reason: Option<&str>,
    ) -> Result<(), RuntimeError> {
        let semantic = self
            .semantic_state_at(scale)
            .expect("the POC installs its orbital Semantic State");
        let current_masses = self.point_masses(scale).unwrap_or_default();
        let transition = self.transition_state_at(scale);
        let prepared = transition
            .prepare_mass_edit(&current_masses, &semantic, masses, discontinuity_reason)
            .map_err(|error| RuntimeError(error.to_string()))?;
        crate::ecs_integration::publish_transition(&mut self.runtime, scale, prepared)
            .map_err(|error| RuntimeError(error.to_string()))
    }
}

fn next_phenomenon_id(definition: &PocUniverseDefinition) -> u64 {
    definition
        .scale_domains()
        .iter()
        .flat_map(|&scale| definition.initial_mass_procedures_at(scale))
        .map(|procedure| procedure.identity.get())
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

    fn sample_field_batch(
        &self,
        field_id: &str,
        scale: &str,
        locations: &[&[f64]],
    ) -> Result<Vec<Option<InspectableValue>>, RuntimeError> {
        PocUniverseState::sample_field_batch(self, field_id, scale, locations)
    }

    fn apply(&mut self, command: RuntimeCommand) -> Result<RuntimeCommandOutcome, RuntimeError> {
        apply_command(self, command)
    }
}

impl UniverseState for PocUniverseState {
    type Error = RuntimeError;

    fn step(&mut self) -> Result<(), Self::Error> {
        self.runtime.run_schedule(Update);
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
        for &scale in self.definition.scale_domains() {
            let Some(masses) = self.point_masses(scale) else {
                continue;
            };
            let semantic = self.transition_state_at(scale).coordinator().clone();
            let history = self.history.entry(scale).or_default();
            history.push_back(trajectory_observation::Frame {
                simulation_time: semantic.provenance.simulation_time,
                segment_id: semantic.provenance.segment_id,
                model: semantic.active_model().identifier(),
                masses,
            });
            while history.len() > trajectory_observation::MAX_HISTORY_FRAMES {
                history.pop_front();
            }
        }
    }

    fn require_mass_phenomenon(
        &self,
        id: usf_core::phenomenon::PhenomenonId,
    ) -> Result<(), RuntimeError> {
        let is_point_mass = self.scale_domains().iter().any(|&scale| {
            self.point_masses(scale)
                .is_some_and(|bodies| bodies.iter().any(|body| body.id() == id))
        });
        if is_point_mass {
            Ok(())
        } else {
            Err(RuntimeError(format!(
                "unknown PointMass Phenomenon {}",
                id.get()
            )))
        }
    }

    fn semantic_state_at(&self, scale: PocScale) -> Option<OrbitalSemanticStateInstance> {
        crate::ecs_integration::orbital_semantic_state(self.runtime.world(), scale)
    }
}
