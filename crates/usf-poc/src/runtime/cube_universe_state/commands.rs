use super::*;

pub(super) fn apply(
    state: &mut CubeUniverseState,
    command: RuntimeCommand,
) -> Result<RuntimeCommandOutcome, RuntimeError> {
    match command {
        RuntimeCommand::SetPhenomenonProperty { phenomenon_id, realization_id, scale, property_id, value } => {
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
            state.phenomenon_relations.retain(|relation| {
                relation.source != phenomenon_id && relation.target != phenomenon_id
            });
            Ok(RuntimeCommandOutcome::Applied)
        }
        RuntimeCommand::RemoveFieldContribution { field_id, scale, procedure_id } => {
            if field_id != BoxField::DEFINITION_ID { return Err(RuntimeError(format!("unknown Field `{field_id}`"))); }
            let scale = parse_scale(&state.definition, &scale)?;
            let field = field_instance(state.app.world(), scale).ok_or_else(|| RuntimeError("Box Field is unavailable".into()))?;
            let id = field.procedures().find(|procedure| procedure.id == procedure_id)
                .and_then(|_| state.app.world().entities().find_map(|entity| {
                    state.app.world().entity(entity)
                        .get::<CubeRealization, TableStorage>()
                        .filter(|item| item.scale == scale && item.procedure_id == procedure_id)
                        .map(|item| item.id)
                }))
                .ok_or_else(|| RuntimeError(format!("unknown Box procedure `{procedure_id}`")))?;
            state.remove_realization(id)?;
            Ok(RuntimeCommandOutcome::Applied)
        }
        RuntimeCommand::CreatePhenomenon { type_id, scale, properties } => {
            if type_id != cube::TYPE_ID { return Err(RuntimeError(format!("unknown Phenomenon type `{type_id}`"))); }
            let scale = parse_scale(&state.definition, &scale)?;
            let mut center = [0.0; 3];
            let mut half_extent = [0.5; 3];
            let mut name = "Cube region".to_owned();
            for property in properties {
                match (property.id.as_str(), property.value) {
                    ("center", InspectableValue::Vector(values)) if values.len() == 3 && values.iter().all(|v| v.is_finite()) => center = [values[0], values[1], values[2]],
                    ("half_extent", InspectableValue::Vector(values)) if values.len() == 3 && values.iter().all(|v| v.is_finite() && *v > 0.0) => half_extent = [values[0], values[1], values[2]],
                    ("name", InspectableValue::Text(value)) if !value.trim().is_empty() => name = value,
                    (id, _) => return Err(RuntimeError(format!("invalid cube property `{id}`"))),
                }
            }
            let id = PhenomenonId::new(state.next_phenomenon_id);
            state.next_phenomenon_id = state.next_phenomenon_id.checked_add(1)
                .ok_or_else(|| RuntimeError("Phenomenon ID space exhausted".into()))?;
            state.add_realization(id, scale, name, center, half_extent)?;
            Ok(RuntimeCommandOutcome::PhenomenonCreated(id))
        }
        RuntimeCommand::SetSemanticStateValue { .. } => Err(RuntimeError("edit the scale-local geometry properties; accepted Semantic State is derived from the Box Field procedure".into())),
        RuntimeCommand::SetFieldValue { .. } | RuntimeCommand::DuplicateSequenceItem { .. }
        | RuntimeCommand::ReplacePhenomenonRepresentation { .. } => Err(RuntimeError("operation is not defined by the cube content".into())),
    }
}
