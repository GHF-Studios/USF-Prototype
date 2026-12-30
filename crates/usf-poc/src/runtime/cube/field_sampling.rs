use super::*;
use crate::usf_content::universes::poc::PocUniverseDefinition;
use usf_core::field::FieldId;

pub(crate) fn sample_field_batch(
    state: &PocUniverseState,
    field_id: &FieldId,
    scale: &str,
    context: FieldSampleContext,
    locations: &[&[f64]],
) -> Result<Vec<Option<InspectableValue>>, RuntimeError> {
    if field_id.as_str() != BoxField::DEFINITION_ID {
        return Err(RuntimeError(format!(
            "unknown Field `{}`",
            field_id.as_str()
        )));
    }
    let scale = parse_scale(&state.definition, scale)?;
    let chart_id = context.chart.ok_or_else(|| {
        RuntimeError("Box Field sampling requires an explicit spatial chart.".into())
    })?;
    let world = state.app.world();
    let chart_scale = world
        .get_resource::<CubeRuntimeTopology>()
        .and_then(|topology| topology.chart_scale(chart_id))
        .or_else(|| {
            world
                .get_resource::<surface_chunks::CubeSurfaceResidency>()
                .and_then(|residency| {
                    residency
                        .patches
                        .iter()
                        .find(|patch| patch.chart.id == chart_id)
                        .map(|patch| patch.scale)
                })
        })
        .ok_or_else(|| RuntimeError("Box Field chart is not declared.".into()))?;
    if chart_scale != scale {
        return Err(RuntimeError(format!(
            "Box Field chart {} belongs to scale {}, not {}.",
            chart_id.get(),
            chart_scale.label(),
            scale.label()
        )));
    }
    let addresses = locations
        .iter()
        .map(|location| {
            if location.len() != 3 || !location.iter().all(|value| value.is_finite()) {
                return Err(RuntimeError(
                    "Field address must be a finite 3D position".into(),
                ));
            }
            Ok(BoxAddress {
                chart: chart_id,
                position: crate::Point3([location[0], location[1], location[2]]),
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    let samples =
        crate::ecs_integration::sample_field_batch::<BoxField>(&world, field_id, addresses, scale)
            .ok_or_else(|| {
                RuntimeError(format!(
                    "Box Field is unavailable at scale {}",
                    scale.label()
                ))
            })?
            .map_err(|error| RuntimeError(format!("Box Field sampling failed: {error:?}")))?;
    Ok(samples
        .into_iter()
        .map(|sample| sample.map(|value| InspectableValue::Scalar(if value { 1.0 } else { 0.0 })))
        .collect())
}

pub(super) fn parse_scale(
    definition: &PocUniverseDefinition,
    label: &str,
) -> Result<PocScale, RuntimeError> {
    let scale = label
        .parse::<i32>()
        .map(PocScale::new)
        .map_err(|_| RuntimeError(format!("invalid scale `{label}`")))?;
    let geometry = definition
        .content()
        .geometry
        .as_ref()
        .ok_or_else(|| RuntimeError("geometry content is not authored".into()))?;
    if scale.label() < geometry.finest_scale.label() {
        return Err(RuntimeError(format!(
            "scale `{label}` is finer than the cube content's declared floor {}",
            geometry.finest_scale.label()
        )));
    }
    definition
        .scale_domains()
        .contains(&scale)
        .then_some(scale)
        .ok_or_else(|| RuntimeError(format!("scale `{label}` is not installed")))
}
