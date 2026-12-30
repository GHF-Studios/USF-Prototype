use std::collections::{BTreeMap, VecDeque};

use usf_app::{App, Update};
use usf_core::runtime::{ObservationContext, RuntimeError, ScaleSelection};
use usf_core::{UniverseDefinition, UniverseState};
use usf_ecs::semantic::UniverseComposition;

#[path = "poc_universe_state/access.rs"]
mod access;
#[path = "commands.rs"]
mod commands;
#[path = "cube.rs"]
pub(crate) mod cube_runtime;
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
    usf_content::universes::poc::{PocScale, PocUniverseDefinition},
};

fn create_runtime(seed: u64, definition: PocUniverseDefinition) -> App {
    let mut app = App::new();
    definition
        .install(seed, &mut app.world_mut())
        .expect("validated POC composition installs into a fresh USF App");
    if definition.gravity_scale_domains().next().is_some() {
        crate::ecs_integration::register(&mut app);
    }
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
    app: App,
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
            app: runtime,
            update_count: 0,
            next_phenomenon_id,
            history: BTreeMap::new(),
        }
    }

    fn restart(&mut self) {
        self.app = create_runtime(self.seed, self.definition.clone());
        self.update_count = 0;
        self.next_phenomenon_id = next_phenomenon_id(&self.definition);
        self.history.clear();
    }

    fn selected_scale(&self, context: &ObservationContext) -> Option<PocScale> {
        let label = match &context.scale {
            ScaleSelection::Specific(value) => value.parse::<i32>().ok()?,
            ScaleSelection::Default => self.definition.default_scale().label(),
            ScaleSelection::All => return None,
        };
        let scale = PocScale::new(label);
        self.definition.scale_domain(scale).map(|_| scale)
    }

    fn point_masses(&self, scale: PocScale) -> Option<Vec<PointMassBody>> {
        self.definition
            .scale_content(scale)
            .map(|_| crate::ecs_integration::point_masses_from_semantics(self.app.world(), scale))
    }

    fn mass_procedures(
        &self,
        scale: PocScale,
    ) -> Option<Vec<crate::usf_content::fields::mass::MassContribution>> {
        self.definition.scale_content(scale).map(|_| {
            crate::ecs_integration::current_mass_procedures(&self.app.world(), scale)
                .expect("an installed POC gravity scale has an accepted Mass Field")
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
        self.definition.gravity_scale_domains().find(|&scale| {
            self.semantic_state_at(scale)
                .is_some_and(|state| state.id() == id)
        })
    }

    fn transition_state_at(&self, scale: PocScale) -> PocTransitionState {
        crate::ecs_integration::transition_state_at(&self.app, scale)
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
        self.publish_transition(scale, prepared)
    }

    fn set_orbital_elements(
        &mut self,
        scale: PocScale,
        elements: crate::usf_content::semantic_states::orbit::OrbitalElements,
    ) -> Result<(), RuntimeError> {
        let semantic = self
            .semantic_state_at(scale)
            .expect("validated orbital Semantic State is installed");
        let masses = self
            .point_masses(scale)
            .expect("validated orbital Semantic State scale is installed");
        let prepared = self
            .transition_state_at(scale)
            .prepare_element_edit(&masses, &semantic, elements)
            .map_err(|error| RuntimeError(error.to_string()))?;
        self.publish_transition(scale, prepared)?;
        Ok(())
    }

    fn publish_transition(
        &mut self,
        scale: PocScale,
        prepared: crate::runtime::transition::PreparedPocTransition,
    ) -> Result<(), RuntimeError> {
        crate::ecs_integration::publish_transition(&mut self.app, scale, prepared)
            .map_err(|error| RuntimeError(error.to_string()))?;
        self.record_current_state();
        Ok(())
    }
}

fn next_phenomenon_id(definition: &PocUniverseDefinition) -> u64 {
    let gravity_max = definition
        .scale_domains()
        .iter()
        .flat_map(|&scale| definition.initial_mass_procedures_at(scale))
        .map(|procedure| procedure.identity.get())
        .max()
        .unwrap_or(0);
    let geometry_max = definition
        .content()
        .geometry
        .iter()
        .map(|geometry| geometry.root.phenomenon.get())
        .max()
        .unwrap_or(0);
    gravity_max.max(geometry_max).saturating_add(1)
}

impl UniverseState for PocUniverseState {
    type Error = RuntimeError;

    fn step(&mut self) -> Result<(), Self::Error> {
        self.app.run_schedule(Update);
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
        crate::ecs_integration::orbital_semantic_state(self.app.world(), scale)
    }
}
