//! Compare the same authored gravity definition through a plain Rust loop and
//! the Bevy-backed POC runtime. The shared physics and orbital coordinator
//! isolate host mapping, storage, and scheduling differences.

use std::collections::BTreeMap;

use usf::field::{FieldInstance, FieldRead};
use usf::{field::FieldId, kernel::Kernel, phenomenon::PhenomenonId};
use usf_poc::{
    definition::GravityDefinition,
    fields::{gravity::GravitationalField, mass::MassField, relations::FieldPhenomenonRelations},
    gravity::{GravitySettings, PointMass, Vec3},
    gravity_field_integration::mass_field_sources,
    kernels::gravity::{GravityFieldInputs, GravityKernel, UnsoftenedGravityFieldInputs},
    orbital::{OrbitalCoordinator, OrbitalSemanticStateInstance, initial_orbital_semantic_state},
    phenomena::{MASS_A_ID, MASS_B_ID, PointMassPhenomenon, PointMassState},
};
use usf_poc_runtime::{GravityPoc, orbital_semantic_state_value};
use usf_runtime_api::{
    FieldProbe, InspectableValue, ObservationContext, RuntimeError, UniverseDefinition,
};

const TICKS: usize = 240;
const TOLERANCE: f64 = 1.0e-10;

struct ReferenceRun {
    masses: Vec<PointMass>,
    coordinator: OrbitalCoordinator,
    semantic_state: OrbitalSemanticStateInstance,
    settings: GravitySettings,
    relations: FieldPhenomenonRelations,
}

impl ReferenceRun {
    fn from_definition(definition: &GravityDefinition) -> Self {
        Self {
            masses: definition
                .initial_masses()
                .iter()
                .map(|phenomenon| PointMass {
                    phenomenon: phenomenon.id(),
                    mass: phenomenon.state().mass,
                    position: phenomenon.state().position,
                    velocity: phenomenon.state().velocity,
                })
                .collect(),
            coordinator: OrbitalCoordinator::new(),
            semantic_state: initial_orbital_semantic_state(),
            settings: definition.settings(),
            relations: FieldPhenomenonRelations::from_contributors(
                FieldId::new(MassField::DEFINITION_ID),
                definition
                    .field_contributors(&FieldId::new(MassField::DEFINITION_ID))
                    .into_iter()
                    .flatten()
                    .copied(),
            ),
        }
    }

    fn step(&mut self) -> Result<(), String> {
        let sources = self.sources();
        let source_field = usf::field::FieldId::new(MassField::DEFINITION_ID);
        let prepared = self
            .coordinator
            .prepare_step(
                &self.semantic_state,
                &self.masses,
                &source_field,
                &sources,
                self.settings,
            )
            .map_err(|error| error.to_string())?;
        self.masses = prepared.masses;
        self.coordinator = prepared.coordinator;
        self.semantic_state = prepared.semantic_state;
        Ok(())
    }

    fn sources(&self) -> Vec<PointMass> {
        mass_field_sources(&self.masses, &self.relations)
    }

    fn field_samples(&self, probes: &[Vec3]) -> Result<Vec<Vec3>, String> {
        let sources = self.sources();
        let mass_field = MassField::new(
            sources
                .iter()
                .map(|source| usf_poc::fields::mass::MassSource {
                    position: source.position,
                    mass: source.mass,
                })
                .collect(),
        )
        .map_err(|error| format!("mass Field: {error:?}"))?;
        let mass = FieldInstance::new(FieldId::new(MassField::DEFINITION_ID), mass_field);
        let gravity = if self.coordinator.model_label(&self.semantic_state) == "kepler-two-body" {
            GravityKernel.evaluate(&UnsoftenedGravityFieldInputs {
                mass: &mass,
                gravitational_constant: self.settings.gravitational_constant,
            })
        } else {
            GravityKernel.evaluate(&GravityFieldInputs {
                mass: &mass,
                settings: self.settings,
            })
        }
        .map_err(|error| format!("gravity Field: {error:?}"))?;
        probes
            .iter()
            .map(|probe| {
                gravity
                    .sample(probe)
                    .map_err(|error| format!("gravity sample: {error:?}"))?
                    .ok_or_else(|| "gravity Field returned no value".to_owned())
            })
            .collect()
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let definition = authored_definition()?;
    let mut reference = ReferenceRun::from_definition(&definition);
    let mut bevy = GravityPoc::new(definition).instantiate(0);
    let probes = [Vec3([0.0, 0.5, 0.0]), Vec3([0.0, 0.0, 2.0])];
    let observation_context = ObservationContext {
        location: probes[0].0.to_vec(),
        field_probes: probes
            .iter()
            .enumerate()
            .map(|(index, probe)| FieldProbe {
                id: index as u64,
                location: probe.0.to_vec(),
            })
            .collect(),
        ..ObservationContext::default()
    };

    println!("tick | model | max state error | max Field error");
    for tick in 1..=TICKS {
        let previous_model = reference.coordinator.model_label(&reference.semantic_state);
        reference.step()?;
        bevy.step().map_err(|RuntimeError(error)| error)?;
        let snapshot = bevy.observe(&observation_context);
        let state_error = compare_phenomena(&reference.masses, &snapshot.phenomena)?;
        compare_semantic_state(
            &reference.coordinator,
            &reference.semantic_state,
            &snapshot.semantic_states,
        )?;
        let field_error = compare_fields(
            &reference.field_samples(&probes)?,
            &snapshot.computed_field_samples,
        )?;
        let model = reference.coordinator.model_label(&reference.semantic_state);
        if tick == 1 || tick % 24 == 0 || model != previous_model {
            println!("{tick:>4} | {model:<18} | {state_error:.3e} | {field_error:.3e}");
        }
    }
    println!("same-definition reference and Bevy comparison passed for {TICKS} ticks");
    Ok(())
}

fn authored_definition() -> Result<GravityDefinition, Box<dyn std::error::Error>> {
    let passive_id = PhenomenonId::new(3);
    let passive = PointMassPhenomenon::new(
        passive_id,
        PointMassState {
            mass: 0.75,
            position: Vec3([0.0, 0.0, 2.0]),
            velocity: Vec3([0.1, 0.0, 0.0]),
        },
    );
    let definition = GravityDefinition::new(
        GravitySettings::default(),
        vec![
            PointMassPhenomenon::new(
                MASS_A_ID,
                PointMassState {
                    mass: 1.0,
                    position: Vec3([-1.0, 0.0, 0.0]),
                    velocity: Vec3([0.0, -0.5, 0.0]),
                },
            ),
            PointMassPhenomenon::new(
                MASS_B_ID,
                PointMassState {
                    mass: 1.0,
                    position: Vec3([1.0, 0.0, 0.0]),
                    velocity: Vec3([0.0, 0.5, 0.0]),
                },
            ),
            passive,
        ],
    )?
    .with_mass_contributors([MASS_A_ID, MASS_B_ID])?;
    Ok(definition)
}

fn compare_phenomena(
    reference: &[PointMass],
    observed: &[usf_runtime_api::PhenomenonSnapshot],
) -> Result<f64, String> {
    let observed = observed
        .iter()
        .filter(|phenomenon| phenomenon.type_id.is_some())
        .map(|phenomenon| (phenomenon.id, &phenomenon.properties))
        .collect::<BTreeMap<_, _>>();
    let mut maximum = 0.0_f64;
    for expected in reference {
        let properties = observed.get(&expected.phenomenon).ok_or_else(|| {
            format!(
                "Bevy snapshot lost Phenomenon {}",
                expected.phenomenon.get()
            )
        })?;
        let actual_mass = scalar_property(properties, "mass")?;
        let actual_position = vector_property(properties, "position")?;
        let actual_velocity = vector_property(properties, "velocity")?;
        maximum = maximum
            .max((expected.mass - actual_mass).abs())
            .max(vector_error(expected.position, actual_position)?)
            .max(vector_error(expected.velocity, actual_velocity)?);
    }
    if reference.len() != observed.len() {
        return Err(format!(
            "Phenomenon count differs: reference {}, Bevy {}",
            reference.len(),
            observed.len()
        ));
    }
    require_tolerance("Phenomenon state", maximum)?;
    Ok(maximum)
}

fn compare_semantic_state(
    reference: &OrbitalCoordinator,
    semantic_state: &OrbitalSemanticStateInstance,
    observed: &[usf_runtime_api::SemanticStateSnapshot],
) -> Result<(), String> {
    let [state] = observed else {
        return Err(format!(
            "expected one orbital Semantic State snapshot, got {}",
            observed.len()
        ));
    };
    if state.value != orbital_semantic_state_value(semantic_state) {
        return Err(format!(
            "orbital Semantic State differs at reference model {}",
            reference.model_label(semantic_state)
        ));
    }
    Ok(())
}

fn compare_fields(
    reference: &[Vec3],
    observed: &[usf_runtime_api::ComputedFieldSample],
) -> Result<f64, String> {
    let observed = observed
        .iter()
        .filter(|sample| {
            sample.probe_id.is_some() && sample.field_id == GravitationalField::DEFINITION_ID
        })
        .collect::<Vec<_>>();
    if reference.len() != observed.len() {
        return Err(format!(
            "Field probe count differs between hosts: reference {}, Bevy {}",
            reference.len(),
            observed.len()
        ));
    }
    let mut maximum = 0.0_f64;
    for (expected, actual) in reference.iter().zip(observed) {
        let Ok(InspectableValue::Vector(value)) = &actual.result else {
            return Err(format!("Bevy gravity sample failed: {:?}", actual.result));
        };
        let actual = Vec3(
            value
                .as_slice()
                .try_into()
                .map_err(|_| "gravity Field sample was not 3D".to_owned())?,
        );
        maximum = maximum.max(vector_error(*expected, actual)?);
    }
    require_tolerance("gravity Field", maximum)?;
    Ok(maximum)
}

fn scalar_property(
    properties: &[usf_runtime_api::PhenomenonPropertySnapshot],
    id: &str,
) -> Result<f64, String> {
    properties
        .iter()
        .find(|property| property.id == id)
        .and_then(|property| match &property.value {
            InspectableValue::Scalar(value) => Some(*value),
            _ => None,
        })
        .ok_or_else(|| format!("missing scalar Phenomenon property `{id}`"))
}

fn vector_property(
    properties: &[usf_runtime_api::PhenomenonPropertySnapshot],
    id: &str,
) -> Result<Vec3, String> {
    properties
        .iter()
        .find(|property| property.id == id)
        .and_then(|property| match &property.value {
            InspectableValue::Vector(values) => Some(values.as_slice()),
            _ => None,
        })
        .ok_or_else(|| format!("missing vector Phenomenon property `{id}`"))?
        .try_into()
        .map(Vec3)
        .map_err(|_| format!("Phenomenon property `{id}` was not 3D"))
}

fn vector_error(expected: Vec3, actual: Vec3) -> Result<f64, String> {
    let actual = actual.0;
    Ok(expected
        .0
        .iter()
        .zip(actual)
        .map(|(expected, actual)| (expected - actual).abs())
        .fold(0.0, f64::max))
}

fn require_tolerance(name: &str, error: f64) -> Result<(), String> {
    if error <= TOLERANCE {
        Ok(())
    } else {
        Err(format!(
            "{name} diverged by {error:.3e} (limit {TOLERANCE:.3e})"
        ))
    }
}
