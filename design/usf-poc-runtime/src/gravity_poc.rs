use std::collections::VecDeque;

use crate::gravity_definition_runtime::GravityTransitionState;
use commands::apply as apply_command;
use observation::{computed_field_sample, phenomenon_snapshots, probe_position, scale_address};
use usf_bevy_runtime::{SpatialScale, Universe, UniverseSeed};
use usf_runtime_api::{
    ComputedFieldSample, FieldPhenomenonMembershipSnapshot, InspectableValue, ObservationContext,
    RuntimeCommand, RuntimeCommandOutcome, RuntimeError, SemanticStateSnapshot, UniverseDefinition,
    UniverseSnapshot, UniverseState,
};

#[path = "gravity_poc_commands.rs"]
mod commands;
#[path = "gravity_poc_field_integration.rs"]
mod field_integration;
#[path = "gravity_poc_observation.rs"]
mod observation;
#[path = "gravity_poc_trajectory.rs"]
mod trajectory;

use usf::field::FieldId;
use usf_poc::fields::{mass::MassField, relations::FieldPhenomenonRelations};
use usf_poc::orbital::{
    ActiveModel, ORBITAL_STATE_INSTANCE_ID, OrbitalCoordinator, OrbitalSemanticStateInstance,
};
use usf_poc::{
    definition::GravityDefinition,
    fields::gravity::GravitationalField,
    gravity::{GravitySettings, PointMass},
    phenomena::{PointMassPhenomenon, PointMassState, UNIVERSE_ID},
};

use crate::{
    POINT_MASS_SCALE,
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
        let initial_anchored_masses = definition.initial_anchored_masses().to_vec();
        let next_phenomenon_id = initial_masses
            .iter()
            .map(|body| body.id().get())
            .chain(initial_anchored_masses.iter().map(|body| body.id().get()))
            .max()
            .unwrap_or(0)
            .saturating_add(1);
        let universe = create_universe(
            seed,
            settings,
            initial_masses.clone(),
            initial_anchored_masses.clone(),
            definition.field_relations().clone(),
            definition.orbital_classifier(),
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
            self.definition.initial_anchored_masses().to_vec(),
            self.definition.field_relations().clone(),
            self.definition.orbital_classifier(),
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
            .map(|phenomena| phenomena.to_vec())
    }

    fn anchored_masses(&self, scale: SpatialScale) -> Option<Vec<usf_poc::gravity::AnchoredMass>> {
        self.universe
            .phenomena::<usf_poc::phenomena::AnchoredMassState>(scale)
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
        let mass_field_id = FieldId::new(MassField::DEFINITION_ID);
        let gravity_field_id = FieldId::new(GravitationalField::DEFINITION_ID);
        let fields = selected_scale
            .into_iter()
            .flat_map(|scale| {
                let scale_label = scale.label().to_string();
                let mass = self
                    .universe
                    .field_instance::<MassField>(&mass_field_id, scale)
                    .map(|field| observation::mass_field_snapshot(field, &scale_label));
                let gravity = self
                    .universe
                    .field_instance::<GravitationalField>(&gravity_field_id, scale)
                    .map(|field| usf_runtime_api::FieldSnapshot {
                        id: field.id().as_str().into(),
                        scale: scale_label,
                        name: "Gravitational acceleration".into(),
                        representation: "Analytical Newtonian point-source field".into(),
                        address_type: std::any::type_name::<usf_poc::gravity::Vec3>().into(),
                        value_type: std::any::type_name::<usf_poc::gravity::Vec3>().into(),
                        entries: Vec::new(),
                    });
                [mass, gravity].into_iter().flatten()
            })
            .collect();
        let field_phenomenon_memberships = vec![FieldPhenomenonMembershipSnapshot {
            field_id: mass_field_id.as_str().into(),
            phenomenon_ids: field_relations
                .contributors(&mass_field_id)
                .into_iter()
                .flatten()
                .copied()
                .collect(),
            editable_phenomenon_type_ids: vec![
                usf_poc::phenomena::POINT_MASS_TYPE_ID.into(),
                usf_poc::phenomena::ANCHORED_MASS_TYPE_ID.into(),
            ],
        }];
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
        let current_anchored = self
            .anchored_masses(POINT_MASS_SCALE)
            .expect("the Gravity POC installs AnchoredMass Phenomena at Scale 0");
        let phenomena = phenomenon_snapshots(&current_masses, &current_anchored);
        let address = scale_address(context);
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
            field_phenomenon_memberships,
            semantic_states,
            phenomena,
            computed_field_samples,
            trajectories,
        }
    }

    fn step(&mut self) -> Result<(), RuntimeError> {
        self.universe
            .with_resource_mut::<GravityTransitionState, _>(|runtime| {
                runtime.step_error = None;
                runtime.pending_step = None;
            });
        self.universe.update();
        let (error, prepared) = self
            .universe
            .with_resource_mut::<GravityTransitionState, _>(|runtime| {
                (runtime.step_error.clone(), runtime.pending_step.take())
            });
        if let Some(error) = error {
            return Err(RuntimeError(error.to_string()));
        }
        let prepared = prepared
            .ok_or_else(|| RuntimeError("gravity evolution did not prepare a transition".into()))?;
        let relations = self.field_relations();
        self.publish_transition(
            prepared.masses,
            self.anchored_masses(POINT_MASS_SCALE)
                .expect("the Gravity POC installs AnchoredMass Phenomena at Scale 0"),
            prepared.semantic_state,
            prepared.coordinator,
            relations,
        )?;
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
            .is_some_and(|bodies| bodies.iter().any(|body| body.id() == id))
        {
            Ok(())
        } else {
            Err(RuntimeError(format!(
                "unknown PointMass Phenomenon {}",
                id.get()
            )))
        }
    }

    fn require_mass_field_contributor(
        &self,
        id: usf::phenomenon::PhenomenonId,
    ) -> Result<(), RuntimeError> {
        let is_point_mass = self
            .point_masses(POINT_MASS_SCALE)
            .is_some_and(|bodies| bodies.iter().any(|body| body.id() == id));
        let is_anchored = self
            .anchored_masses(POINT_MASS_SCALE)
            .is_some_and(|masses| masses.iter().any(|mass| mass.id() == id));
        if is_point_mass || is_anchored {
            Ok(())
        } else {
            Err(RuntimeError(format!(
                "unknown mass Field contributor Phenomenon {}",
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

    /// Validate and build every dependent Field before publishing one complete
    /// POC transition. After preflight, all writes are infallible in this
    /// single-threaded host call, so no rollback snapshots are needed.
    fn publish_transition(
        &mut self,
        masses: Vec<PointMass>,
        anchored_masses: Vec<usf_poc::gravity::AnchoredMass>,
        semantic_state: OrbitalSemanticStateInstance,
        coordinator: OrbitalCoordinator,
        field_relations: FieldPhenomenonRelations,
    ) -> Result<(), RuntimeError> {
        usf_poc::gravity::validate_point_masses(&masses)
            .map_err(|error| RuntimeError(format!("invalid PointMass state: {error:?}")))?;
        usf_poc::gravity::validate_anchored_masses(&anchored_masses)
            .map_err(|error| RuntimeError(format!("invalid AnchoredMass state: {error:?}")))?;
        if masses.iter().any(|mass| {
            anchored_masses
                .iter()
                .any(|anchored| anchored.id() == mass.id())
        }) {
            return Err(RuntimeError(
                "PointMass and AnchoredMass Phenomena must have distinct identities".into(),
            ));
        }
        let current_anchored = self
            .anchored_masses(POINT_MASS_SCALE)
            .expect("the Gravity POC installs AnchoredMass Phenomena at Scale 0");
        if current_anchored
            .iter()
            .map(|mass| mass.id())
            .collect::<std::collections::BTreeSet<_>>()
            != anchored_masses.iter().map(|mass| mass.id()).collect()
        {
            return Err(RuntimeError(
                "runtime transitions must preserve the AnchoredMass identity set".into(),
            ));
        }
        let semantic_id = semantic_state.id().clone();
        if self
            .semantic_state()
            .is_none_or(|current| current.id() != &semantic_id)
        {
            return Err(RuntimeError(
                "orbital Semantic State is not installed".into(),
            ));
        }
        if !semantic_state
            .state()
            .is_coherent_with(semantic_state.subject())
        {
            return Err(RuntimeError(
                "orbital Semantic State has an inconsistent mode, subject, or orbit value".into(),
            ));
        }
        let fields = field_integration::prepare_field_instances(
            &self.universe,
            Some(&masses),
            Some(&anchored_masses),
            &field_relations,
            self.settings,
            semantic_state.state().active_model.clone(),
        )?;
        field_integration::validate_field_publication(&self.universe, &fields)?;

        // No operation below can fail after the semantic target and Field
        // representations have been checked against this unchanged Universe.
        assert!(
            self.universe
                .replace_semantic_state(POINT_MASS_SCALE, semantic_state)
        );
        self.universe
            .replace_phenomena::<PointMassState>(POINT_MASS_SCALE, masses);
        self.universe
            .replace_phenomena::<usf_poc::phenomena::AnchoredMassState>(
                POINT_MASS_SCALE,
                anchored_masses,
            );
        self.universe
            .with_resource_mut::<GravityTransitionState, _>(|runtime| {
                runtime.coordinator = coordinator;
                runtime.field_relations = field_relations;
            });
        field_integration::publish_field_instances(&mut self.universe, fields);
        Ok(())
    }

    fn validate_and_replace(
        &mut self,
        candidate: Vec<PointMass>,
        candidate_anchored: Vec<usf_poc::gravity::AnchoredMass>,
        next_field_relations: FieldPhenomenonRelations,
    ) -> Result<(), RuntimeError> {
        let (mut coordinator, current_field_relations) = self
            .universe
            .with_resource::<GravityTransitionState, _>(|runtime| {
                (runtime.coordinator.clone(), runtime.field_relations.clone())
            });
        let mut semantic_state = self
            .semantic_state()
            .expect("the Gravity POC installs its orbital Semantic State");
        let current_masses = self
            .point_masses(POINT_MASS_SCALE)
            .expect("the Gravity POC installs PointMass Phenomena at Scale 0");
        let current_anchored = self
            .anchored_masses(POINT_MASS_SCALE)
            .expect("the Gravity POC installs AnchoredMass Phenomena at Scale 0");
        let current_sources = field_integration::influencing_mass_sources(
            &current_masses,
            &current_anchored,
            &current_field_relations,
        );
        let next_sources = field_integration::influencing_mass_sources(
            &candidate,
            &candidate_anchored,
            &next_field_relations,
        );
        if current_sources == next_sources {
            // Edits to non-sources cannot alter gravity or the classifier's
            // evidence in either evolution regime.
        } else if semantic_state.state().active_model == ActiveModel::KeplerTwoBody
            && next_sources.len() > 2
            && semantic_state.subject().pair().is_some_and(|pair| {
                next_sources.iter().any(|body| body.id() == pair.first)
                    && next_sources.iter().any(|body| body.id() == pair.second)
            })
        {
            coordinator.note_external_bodies_added(
                &mut semantic_state,
                &next_sources,
                self.settings.gravitational_constant,
            );
        } else {
            coordinator
                .reset_for_discontinuity(&mut semantic_state, "mass Field source Phenomena edited");
        }
        self.publish_transition(
            candidate,
            candidate_anchored,
            semantic_state,
            coordinator,
            next_field_relations,
        )?;
        self.record_current_state();
        Ok(())
    }
}

fn create_universe(
    seed: u64,
    settings: GravitySettings,
    initial_masses: Vec<PointMassPhenomenon>,
    initial_anchored_masses: Vec<usf_poc::phenomena::AnchoredMassPhenomenon>,
    field_relations: FieldPhenomenonRelations,
    orbital_classifier: usf_poc::orbital::OrbitalClassifierDefinition,
) -> Universe {
    Universe::create(
        move |definition| {
            definition.set_spatial_scale_traversal((0..=35).rev().map(SpatialScale::new));
            crate::composition::register(
                definition,
                settings,
                initial_masses,
                initial_anchored_masses,
                field_relations,
                orbital_classifier,
            );
        },
        UniverseSeed(seed),
    )
}
