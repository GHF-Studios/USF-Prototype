use std::collections::VecDeque;

use crate::gravity_definition_runtime::GravityTransitionState;
use commands::apply as apply_command;
use observation::{computed_field_sample, phenomenon_snapshots, probe_position, scale_address};
use usf_bevy_runtime::{SpatialScale, Universe, UniverseSeed};
use usf_runtime_api::{
    ComputedFieldSample, InspectableValue, ObservationContext, RuntimeCommand,
    RuntimeCommandOutcome, RuntimeError, SemanticStateSnapshot, UniverseDefinition,
    UniverseSnapshot, UniverseState,
};

#[path = "gravity_poc_commands.rs"]
mod commands;
#[path = "gravity_poc_observation.rs"]
mod observation;
#[path = "gravity_poc_trajectory.rs"]
mod trajectory;

use usf::field::FieldId;
use usf_poc::fields::{mass::MassField, relations::FieldPhenomenonRelations};
use usf_poc::gravity_field_integration::{
    mass_field_from_point_masses, mass_field_sources, point_mass_gravity_field,
    unsoftened_point_mass_gravity_field,
};
use usf_poc::orbital::{ActiveModel, ORBITAL_STATE_INSTANCE_ID, OrbitalSemanticStateInstance};
use usf_poc::{
    definition::GravityDefinition,
    fields::gravity::GravitationalField,
    gravity::{GravitySettings, PointMass},
    phenomena::{PointMassPhenomenon, PointMassState, UNIVERSE_ID},
};

use crate::{
    POINT_MASS_SCALE,
    gravity_poc_phenomenon_integration::{point_mass_phenomenon, point_mass_snapshot},
    inventory::definition_inventory,
    orbital_inspection::{ORBITAL_STATE_DEFINITION_ID, orbital_semantic_state_value},
};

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
    fn inventory(&self) -> usf_runtime_api::definition::DefinitionInventory {
        definition_inventory()
    }

    fn instantiate(&self, seed: u64) -> Box<dyn UniverseState> {
        Box::new(GravityState::new(seed, self.definition.clone()))
    }
}

struct GravityState {
    seed: u64,
    settings: GravitySettings,
    definition: GravityDefinition,
    universe: Universe,
    update_count: u64,
    next_phenomenon_id: u64,
    history: VecDeque<trajectory::Frame>,
}

impl GravityState {
    fn new(seed: u64, definition: GravityDefinition) -> Self {
        let settings = definition.settings();
        let initial_masses = definition.initial_masses().to_vec();
        let next_phenomenon_id = initial_masses
            .iter()
            .map(|body| body.id().get())
            .max()
            .unwrap_or(0)
            .saturating_add(1);
        let universe = create_universe(
            seed,
            settings,
            initial_masses.clone(),
            definition.field_relations().clone(),
        );
        Self {
            seed,
            settings,
            definition,
            universe,
            update_count: 0,
            next_phenomenon_id,
            history: VecDeque::new(),
        }
    }

    fn restart(&mut self) {
        self.universe = create_universe(
            self.seed,
            self.settings,
            self.definition.initial_masses().to_vec(),
            self.definition.field_relations().clone(),
        );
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

    fn point_masses(&self, scale: SpatialScale) -> Option<Vec<PointMass>> {
        self.universe
            .phenomena::<PointMassState>(scale)
            .map(|phenomena| phenomena.iter().map(point_mass_snapshot).collect())
    }
}

impl UniverseState for GravityState {
    fn observe(&self, context: &ObservationContext) -> UniverseSnapshot {
        let scales: Vec<_> = self
            .universe
            .spatial_scales()
            .iter()
            .map(|scale| scale.label().to_string())
            .collect();
        let selected_scale = Self::selected_scale(context);
        let (semantic, field_relations) =
            self.universe
                .with_resource::<GravityTransitionState, _>(|runtime| {
                    (runtime.coordinator.clone(), runtime.field_relations.clone())
                });
        let semantic_state = self
            .semantic_state()
            .expect("the Gravity POC installs its orbital Semantic State");
        let fields = vec![];
        let semantic_states = vec![SemanticStateSnapshot {
            id: semantic_state.id().clone(),
            definition_id: ORBITAL_STATE_DEFINITION_ID.into(),
            subject_ids: semantic_state
                .subject()
                .pair()
                .map(|pair| vec![pair.first, pair.second])
                .unwrap_or_else(|| vec![UNIVERSE_ID]),
            value: orbital_semantic_state_value(&semantic_state),
        }];
        let current_masses = self
            .point_masses(POINT_MASS_SCALE)
            .expect("the Gravity POC installs PointMass Phenomena at Scale 0");
        let phenomena = phenomenon_snapshots(&current_masses);
        let address = scale_address(context);
        let mass_field_id = FieldId::new(MassField::DEFINITION_ID);
        let gravity_field_id = FieldId::new(GravitationalField::DEFINITION_ID);
        let mass_field = selected_scale
            .and_then(|scale| {
                self.universe
                    .field_instance::<MassField>(&mass_field_id, scale)
            })
            .ok_or_else(|| format!("no mass Field representation at scale `{address}`"));
        let field = selected_scale
            .and_then(|scale| {
                self.universe
                    .field_instance::<GravitationalField>(&gravity_field_id, scale)
            })
            .ok_or_else(|| format!("no gravity Field representation at scale `{address}`"));
        let center = probe_position(&context.location);
        let mut computed_field_samples = Vec::with_capacity(context.field_probes.len() + 1);
        computed_field_samples.push(computed_field_sample(
            &field,
            &address,
            context.location.clone(),
            center,
            None,
        ));
        computed_field_samples.extend(context.field_probes.iter().map(|probe| {
            computed_field_sample(
                &field,
                &address,
                probe.location.clone(),
                probe_position(&probe.location),
                Some(probe.id),
            )
        }));
        let mass_field_id = mass_field
            .as_ref()
            .map_or(MassField::DEFINITION_ID, |field| field.id().as_str())
            .to_owned();
        for (probe_id, location) in std::iter::once((None, &context.location)).chain(
            context
                .field_probes
                .iter()
                .map(|probe| (Some(probe.id), &probe.location)),
        ) {
            use usf::field::FieldRead;
            let result = probe_position(location)
                .map_err(|error| format!("{error:?}"))
                .and_then(|position| {
                    mass_field
                        .as_ref()
                        .map_err(Clone::clone)?
                        .sample(&position)
                        .map_err(|error| format!("{error:?}"))
                })
                .and_then(|sample| sample.ok_or_else(|| "missing mass sample".into()))
                .map(InspectableValue::Scalar);
            computed_field_samples.push(ComputedFieldSample {
                field_id: mass_field_id.clone(),
                source_field_id: None,
                field_name: "Mass".into(),
                description:
                    "Exact scalar point-source mass from Phenomena; zero away from sources.".into(),
                address: address.clone(),
                location: location.clone(),
                probe_id,
                result,
            });
        }
        let status = self
            .universe
            .with_resource::<GravityTransitionState, _>(|runtime| {
                runtime.step_error.as_ref().map_or_else(
                    || {
                        format!(
                            "Ready · {} · perturbation ratio {:.3e}",
                            semantic.diagnostics.reason, semantic.diagnostics.perturbation_ratio
                        )
                    },
                    |error| format!("Simulation step failed: {error}"),
                )
            });

        let trajectories = trajectory::snapshots(
            &self.history,
            &current_masses,
            self.settings,
            &semantic,
            &semantic_state,
            &field_relations,
        );
        UniverseSnapshot {
            seed: self.seed,
            update_count: self.update_count,
            status,
            scales,
            fields,
            semantic_states,
            phenomena,
            computed_field_samples,
            trajectories,
        }
    }

    fn step(&mut self) -> Result<(), RuntimeError> {
        self.universe
            .with_resource_mut::<GravityTransitionState, _>(|runtime| runtime.step_error = None);
        let previous_masses = self
            .point_masses(POINT_MASS_SCALE)
            .expect("the Gravity POC installs PointMass Phenomena at Scale 0");
        let previous_semantic_state = self
            .semantic_state()
            .expect("the Gravity POC installs its orbital Semantic State");
        let previous_transition = self
            .universe
            .with_resource::<GravityTransitionState, _>(Clone::clone);
        self.universe.update();
        if let Err(error) = self.synchronize_field_instances() {
            self.universe.replace_phenomena::<PointMassState>(
                previous_masses
                    .into_iter()
                    .map(point_mass_phenomenon)
                    .collect(),
            );
            assert!(
                self.universe
                    .replace_semantic_state(POINT_MASS_SCALE, previous_semantic_state)
            );
            self.universe
                .with_resource_mut::<GravityTransitionState, _>(|runtime| {
                    *runtime = previous_transition;
                });
            return Err(error);
        }
        if let Some(error) = self
            .universe
            .with_resource::<GravityTransitionState, _>(|runtime| runtime.step_error.clone())
        {
            return Err(RuntimeError(error.to_string()));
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
        let semantic = self
            .universe
            .with_resource::<GravityTransitionState, _>(|runtime| runtime.coordinator.clone());
        let semantic_state = self
            .semantic_state()
            .expect("the Gravity POC installs its orbital Semantic State");
        self.history.push_back(trajectory::Frame {
            simulation_time: semantic.provenance.simulation_time,
            segment_id: semantic.provenance.segment_id,
            model: semantic.model_label(&semantic_state),
            masses,
        });
        while self.history.len() > trajectory::MAX_HISTORY_FRAMES {
            self.history.pop_front();
        }
    }

    fn require_point_mass(&self, id: usf::phenomenon::PhenomenonId) -> Result<(), RuntimeError> {
        if self
            .point_masses(POINT_MASS_SCALE)
            .is_some_and(|bodies| bodies.iter().any(|body| body.phenomenon == id))
        {
            Ok(())
        } else {
            Err(RuntimeError(format!(
                "unknown PointMass Phenomenon {}",
                id.get()
            )))
        }
    }

    fn field_relations(&self) -> FieldPhenomenonRelations {
        self.universe
            .with_resource::<GravityTransitionState, _>(|runtime| runtime.field_relations.clone())
    }

    fn semantic_state(&self) -> Option<OrbitalSemanticStateInstance> {
        self.universe
            .semantic_state(
                &usf::semantic_state::SemanticStateId::new(ORBITAL_STATE_INSTANCE_ID),
                POINT_MASS_SCALE,
            )
            .cloned()
    }

    fn synchronize_field_instances(&mut self) -> Result<(), RuntimeError> {
        let relations = self
            .universe
            .with_resource::<GravityTransitionState, _>(|runtime| runtime.field_relations.clone());
        let semantic_state = self
            .semantic_state()
            .expect("the Gravity POC installs its orbital Semantic State");
        let active_model = semantic_state.state().active_model.clone();
        let scales = self.universe.spatial_scales().to_vec();
        let mut next_fields = Vec::with_capacity(scales.len());
        for scale in scales {
            let masses = self.point_masses(scale).unwrap_or_default();
            let sources = mass_field_sources(&masses, &relations);
            let mass_field = mass_field_from_point_masses(&sources)
                .map_err(|error| RuntimeError(format!("mass Field update failed: {error:?}")))?;
            let gravity_field = if scale == POINT_MASS_SCALE
                && active_model == ActiveModel::KeplerTwoBody
            {
                unsoftened_point_mass_gravity_field(&sources, self.settings.gravitational_constant)
            } else {
                point_mass_gravity_field(&sources, self.settings)
            }
            .map_err(|error| RuntimeError(format!("gravity Field update failed: {error:?}")))?;
            next_fields.push((scale, mass_field, gravity_field));
        }

        for (scale, _, _) in &next_fields {
            if !self.universe.can_upsert_field_instance::<MassField>(
                &FieldId::new(MassField::DEFINITION_ID),
                *scale,
            ) || !self
                .universe
                .can_upsert_field_instance::<GravitationalField>(
                    &FieldId::new(GravitationalField::DEFINITION_ID),
                    *scale,
                )
            {
                return Err(RuntimeError(format!(
                    "Field representation type changed at scale {}",
                    scale.label()
                )));
            }
        }

        for (scale, mass_field, gravity_field) in next_fields {
            assert!(self.universe.upsert_field_instance(scale, mass_field));
            assert!(self.universe.upsert_field_instance(scale, gravity_field));
        }
        Ok(())
    }

    fn validate_and_replace(
        &mut self,
        candidate: Vec<PointMass>,
        next_field_relations: FieldPhenomenonRelations,
    ) -> Result<(), RuntimeError> {
        usf_poc::gravity::step_masses(&candidate, self.settings)
            .map_err(|error| RuntimeError(format!("invalid PointMass state: {error:?}")))?;
        let (mut coordinator, current_field_relations) = self
            .universe
            .with_resource::<GravityTransitionState, _>(|runtime| {
                (runtime.coordinator.clone(), runtime.field_relations.clone())
            });
        let mut semantic_state = self
            .semantic_state()
            .expect("the Gravity POC installs its orbital Semantic State");
        let previous_semantic_state = semantic_state.clone();
        let previous_coordinator = coordinator.clone();
        let current_masses = self
            .point_masses(POINT_MASS_SCALE)
            .expect("the Gravity POC installs PointMass Phenomena at Scale 0");
        let current_sources = influencing_mass_sources(&current_masses, &current_field_relations);
        let next_sources = influencing_mass_sources(&candidate, &next_field_relations);
        if current_sources == next_sources {
            // Edits to non-sources cannot alter gravity or the classifier's
            // evidence in either evolution regime.
        } else if semantic_state.state().active_model == ActiveModel::KeplerTwoBody
            && next_sources.len() > 2
            && semantic_state.subject().pair().is_some_and(|pair| {
                next_sources
                    .iter()
                    .any(|body| body.phenomenon == pair.first)
                    && next_sources
                        .iter()
                        .any(|body| body.phenomenon == pair.second)
            })
        {
            coordinator.note_external_bodies_added(
                &mut semantic_state,
                &next_sources,
                self.settings.gravitational_constant,
            );
        } else {
            coordinator.reset_for_discontinuity(&mut semantic_state, "PointMass Phenomena edited");
        }
        if !self
            .universe
            .replace_semantic_state(POINT_MASS_SCALE, semantic_state)
        {
            return Err(RuntimeError(
                "orbital Semantic State is not installed".into(),
            ));
        }
        self.universe.replace_phenomena::<PointMassState>(
            candidate.into_iter().map(point_mass_phenomenon).collect(),
        );
        self.universe
            .with_resource_mut::<GravityTransitionState, _>(|runtime| {
                runtime.coordinator = coordinator;
                runtime.field_relations = next_field_relations;
            });
        if let Err(error) = self.synchronize_field_instances() {
            self.universe.replace_phenomena::<PointMassState>(
                current_masses
                    .into_iter()
                    .map(point_mass_phenomenon)
                    .collect(),
            );
            assert!(
                self.universe
                    .replace_semantic_state(POINT_MASS_SCALE, previous_semantic_state)
            );
            self.universe
                .with_resource_mut::<GravityTransitionState, _>(|runtime| {
                    runtime.coordinator = previous_coordinator;
                    runtime.field_relations = current_field_relations;
                });
            return Err(error);
        }
        self.record_current_state();
        Ok(())
    }
}

fn influencing_mass_sources(
    masses: &[PointMass],
    relations: &FieldPhenomenonRelations,
) -> Vec<PointMass> {
    mass_field_sources(masses, relations)
        .into_iter()
        .filter(|mass| mass.mass > 0.0)
        .collect()
}

fn create_universe(
    seed: u64,
    settings: GravitySettings,
    initial_masses: Vec<PointMassPhenomenon>,
    field_relations: FieldPhenomenonRelations,
) -> Universe {
    Universe::create(
        move |definition| {
            definition.set_spatial_scale_traversal((0..=35).rev().map(SpatialScale::new));
            crate::composition::register(definition, settings, initial_masses, field_relations);
        },
        UniverseSeed(seed),
    )
}
