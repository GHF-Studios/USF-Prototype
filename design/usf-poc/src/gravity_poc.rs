use std::collections::VecDeque;

use usf_runtime_api::{
    ComputedFieldSample, InspectableValue, ObservationContext, PhenomenonPropertyValue,
    RuntimeCommand, RuntimeCommandOutcome, RuntimeError, SemanticStateSnapshot, UniverseDefinition,
    UniverseSnapshot, UniverseState,
};

#[path = "gravity_poc_commands.rs"]
mod commands;
#[path = "gravity_poc_observation.rs"]
mod observation;
#[path = "gravity_poc_trajectory.rs"]
mod trajectory;

use crate::fields::relations::FieldPhenomenonRelations;
use crate::gravity_field_integration::{mass_field_from_point_masses, point_mass_gravity_field};
use crate::gravity_poc_phenomenon_integration::{point_mass_phenomenon, point_mass_snapshot};
use crate::orbital::{orbital_semantic_state_value, ORBITAL_STATE_DEFINITION_ID};
use crate::{
    definition,
    definition::gravity::GravityTransitionState,
    gravity::{GravitySettings, PointMass},
    phenomena::{PointMassPhenomenon, PointMassState},
    runtime::{SpatialScale, Universe, UniverseSeed},
};
use commands::{parse_orbital_elements, parse_point_mass_properties};
use observation::{
    computed_field_sample, phenomenon_snapshots, point_mass_properties, probe_position,
    scale_address,
};
use usf::field::FieldId;

/// The gravity UniverseDefinition shipped by this POC.
#[derive(Clone, Debug)]
pub struct GravityPoc {
    definition: definition::GravityDefinition,
}

impl GravityPoc {
    pub fn new(definition: definition::GravityDefinition) -> Self {
        Self { definition }
    }

    pub fn definition(&self) -> &definition::GravityDefinition {
        &self.definition
    }
}

impl Default for GravityPoc {
    fn default() -> Self {
        Self::new(definition::GravityDefinition::default())
    }
}

/// Selects the statically linked gravity POC content through the Core contract.
pub fn gravity_poc() -> GravityPoc {
    GravityPoc::default()
}

impl UniverseDefinition for GravityPoc {
    fn inventory(&self) -> usf_runtime_api::definition::DefinitionInventory {
        self.definition.inventory()
    }

    fn instantiate(&self, seed: u64) -> Box<dyn UniverseState> {
        Box::new(GravityState::new(seed, self.definition.clone()))
    }
}

struct GravityState {
    seed: u64,
    settings: GravitySettings,
    definition: definition::GravityDefinition,
    universe: Universe,
    update_count: u64,
    next_phenomenon_id: u64,
    history: VecDeque<trajectory::Frame>,
}

impl GravityState {
    fn new(seed: u64, definition: definition::GravityDefinition) -> Self {
        let settings = definition.settings;
        let initial_masses = definition.initial_masses.clone();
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
            definition.field_relations.clone(),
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
            self.definition.initial_masses.clone(),
            self.definition.field_relations.clone(),
        );
        self.update_count = 0;
        self.history.clear();
    }

    fn selected_scale(context: &ObservationContext) -> Option<SpatialScale> {
        let index = match context.scale.as_deref() {
            Some(value) => value.parse::<i32>().ok()?,
            None => definition::POINT_MASS_SCALE.index(),
        };
        Some(SpatialScale::new(index))
    }

    fn point_masses(&self, scale: SpatialScale) -> Option<Vec<PointMass>> {
        self.universe
            .phenomena::<PointMassState>(scale)
            .map(|phenomena| phenomena.iter().map(point_mass_snapshot).collect())
    }
}

impl UniverseState for GravityState {
    fn observe(&self, context: &ObservationContext) -> UniverseSnapshot {
        let scale_range = self.universe.spatial_scale_indices();
        let scales: Vec<_> = scale_range.clone().map(|scale| scale.to_string()).collect();
        let selected_scale = Self::selected_scale(context);
        let (semantic, field_relations) =
            self.universe
                .with_resource::<GravityTransitionState, _>(|runtime| {
                    (runtime.coordinator.clone(), runtime.field_relations.clone())
                });
        let fields = vec![];
        let semantic_states = vec![SemanticStateSnapshot {
            id: semantic.state.id().clone(),
            definition_id: ORBITAL_STATE_DEFINITION_ID.into(),
            subject_ids: semantic
                .state
                .state()
                .pair
                .map(|pair| vec![pair.first, pair.second])
                .unwrap_or_default(),
            value: orbital_semantic_state_value(&semantic.state),
        }];
        let current_masses = self
            .point_masses(definition::POINT_MASS_SCALE)
            .expect("the Gravity POC installs PointMass Phenomena at Scale 0");
        let phenomena = phenomenon_snapshots(&current_masses);
        let address = scale_address(context);
        let selected_masses = selected_scale.and_then(|scale| self.point_masses(scale));
        let field_sources = selected_masses
            .as_deref()
            .map(|masses| mass_field_sources(masses, &field_relations));
        let exact_pair = selected_scale == Some(definition::POINT_MASS_SCALE)
            && semantic.state.state().active_model == crate::orbital::ActiveModel::KeplerTwoBody;
        let field = field_sources
            .as_deref()
            .ok_or_else(|| format!("no PointMass Phenomena at scale `{address}`"))
            .and_then(|masses| {
                point_mass_gravity_field(masses, self.settings)
                    .map_err(|error| format!("{error:?}"))
            });
        let center = probe_position(&context.location);
        let mut computed_field_samples = Vec::with_capacity(context.field_probes.len() + 1);
        computed_field_samples.push(computed_field_sample(
            &field,
            field_sources.as_deref(),
            exact_pair,
            self.settings.gravitational_constant,
            &address,
            context.location.clone(),
            center,
            None,
        ));
        computed_field_samples.extend(context.field_probes.iter().map(|probe| {
            computed_field_sample(
                &field,
                field_sources.as_deref(),
                exact_pair,
                self.settings.gravitational_constant,
                &address,
                probe.location.clone(),
                probe_position(&probe.location),
                Some(probe.id),
            )
        }));
        let mass_field = field_sources
            .as_deref()
            .ok_or_else(|| format!("no PointMass Phenomena at scale `{address}`"))
            .and_then(|masses| {
                mass_field_from_point_masses(masses).map_err(|error| format!("{error:?}"))
            });
        let mass_field_id = mass_field
            .as_ref()
            .map_or(definition::MASS_ID, |field| field.id().as_str())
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
        self.universe.update();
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
        match command {
            RuntimeCommand::SetPhenomenonProperty {
                phenomenon_id,
                property_id,
                value,
            } => {
                self.require_point_mass(phenomenon_id)?;
                let mut candidate = self
                    .point_masses(definition::POINT_MASS_SCALE)
                    .unwrap()
                    .to_vec();
                let field_relations = self.field_relations();
                let body = candidate
                    .iter_mut()
                    .find(|body| body.phenomenon == phenomenon_id)
                    .unwrap();
                let mut properties = point_mass_properties(body);
                let property = properties
                    .iter_mut()
                    .find(|p| p.id == property_id)
                    .ok_or_else(|| {
                        RuntimeError(format!("unknown PointMass property `{property_id}`"))
                    })?;
                property.value = value;
                *body = parse_point_mass_properties(
                    phenomenon_id,
                    properties
                        .into_iter()
                        .map(|p| PhenomenonPropertyValue {
                            id: p.id,
                            value: p.value,
                        })
                        .collect(),
                )?;
                self.validate_and_replace(candidate, field_relations)?;
                Ok(RuntimeCommandOutcome::Applied)
            }
            RuntimeCommand::CreatePhenomenon {
                type_id,
                properties,
            } => {
                if type_id != crate::phenomena::POINT_MASS_TYPE_ID {
                    return Err(RuntimeError(format!("unknown Phenomenon type `{type_id}`")));
                }
                let id = crate::phenomena::PhenomenonId::new(self.next_phenomenon_id);
                let next_id = self
                    .next_phenomenon_id
                    .checked_add(1)
                    .ok_or_else(|| RuntimeError("Phenomenon ID space exhausted".into()))?;
                let body = parse_point_mass_properties(id, properties)?;
                let mut candidate = self
                    .point_masses(definition::POINT_MASS_SCALE)
                    .unwrap()
                    .to_vec();
                candidate.push(body);
                let mut field_relations = self.field_relations();
                field_relations.set(FieldId::new(definition::MASS_ID), id, true);
                self.validate_and_replace(candidate, field_relations)?;
                self.next_phenomenon_id = next_id;
                Ok(RuntimeCommandOutcome::PhenomenonCreated(id))
            }
            RuntimeCommand::RemovePhenomenon { phenomenon_id } => {
                self.require_point_mass(phenomenon_id)?;
                if crate::phenomena::is_permanent(phenomenon_id) {
                    return Err(RuntimeError(
                        "Mass A and Mass B are permanent Phenomena".into(),
                    ));
                }
                let candidate = self
                    .point_masses(definition::POINT_MASS_SCALE)
                    .unwrap()
                    .iter()
                    .copied()
                    .filter(|body| body.phenomenon != phenomenon_id)
                    .collect();
                let mut field_relations = self.field_relations();
                field_relations.remove_phenomenon(phenomenon_id);
                self.validate_and_replace(candidate, field_relations)?;
                Ok(RuntimeCommandOutcome::Applied)
            }
            RuntimeCommand::SetSemanticStateValue {
                semantic_state_id,
                subject_ids,
                value,
            } => {
                let semantic =
                    self.universe
                        .with_resource::<GravityTransitionState, _>(|runtime| {
                            (runtime.coordinator.clone(), runtime.field_relations.clone())
                        });
                let (semantic, field_relations) = semantic;
                if semantic_state_id != *semantic.state.id() {
                    return Err(RuntimeError(format!(
                        "semantic state instance `{}` is not editable",
                        semantic_state_id.as_str()
                    )));
                }
                let elements = parse_orbital_elements(value)?;
                let masses = self
                    .point_masses(definition::POINT_MASS_SCALE)
                    .unwrap()
                    .to_vec();
                let expected_subjects = semantic
                    .state
                    .state()
                    .pair
                    .map(|pair| vec![pair.first, pair.second])
                    .unwrap_or_default();
                if subject_ids != expected_subjects || subject_ids.is_empty() {
                    return Err(RuntimeError(
                        "orbital semantic state edit subjects do not match the active pair".into(),
                    ));
                }
                let sources = mass_field_sources(&masses, &field_relations);
                let prepared = semantic
                    .prepare_element_edit(&masses, &sources, self.settings, elements)
                    .map_err(|error| RuntimeError(error.to_string()))?;
                self.universe.replace_phenomena::<PointMassState>(
                    prepared
                        .masses
                        .into_iter()
                        .map(point_mass_phenomenon)
                        .collect(),
                );
                self.universe
                    .with_resource_mut::<GravityTransitionState, _>(|runtime| {
                        runtime.coordinator = prepared.coordinator;
                    });
                self.record_current_state();
                Ok(RuntimeCommandOutcome::Applied)
            }
            RuntimeCommand::SetFieldValue { field_id, .. } => Err(RuntimeError(format!(
                "field `{field_id}` is not editable in this POC"
            ))),
            RuntimeCommand::SetFieldContributor {
                field_id,
                phenomenon_id,
                contributes,
            } => {
                self.require_point_mass(phenomenon_id)?;
                if field_id != definition::MASS_ID {
                    return Err(RuntimeError(format!(
                        "Field `{field_id}` does not accept PointMass contributors in this POC"
                    )));
                }
                let changed = self
                    .universe
                    .with_resource_mut::<GravityTransitionState, _>(|runtime| {
                        let changed = runtime.field_relations.set(
                            FieldId::new(field_id),
                            phenomenon_id,
                            contributes,
                        );
                        if changed {
                            runtime
                                .coordinator
                                .reset_for_discontinuity("Mass Field contributors changed");
                        }
                        changed
                    });
                if changed {
                    self.record_current_state();
                }
                Ok(RuntimeCommandOutcome::Applied)
            }
            RuntimeCommand::DuplicateSequenceItem { .. } => Err(RuntimeError(
                "PointMass duplication requires CreatePhenomenon with copied properties".into(),
            )),
        }
    }

    fn reset(&mut self) {
        self.restart();
    }
}

impl GravityState {
    fn record_current_state(&mut self) {
        let Some(masses) = self.point_masses(definition::POINT_MASS_SCALE) else {
            return;
        };
        let semantic = self
            .universe
            .with_resource::<GravityTransitionState, _>(|runtime| runtime.coordinator.clone());
        self.history.push_back(trajectory::Frame {
            simulation_time: semantic.provenance.simulation_time,
            segment_id: semantic.provenance.segment_id,
            model: semantic.model_label(),
            masses,
        });
        while self.history.len() > trajectory::MAX_HISTORY_FRAMES {
            self.history.pop_front();
        }
    }

    fn require_point_mass(&self, id: crate::phenomena::PhenomenonId) -> Result<(), RuntimeError> {
        if self
            .point_masses(definition::POINT_MASS_SCALE)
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

    fn validate_and_replace(
        &mut self,
        candidate: Vec<PointMass>,
        next_field_relations: FieldPhenomenonRelations,
    ) -> Result<(), RuntimeError> {
        crate::gravity::step_masses(&candidate, self.settings)
            .map_err(|error| RuntimeError(format!("invalid PointMass state: {error:?}")))?;
        let (semantic, current_field_relations) = self
            .universe
            .with_resource::<GravityTransitionState, _>(|runtime| {
                (runtime.coordinator.clone(), runtime.field_relations.clone())
            });
        let mut next_semantic = semantic;
        if next_semantic.state.state().active_model == crate::orbital::ActiveModel::KeplerTwoBody {
            let current_masses = self
                .point_masses(definition::POINT_MASS_SCALE)
                .expect("the Gravity POC installs PointMass Phenomena at Scale 0");
            let current_sources = mass_field_sources(&current_masses, &current_field_relations);
            let next_sources = mass_field_sources(&candidate, &next_field_relations);
            let pair_unchanged = next_semantic.state.state().pair.is_some_and(|pair| {
                current_masses
                    .iter()
                    .find(|body| body.phenomenon == pair.first)
                    == candidate.iter().find(|body| body.phenomenon == pair.first)
                    && current_masses
                        .iter()
                        .find(|body| body.phenomenon == pair.second)
                        == candidate.iter().find(|body| body.phenomenon == pair.second)
            });
            if current_sources == next_sources && pair_unchanged {
                // Edits to Phenomena outside the mass Field cannot change this
                // isolated pair's gravitational model or its semantic state.
            } else if next_sources.len() > 2
                && next_semantic.state.state().pair.is_some_and(|pair| {
                    next_sources
                        .iter()
                        .any(|body| body.phenomenon == pair.first)
                        && next_sources
                            .iter()
                            .any(|body| body.phenomenon == pair.second)
                })
            {
                next_semantic.note_external_bodies_added(
                    &next_sources,
                    self.settings.gravitational_constant,
                );
            } else {
                next_semantic.reset_for_discontinuity("PointMass Phenomena edited");
            }
        } else {
            next_semantic.reset_for_discontinuity("PointMass Phenomena edited");
        }
        self.universe.replace_phenomena::<PointMassState>(
            candidate.into_iter().map(point_mass_phenomenon).collect(),
        );
        self.universe
            .with_resource_mut::<GravityTransitionState, _>(|runtime| {
                runtime.coordinator = next_semantic;
                runtime.field_relations = next_field_relations;
            });
        self.record_current_state();
        Ok(())
    }
}

fn mass_field_sources(
    masses: &[PointMass],
    relations: &FieldPhenomenonRelations,
) -> Vec<PointMass> {
    let field_id = FieldId::new(definition::MASS_ID);
    let Some(contributors) = relations.contributors(&field_id) else {
        return Vec::new();
    };
    masses
        .iter()
        .filter(|mass| contributors.contains(&mass.phenomenon))
        .copied()
        .collect()
}

fn create_universe(
    seed: u64,
    settings: GravitySettings,
    initial_masses: Vec<PointMassPhenomenon>,
    field_relations: crate::fields::relations::FieldPhenomenonRelations,
) -> Universe {
    Universe::create(
        move |definition| definition::define(definition, settings, initial_masses, field_relations),
        UniverseSeed(seed),
    )
}
