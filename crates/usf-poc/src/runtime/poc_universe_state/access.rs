//! Core host-exchange implementation for the POC's concrete runtime.

use super::{commands, cube_runtime, observation, PocUniverseState};
use crate::usf_content::universes::poc::PocScale;
use usf_core::{
    definition::DefinitionInventory,
    field::FieldId,
    runtime::{
        FieldSampleContext, InspectableValue, ObservationContext, RuntimeAccess, RuntimeCommand,
        RuntimeCommandOutcome, RuntimeError, UniverseSnapshot,
    },
};

impl RuntimeAccess for PocUniverseState {
    fn definition_inventory(&self) -> DefinitionInventory {
        self.definition.inventory()
    }

    fn service_view(&mut self, context: &ObservationContext) -> Result<bool, RuntimeError> {
        if self.definition.content().geometry.is_some() {
            cube_runtime::surface_chunks::service_view(self, context)
        } else {
            Ok(false)
        }
    }

    fn observe(&self, context: &ObservationContext) -> UniverseSnapshot {
        observation::snapshot(self, context)
    }

    fn sample_field(
        &self,
        field_id: &FieldId,
        scale: &str,
        context: FieldSampleContext,
        location: &[f64],
    ) -> Result<Option<InspectableValue>, RuntimeError> {
        let mut values = self.sample_field_batch(field_id, scale, context, &[location])?;
        Ok(values.pop().expect("one address produces one Field sample"))
    }

    fn sample_field_batch(
        &self,
        field_id: &FieldId,
        scale: &str,
        context: FieldSampleContext,
        locations: &[&[f64]],
    ) -> Result<Vec<Option<InspectableValue>>, RuntimeError> {
        if field_id.as_str() == crate::usf_content::fields::boxes::BoxField::DEFINITION_ID
            && self.definition.content().geometry.is_some()
        {
            return cube_runtime::field_sampling::sample_field_batch(
                self, &field_id, scale, context, locations,
            );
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
        let world = self.app.world();
        match field_id.as_str() {
            crate::usf_content::fields::mass::MassField::DEFINITION_ID => {
                crate::ecs_integration::sample_field_batch::<
                    crate::usf_content::fields::mass::MassField,
                >(&world, &field_id, positions, scale)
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
                >(&world, &field_id, positions, scale)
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
            _ => Err(RuntimeError(format!(
                "Unknown Field `{}`.",
                field_id.as_str()
            ))),
        }
    }

    fn apply(&mut self, command: RuntimeCommand) -> Result<RuntimeCommandOutcome, RuntimeError> {
        commands::apply(self, command)
    }
}
