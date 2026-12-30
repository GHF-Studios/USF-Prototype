//! Built-in snapshot decoding and spatial projection for visualization providers.

use super::ProviderRequest;
use crate::runtime::{
    FieldSampleContext, InspectableValue, ObservationContext, RuntimeAccess, UniverseSnapshot,
};
use crate::ui::visualization::providers::spatial_projection::{
    SpatialChartIndex, chart_for_scale, chart_projection_in_chart, chart_region,
    geometry_projection, geometry_projection_in_chart, identity_basis, phenomenon_projection,
    phenomenon_projection_in_chart, scale_projection, scale_region,
};
use crate::ui::visualization::{
    Dataset, GeometryViewProjection, SourceIdentity, SpatialGeometry, StoredValue, Trajectory,
    VisualizationData, WorldPoint, WorldSample,
};
use usf_core::{field::FieldId, phenomenon::PhenomenonId};

fn field_value<'a>(
    snapshot: &'a UniverseSnapshot,
    field: &str,
    address: &str,
) -> Result<&'a InspectableValue, String> {
    snapshot
        .fields
        .iter()
        .find(|item| item.id == field)
        .and_then(|item| item.entries.iter().find(|entry| entry.address == address))
        .map(|entry| &entry.value)
        .ok_or_else(|| format!("No stored value at {field}/{address}"))
}
fn number(value: &InspectableValue) -> Result<f64, String> {
    match value {
        InspectableValue::Scalar(value) if value.is_finite() => Ok(*value),
        _ => Err("Expected finite scalar".into()),
    }
}
fn vector(values: &[f64]) -> Result<[f64; 3], String> {
    if values.len() == 3 && values.iter().all(|value| value.is_finite()) {
        Ok([values[0], values[1], values[2]])
    } else {
        Err("Expected finite 3D vector".into())
    }
}
fn vec3(value: &InspectableValue) -> Result<[f64; 3], String> {
    match value {
        InspectableValue::Vector(values) => vector(values),
        _ => Err("Expected 3D vector".into()),
    }
}
fn points(snapshot: &UniverseSnapshot, property_id: &str) -> Result<Vec<WorldPoint>, String> {
    Ok(snapshot
        .phenomena
        .iter()
        .filter_map(|item| {
            let property = item
                .properties
                .iter()
                .find(|property| property.id == property_id)?;
            Some((item, property))
        })
        .filter_map(|(item, property)| {
            let position = vec3(&property.value).ok()?;
            Some(WorldPoint {
                source: SourceIdentity::PhenomenonProperty {
                    phenomenon_id: item.id,
                    property_id: property_id.into(),
                },
                phenomenon_id: Some(item.id),
                realization_id: item.realization_id,
                scale: item.scale.clone(),
                position,
                radius: item.spatial_extent.map(|extent| extent.radius),
                weight: None,
                label: item.name.clone(),
            })
        })
        .collect())
}

fn vectors(
    snapshot: &UniverseSnapshot,
    position_property_id: &str,
    value_property_id: &str,
) -> Result<Vec<WorldSample<[f64; 3]>>, String> {
    Ok(snapshot
        .phenomena
        .iter()
        .filter_map(|item| {
            let position = item
                .properties
                .iter()
                .find(|property| property.id == position_property_id)?;
            let value = item
                .properties
                .iter()
                .find(|property| property.id == value_property_id)?;
            Some((item, position, value))
        })
        .filter_map(|(item, position, value)| {
            let position = vec3(&position.value).ok()?;
            let value = vec3(&value.value);
            Some(WorldSample {
                source: SourceIdentity::PhenomenonProperty {
                    phenomenon_id: item.id,
                    property_id: value_property_id.into(),
                },
                phenomenon_id: Some(item.id),
                realization_id: item.realization_id,
                scale: Some(item.scale.clone()),
                position,
                value,
            })
        })
        .collect())
}
fn trajectories(snapshot: &UniverseSnapshot, selected: Option<PhenomenonId>) -> Vec<Trajectory> {
    snapshot
        .trajectories
        .iter()
        .filter(|item| selected.is_none_or(|id| id == item.phenomenon_id))
        .map(|item| Trajectory {
            source: SourceIdentity::Trajectory {
                phenomenon_id: item.phenomenon_id,
                segment_id: item.segment_id,
                kind: item.kind,
            },
            phenomenon_id: item.phenomenon_id,
            kind: item.kind,
            scale: item.scale.clone(),
            points: item
                .points
                .iter()
                .map(|point| vector(&point.position).ok())
                .collect(),
        })
        .collect()
}

pub(super) fn resolve_builtin_with_camera(
    snapshot: &UniverseSnapshot,
    context: &ObservationContext,
    request: &ProviderRequest,
    camera_position: Option<[f64; 3]>,
    state: Option<&dyn RuntimeAccess>,
    composite_scale_floor: Option<&str>,
    active_composite_scale: Option<&str>,
) -> Result<VisualizationData, String> {
    let mut label = request.label();
    let mut description = String::new();
    let data = match request {
        ProviderRequest::CoordinateFrame => {
            let boom_origin = std::array::from_fn(|axis| {
                context
                    .location
                    .get(axis)
                    .copied()
                    .filter(|value| value.is_finite())
                    .unwrap_or(0.0)
            });
            let camera = camera_position.unwrap_or(boom_origin);
            // The grid belongs to the active local observer chart, including
            // composite views; nested geometry supplies the other scale context.
            Dataset::CoordinateFrame(crate::ui::viewport::world_grid_lines(boom_origin, camera))
        }
        ProviderRequest::StoredField { field_id, address } => {
            let value = field_value(snapshot, field_id, address)?.clone();
            if let Some(field) = snapshot.fields.iter().find(|field| field.id == *field_id) {
                label = field.name.clone();
            }
            Dataset::StoredValues(vec![StoredValue {
                source: SourceIdentity::StoredField {
                    field_id: field_id.into(),
                    address: address.into(),
                },
                value,
            }])
        }
        ProviderRequest::PhenomenonPoints {
            property_id,
            phenomenon_id,
        } => {
            let composite = context.scale.is_all();
            Dataset::WorldPoints(
                points(snapshot, property_id)?
                    .into_iter()
                    .filter(|point| {
                        !composite
                            || active_composite_scale.is_none_or(|scale| point.scale == scale)
                    })
                    .filter(|point| phenomenon_id.is_none_or(|id| point.phenomenon_id == Some(id)))
                    .filter_map(|mut point| {
                        let anchor = context
                            .view_demand
                            .as_ref()
                            .and_then(|demand| demand.chart_anchor)
                            .filter(|_| !composite || active_composite_scale.is_some());
                        if let Some(anchor) = anchor {
                            let projection = point
                                .phenomenon_id
                                .map(|id| {
                                    phenomenon_projection_in_chart(
                                        snapshot,
                                        id,
                                        point.realization_id,
                                        &point.scale,
                                        anchor,
                                    )
                                })
                                .unwrap_or_else(|| {
                                    chart_projection_in_chart(snapshot, anchor, anchor)
                                });
                            point.position = projection.point(point.position)?;
                            if let Some(radius) = point.radius {
                                let largest_axis = (0..3)
                                    .map(|column| {
                                        (0..3)
                                            .map(|row| projection.linear[row][column].powi(2))
                                            .sum::<f64>()
                                            .sqrt()
                                    })
                                    .fold(0.0_f64, f64::max);
                                point.radius = Some(radius * largest_axis);
                            }
                        } else if composite && active_composite_scale.is_none() {
                            let projection = point
                                .phenomenon_id
                                .map(|id| {
                                    phenomenon_projection(
                                        snapshot,
                                        id,
                                        point.realization_id,
                                        &point.scale,
                                        true,
                                    )
                                })
                                .unwrap_or_else(|| scale_projection(snapshot, &point.scale, true));
                            point.position = projection.point(point.position)?;
                            if let Some(radius) = point.radius {
                                let largest_axis = (0..3)
                                    .map(|column| {
                                        (0..3)
                                            .map(|row| projection.linear[row][column].powi(2))
                                            .sum::<f64>()
                                            .sqrt()
                                    })
                                    .fold(0.0_f64, f64::max);
                                point.radius = Some(radius * largest_axis);
                            }
                        }
                        Some(point)
                    })
                    .collect(),
            )
        }
        ProviderRequest::PhenomenonVectors {
            position_property_id,
            property_id,
            phenomenon_id,
        } => {
            let composite = context.scale.is_all();
            let mut samples = vectors(snapshot, position_property_id, property_id)?;
            if composite {
                samples.retain(|sample| {
                    active_composite_scale
                        .is_none_or(|scale| sample.scale.as_deref() == Some(scale))
                });
            }
            samples
                .retain(|sample| phenomenon_id.is_none_or(|id| sample.phenomenon_id == Some(id)));
            let anchor = context
                .view_demand
                .as_ref()
                .and_then(|demand| demand.chart_anchor)
                .filter(|_| !composite || active_composite_scale.is_some());
            if let Some(anchor) = anchor {
                samples.retain_mut(|sample| {
                    let Some(phenomenon_id) = sample.phenomenon_id else {
                        return false;
                    };
                    let projection = phenomenon_projection_in_chart(
                        snapshot,
                        phenomenon_id,
                        sample.realization_id,
                        sample.scale.as_deref().unwrap_or("0"),
                        anchor,
                    );
                    let Some(position) = projection.point(sample.position) else {
                        return false;
                    };
                    let value = std::mem::replace(&mut sample.value, Ok([0.0; 3]));
                    sample.value = value.and_then(|value| {
                        projection
                            .vector(value)
                            .ok_or_else(|| "Vector projection is not finite.".to_owned())
                    });
                    sample.position = position;
                    true
                });
            } else if composite && active_composite_scale.is_none() {
                for sample in &mut samples {
                    let Some(scale) = sample.scale.as_deref() else {
                        continue;
                    };
                    let projection = sample
                        .phenomenon_id
                        .map(|id| {
                            phenomenon_projection(snapshot, id, sample.realization_id, scale, true)
                        })
                        .unwrap_or_else(|| scale_projection(snapshot, scale, true));
                    if let Some(position) = projection.point(sample.position) {
                        sample.position = position;
                    }
                    let value = std::mem::replace(&mut sample.value, Ok([0.0; 3]));
                    sample.value = value.and_then(|value| {
                        projection
                            .vector(value)
                            .ok_or_else(|| "Vector projection is not finite.".to_owned())
                    });
                }
            }
            Dataset::WorldVectors(samples)
        }
        ProviderRequest::ComputedVectors {
            field_id,
            address: selected_address,
            sampling,
        }
        | ProviderRequest::ComputedScalars {
            field_id,
            address: selected_address,
            sampling,
        } => {
            let field = snapshot
                .fields
                .iter()
                .find(|field| field.id == *field_id)
                .ok_or_else(|| {
                    format!("Field `{field_id}` is unavailable at the selected scale.")
                })?;
            label = field.name.clone();
            description = field.representation.clone();
            let state = state.ok_or("Computed Field sampling needs a live Universe State")?;
            let field_key = FieldId::new(field_id);
            let mut vectors = Vec::new();
            let mut scalars = Vec::new();
            let all_scales = selected_address.is_none() && context.scale.is_all();
            let scales = if all_scales {
                active_composite_scale
                    .map(|scale| vec![scale])
                    .unwrap_or_else(|| {
                        snapshot
                            .scale_contexts
                            .iter()
                            .filter(|scale| {
                                snapshot.fields.iter().any(|field| {
                                    field.id == *field_id && field.scale == scale.scale
                                })
                            })
                            .map(|scale| scale.scale.as_str())
                            .collect::<Vec<_>>()
                    })
            } else {
                vec![
                    selected_address
                        .as_deref()
                        .or(context.scale.specific())
                        .or(snapshot.selected_scale.as_deref())
                        .ok_or("Computed Field sampling needs a selected scale")?,
                ]
            };
            let fallback_center = vector(&context.location).unwrap_or([0.0; 3]);
            for scale in scales {
                let anchor = context
                    .view_demand
                    .as_ref()
                    .and_then(|demand| demand.chart_anchor)
                    .or_else(|| {
                        context.selected_realization.and_then(|selected| {
                            snapshot
                                .spatial_geometry
                                .iter()
                                .find(|geometry| geometry.realization_id == Some(selected))
                                .and_then(|geometry| geometry.chart_id)
                        })
                    });
                let chart = chart_for_scale(snapshot, anchor, scale);
                let region =
                    chart_region(snapshot, chart).or_else(|| scale_region(snapshot, scale));
                let center = region.map_or(fallback_center, |(center, _)| center);
                let radius = region.map(|(_, radius)| radius);
                let locations = sampling.locations(center, radius);
                let anchored_projection = anchor
                    .zip(chart)
                    .map(|(anchor, chart)| chart_projection_in_chart(snapshot, chart, anchor));
                if anchor.is_some()
                    && !anchored_projection
                        .as_ref()
                        .is_some_and(|projection| projection.visible)
                {
                    continue;
                }
                let addresses = locations
                    .iter()
                    .map(|location| &location[..])
                    .collect::<Vec<_>>();
                let sampled = state
                    .sample_field_batch(
                        &field_key,
                        scale,
                        FieldSampleContext { chart },
                        &addresses,
                    )
                    .map_err(|error| error.to_string())?;
                if sampled.len() != locations.len() {
                    return Err(format!(
                        "Field `{field_id}` returned {} samples for {} requested addresses.",
                        sampled.len(),
                        locations.len()
                    ));
                }
                let projection = anchored_projection.unwrap_or_else(|| {
                    scale_projection(
                        snapshot,
                        scale,
                        all_scales && active_composite_scale.is_none(),
                    )
                });
                for (location, sample) in locations.into_iter().zip(sampled) {
                    let Some(location) = projection.point(location) else {
                        continue;
                    };
                    let result = sample.ok_or_else(|| {
                        format!("Field `{field_id}` has no representation at `{scale}`.")
                    });
                    let source = SourceIdentity::ComputedField {
                        field_id: field_id.into(),
                        address: scale.into(),
                    };
                    if matches!(request, ProviderRequest::ComputedVectors { .. }) {
                        vectors.push(WorldSample {
                            source,
                            phenomenon_id: None,
                            realization_id: None,
                            scale: Some(scale.into()),
                            position: location,
                            value: result
                                .as_ref()
                                .map_err(Clone::clone)
                                .and_then(vec3)
                                .and_then(|vector| {
                                    projection
                                        .vector(vector)
                                        .ok_or_else(|| "Vector projection is not finite.".into())
                                }),
                        });
                    } else {
                        scalars.push(WorldSample {
                            source,
                            phenomenon_id: None,
                            realization_id: None,
                            scale: Some(scale.into()),
                            position: location,
                            value: result.as_ref().map_err(Clone::clone).and_then(number),
                        });
                    }
                }
            }
            if matches!(request, ProviderRequest::ComputedVectors { .. }) {
                Dataset::WorldVectors(vectors)
            } else {
                Dataset::WorldScalars(scalars)
            }
        }
        ProviderRequest::Trajectories { phenomenon_id } => {
            let mut paths = trajectories(snapshot, phenomenon_id.or(context.selected_phenomenon));
            if context.scale.is_all() {
                paths.retain(|path| active_composite_scale.is_none_or(|scale| path.scale == scale));
            }
            let anchor = context
                .view_demand
                .as_ref()
                .and_then(|demand| demand.chart_anchor)
                .filter(|_| !context.scale.is_all() || active_composite_scale.is_some());
            if let Some(anchor) = anchor {
                paths.retain_mut(|path| {
                    let projection = phenomenon_projection_in_chart(
                        snapshot,
                        path.phenomenon_id,
                        None,
                        &path.scale,
                        anchor,
                    );
                    if !projection.visible {
                        return false;
                    }
                    for point in &mut path.points {
                        let Some(position) = *point else {
                            return false;
                        };
                        let Some(projected) = projection.point(position) else {
                            return false;
                        };
                        *point = Some(projected);
                    }
                    true
                });
            } else if context.scale.is_all() && active_composite_scale.is_none() {
                for path in &mut paths {
                    let projection = phenomenon_projection(
                        snapshot,
                        path.phenomenon_id,
                        None,
                        &path.scale,
                        true,
                    );
                    for point in &mut path.points {
                        if let Some(position) = *point {
                            if let Some(projected) = projection.point(position) {
                                *point = Some(projected);
                            }
                        }
                    }
                }
            }
            Dataset::Trajectories(paths)
        }
        ProviderRequest::SpatialGeometry => {
            let all_scales = context.scale.is_all();
            let floor = all_scales
                .then(|| composite_scale_floor.and_then(parse_scale_label))
                .flatten();
            let chart_index = all_scales.then(|| SpatialChartIndex::new(snapshot));
            if all_scales {
                description = "Nested realization view. Direct authored regions open apertures into child-local geometry charts.".into();
            }
            let chart_anchor = context
                .view_demand
                .as_ref()
                .and_then(|demand| demand.chart_anchor);
            let mut geometry = snapshot
                .spatial_geometry
                .iter()
                .filter(|mesh| {
                    context
                        .scale
                        .specific()
                        .is_none_or(|scale| mesh.scale == scale)
                })
                .filter(|mesh| {
                    floor.is_none_or(|floor| {
                        parse_scale_label(&mesh.scale).is_none_or(|scale| scale >= floor)
                    })
                })
                .map(|geometry_snapshot| {
                    let render_path = chart_index
                        .as_ref()
                        .map(|index| index.chart_path(geometry_snapshot))
                        .unwrap_or_default();
                    let projection = if all_scales && !render_path.is_empty() {
                        GeometryViewProjection {
                            linear: identity_basis(),
                            translation: [0.0; 3],
                            draw_order: render_path.len() as i32,
                            visible: true,
                            omission_reason: None,
                        }
                    } else if !all_scales {
                        chart_anchor.map_or_else(
                            || geometry_projection(snapshot, geometry_snapshot, false),
                            |anchor| {
                                geometry_projection_in_chart(snapshot, geometry_snapshot, anchor)
                            },
                        )
                    } else {
                        geometry_projection(snapshot, geometry_snapshot, all_scales)
                    };
                    SpatialGeometry {
                        projection,
                        render_path,
                        snapshot: geometry_snapshot.clone(),
                    }
                })
                .collect::<Vec<_>>();
            geometry.sort_by_key(|item| item.projection.draw_order);
            if let Some(reason) = geometry
                .iter()
                .find(|item| !item.projection.visible)
                .and_then(|item| item.projection.omission_reason.as_deref())
            {
                description = format!("{description} Omitted geometry: {reason}");
            }
            Dataset::SpatialGeometry(geometry)
        }
        ProviderRequest::Custom { .. } => {
            return Err(
                "Custom visualization providers must be resolved through their registry.".into(),
            );
        }
    };
    Ok(VisualizationData {
        source: request.clone(),
        label,
        description,
        declared_unit: None,
        data,
    })
}

fn parse_scale_label(label: &str) -> Option<i32> {
    label.strip_prefix('S').unwrap_or(label).parse().ok()
}
