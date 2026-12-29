use super::*;

pub(crate) fn apply(
    state: &mut PocUniverseState,
    command: RuntimeCommand,
) -> Result<RuntimeCommandOutcome, RuntimeError> {
    match command {
        RuntimeCommand::SetPhenomenonProperty {
            phenomenon_id,
            realization_id,
            scale,
            property_id,
            value,
        } => {
            let scale = parse_scale(&state.definition, &scale)?;
            if let Some(realization_id) = realization_id {
                state.set_geometry_property_for_realization(
                    realization_id,
                    phenomenon_id,
                    scale,
                    &property_id,
                    value,
                )?;
            } else {
                state.set_geometry_property(phenomenon_id, scale, &property_id, value)?;
            }
            Ok(RuntimeCommandOutcome::Applied)
        }
        RuntimeCommand::RemovePhenomenon { phenomenon_id } => {
            state.remove_phenomenon(phenomenon_id)?;
            Ok(RuntimeCommandOutcome::Applied)
        }
        RuntimeCommand::RemoveFieldContribution {
            field_id,
            scale,
            procedure_id,
        } => {
            if field_id != BoxField::DEFINITION_ID {
                return Err(RuntimeError(format!("unknown Field `{field_id}`")));
            }
            let scale = parse_scale(&state.definition, &scale)?;
            let world = state.app.world();
            let entity = field_entity(&world, scale)
                .ok_or_else(|| RuntimeError("Box Field is unavailable".into()))?;
            let field_entity = world.entity(entity);
            let field = field_entity
                .get::<FieldRepresentation<BoxField>, TableStorage>()
                .ok_or_else(|| RuntimeError("Box Field is unavailable".into()))?;
            if !field
                .representation()
                .procedures().iter()
                .any(|procedure| procedure.id == procedure_id)
            {
                return Err(RuntimeError(format!(
                    "unknown Box procedure `{procedure_id}`"
                )));
            }
            let id = world
                .entities()
                .find_map(|entity| {
                    world
                        .entity(entity)
                        .get::<CubeRealization, TableStorage>()
                        .filter(|item| item.scale == scale && item.procedure_id == procedure_id)
                        .map(|item| item.id)
                })
                .ok_or_else(|| RuntimeError(format!("unknown Box procedure `{procedure_id}`")))?;
            state.remove_realization(id)?;
            Ok(RuntimeCommandOutcome::Applied)
        }
        RuntimeCommand::CreatePhenomenon {
            type_id,
            scale,
            properties,
        } => {
            if type_id != cube::TYPE_ID {
                return Err(RuntimeError(format!(
                    "unknown Phenomenon type `{type_id}`"
                )));
            }
            let scale = parse_scale(&state.definition, &scale)?;
            let mut center = [0.0; 3];
            let mut half_extent = [0.5; 3];
            let mut name = "Cube region".to_owned();
            for property in properties {
                match (property.id.as_str(), property.value) {
                    ("center", InspectableValue::Vector(values))
                        if values.len() == 3 && values.iter().all(|value| value.is_finite()) =>
                    {
                        center = [values[0], values[1], values[2]];
                    }
                    ("half_extent", InspectableValue::Vector(values))
                        if values.len() == 3
                            && values.iter().all(|value| value.is_finite() && *value > 0.0) =>
                    {
                        half_extent = [values[0], values[1], values[2]];
                    }
                    ("name", InspectableValue::Text(value)) if !value.trim().is_empty() => {
                        name = value;
                    }
                    (id, _) => return Err(RuntimeError(format!("invalid cube property `{id}`"))),
                }
            }
            let id = PhenomenonId::new(state.next_phenomenon_id);
            let next_phenomenon_id = state
                .next_phenomenon_id
                .checked_add(1)
                .ok_or_else(|| RuntimeError("Phenomenon ID space exhausted".into()))?;
            state.add_realization(id, scale, name, center, half_extent)?;
            state.next_phenomenon_id = next_phenomenon_id;
            Ok(RuntimeCommandOutcome::PhenomenonCreated(id))
        }
        RuntimeCommand::SetSemanticStateValue { .. } => Err(RuntimeError(
            "edit the scale-local geometry properties; accepted Semantic State is derived from the Box Field procedure".into(),
        )),
        RuntimeCommand::SetFieldValue { .. }
        | RuntimeCommand::DuplicateSequenceItem { .. }
        | RuntimeCommand::ReplacePhenomenonRepresentation { .. } => Err(RuntimeError(
            "operation is not defined by the cube content".into(),
        )),
    }
}
