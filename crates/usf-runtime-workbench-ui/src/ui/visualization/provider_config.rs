//! Workbench controls for choosing and configuring provider data sources.
use super::providers::{ProviderId, ProviderRequest};
use super::{DatasetKind, FieldSamplingLayout, SamplingPlane};
use crate::runtime::{FieldSnapshot, InspectableValue, ObservationContext, UniverseSnapshot};
use eframe::egui;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ComputedFieldValueKind {
    Vector3,
    Scalar,
    BooleanOccupancy,
}

pub(crate) fn computed_field_value_kind(value_type: &str) -> Option<ComputedFieldValueKind> {
    if value_type.ends_with("Vec3") {
        Some(ComputedFieldValueKind::Vector3)
    } else if value_type == std::any::type_name::<f64>() {
        Some(ComputedFieldValueKind::Scalar)
    } else if value_type == std::any::type_name::<bool>() {
        Some(ComputedFieldValueKind::BooleanOccupancy)
    } else {
        None
    }
}

pub fn coordinate_frame_choices(_: &UniverseSnapshot) -> Vec<(String, ProviderRequest)> {
    vec![("World grid".into(), ProviderRequest::CoordinateFrame)]
}

pub fn phenomenon_point_choices(snapshot: &UniverseSnapshot) -> Vec<(String, ProviderRequest)> {
    default_request(ProviderId::PhenomenonPoints, snapshot)
        .map(|request| vec![(source_label(&request, snapshot), request)])
        .unwrap_or_default()
}

pub fn phenomenon_vector_choices(snapshot: &UniverseSnapshot) -> Vec<(String, ProviderRequest)> {
    default_request(ProviderId::PhenomenonVectors, snapshot)
        .map(|request| vec![(source_label(&request, snapshot), request)])
        .unwrap_or_default()
}

pub fn computed_vector_choices(snapshot: &UniverseSnapshot) -> Vec<(String, ProviderRequest)> {
    field_choices(snapshot, DatasetKind::WorldVectors)
}

pub fn computed_scalar_choices(snapshot: &UniverseSnapshot) -> Vec<(String, ProviderRequest)> {
    field_choices(snapshot, DatasetKind::WorldScalars)
}

pub fn trajectory_choices(_: &UniverseSnapshot) -> Vec<(String, ProviderRequest)> {
    vec![(
        "Trajectories".into(),
        ProviderRequest::Trajectories {
            phenomenon_id: None,
        },
    )]
}

pub fn geometry_choices(snapshot: &UniverseSnapshot) -> Vec<(String, ProviderRequest)> {
    (!snapshot.spatial_geometry.is_empty())
        .then_some(("Spatial geometry".into(), ProviderRequest::SpatialGeometry))
        .into_iter()
        .collect()
}

fn field_choices(snapshot: &UniverseSnapshot, kind: DatasetKind) -> Vec<(String, ProviderRequest)> {
    let mut seen = std::collections::BTreeSet::new();
    snapshot
        .fields
        .iter()
        .filter_map(|field| {
            if !seen.insert(field.id.clone()) {
                return None;
            }
            let request = field_request(field)?;
            (request.kind() == kind).then(|| (field.name.clone(), request))
        })
        .collect()
}

pub fn default_request(id: ProviderId, snapshot: &UniverseSnapshot) -> Option<ProviderRequest> {
    let vectors = observed_vector_properties(snapshot);
    match id {
        ProviderId::CoordinateFrame => Some(ProviderRequest::CoordinateFrame),
        ProviderId::StoredField => snapshot.fields.iter().find_map(|field| {
            let address = field.entries.first()?.address.clone();
            Some(ProviderRequest::StoredField {
                field_id: field.id.clone(),
                address,
            })
        }),
        ProviderId::PhenomenonPoints => Some(ProviderRequest::PhenomenonPoints {
            property_id: vectors.first()?.clone(),
            phenomenon_id: None,
        }),
        ProviderId::PhenomenonVectors => Some(ProviderRequest::PhenomenonVectors {
            position_property_id: vectors.first()?.clone(),
            property_id: vectors.get(1)?.clone(),
            phenomenon_id: None,
        }),
        ProviderId::ComputedVectors | ProviderId::ComputedScalars => snapshot
            .fields
            .iter()
            .filter_map(field_request)
            .find(|request| request.id() == id),
        ProviderId::Trajectories => Some(ProviderRequest::Trajectories {
            phenomenon_id: None,
        }),
        ProviderId::SpatialGeometry if !snapshot.spatial_geometry.is_empty() => {
            Some(ProviderRequest::SpatialGeometry)
        }
        ProviderId::SpatialGeometry => None,
        ProviderId::Custom(_) => None,
    }
}

pub fn field_request(field: &FieldSnapshot) -> Option<ProviderRequest> {
    let sampling = FieldSamplingLayout::default();
    match computed_field_value_kind(&field.value_type)? {
        ComputedFieldValueKind::Vector3 => Some(ProviderRequest::ComputedVectors {
            field_id: field.id.clone(),
            address: None,
            sampling,
        }),
        ComputedFieldValueKind::Scalar | ComputedFieldValueKind::BooleanOccupancy => {
            Some(ProviderRequest::ComputedScalars {
                field_id: field.id.clone(),
                address: None,
                sampling,
            })
        }
    }
}

pub fn stored_field_controls(
    ui: &mut egui::Ui,
    snapshot: &UniverseSnapshot,
    _observation: &ObservationContext,
    request: &mut ProviderRequest,
) {
    if let ProviderRequest::StoredField { field_id, address } = request {
        draw_stored_field(ui, snapshot, field_id, address);
    }
}

pub fn phenomenon_point_controls(
    ui: &mut egui::Ui,
    snapshot: &UniverseSnapshot,
    _observation: &ObservationContext,
    request: &mut ProviderRequest,
) {
    if let ProviderRequest::PhenomenonPoints { property_id, .. } = request {
        choose_property(
            ui,
            "Position property",
            &observed_vector_properties(snapshot),
            property_id,
        );
    }
}

pub fn phenomenon_vector_controls(
    ui: &mut egui::Ui,
    snapshot: &UniverseSnapshot,
    _observation: &ObservationContext,
    request: &mut ProviderRequest,
) {
    if let ProviderRequest::PhenomenonVectors {
        position_property_id,
        property_id,
        ..
    } = request
    {
        let properties = observed_vector_properties(snapshot);
        choose_property(ui, "Position property", &properties, position_property_id);
        choose_property(ui, "Vector property", &properties, property_id);
    }
}

pub fn computed_vector_controls(
    ui: &mut egui::Ui,
    snapshot: &UniverseSnapshot,
    observation: &ObservationContext,
    request: &mut ProviderRequest,
) {
    if let ProviderRequest::ComputedVectors {
        field_id,
        address,
        sampling,
    } = request
    {
        draw_computed_field(
            ui,
            snapshot,
            observation,
            field_id,
            address,
            sampling,
            DatasetKind::WorldVectors,
        );
    }
}

pub fn computed_scalar_controls(
    ui: &mut egui::Ui,
    snapshot: &UniverseSnapshot,
    observation: &ObservationContext,
    request: &mut ProviderRequest,
) {
    if let ProviderRequest::ComputedScalars {
        field_id,
        address,
        sampling,
    } = request
    {
        draw_computed_field(
            ui,
            snapshot,
            observation,
            field_id,
            address,
            sampling,
            DatasetKind::WorldScalars,
        );
    }
}

fn draw_stored_field(
    ui: &mut egui::Ui,
    snapshot: &UniverseSnapshot,
    field_id: &mut String,
    address: &mut String,
) {
    if snapshot.fields.is_empty() {
        ui.weak("No Fields are available.");
        return;
    }
    if !snapshot.fields.iter().any(|field| field.id == *field_id) {
        *field_id = snapshot.fields[0].id.clone();
    }
    let selected_field = snapshot
        .fields
        .iter()
        .find(|field| field.id == *field_id)
        .map_or_else(|| field_id.clone(), |field| field.name.clone());
    crate::ui::menu::selection(
        ui,
        selected_field,
        field_id,
        snapshot
            .fields
            .iter()
            .map(|field| (field.id.clone(), field.name.as_str())),
    );
    let Some(field) = snapshot.fields.iter().find(|field| field.id == *field_id) else {
        ui.weak("Selected Field is no longer available.");
        return;
    };
    if field.entries.is_empty() {
        ui.weak("This Field has no stored addresses.");
        return;
    }
    if !field.entries.iter().any(|entry| entry.address == *address) {
        *address = field.entries[0].address.clone();
    }
    ui.label("Address");
    crate::ui::menu::selection(
        ui,
        address.clone(),
        address,
        field
            .entries
            .iter()
            .map(|entry| (entry.address.clone(), entry.address.as_str())),
    );
}

fn draw_computed_field(
    ui: &mut egui::Ui,
    snapshot: &UniverseSnapshot,
    observation: &ObservationContext,
    field_id: &mut String,
    address: &mut Option<String>,
    sampling: &mut FieldSamplingLayout,
    kind: DatasetKind,
) {
    let mut seen = std::collections::BTreeSet::new();
    let fields: Vec<_> = snapshot
        .fields
        .iter()
        .filter(|field| seen.insert(field.id.clone()))
        .filter(
            |field| match (kind, computed_field_value_kind(&field.value_type)) {
                (DatasetKind::WorldVectors, Some(ComputedFieldValueKind::Vector3)) => true,
                (
                    DatasetKind::WorldScalars,
                    Some(ComputedFieldValueKind::Scalar | ComputedFieldValueKind::BooleanOccupancy),
                ) => true,
                _ => false,
            },
        )
        .collect();
    if fields.is_empty() {
        ui.weak("No compatible computed Field is available.");
        return;
    }
    if !fields.iter().any(|field| field.id == *field_id) {
        *field_id = fields[0].id.clone();
    }
    let selected_field = fields
        .iter()
        .find(|field| field.id == *field_id)
        .map_or_else(|| field_id.clone(), |field| field.name.clone());
    crate::ui::menu::selection(
        ui,
        selected_field,
        field_id,
        fields
            .iter()
            .map(|field| (field.id.clone(), field.name.as_str())),
    );
    let mut explicit = address.is_some();
    if ui.checkbox(&mut explicit, "Explicit address").changed() {
        *address = explicit.then(|| {
            observation
                .scale
                .specific()
                .or_else(|| snapshot.scales.first().map(String::as_str))
                .unwrap_or("0")
                .to_owned()
        });
    }
    if let Some(address) = address {
        ui.text_edit_singleline(address);
    }
    ui.collapsing("Sampling region", |ui| {
        draw_sampling_layout(
            ui,
            sampling,
            snapshot.spatial_extent.map(|extent| extent.radius),
        );
    });
}

fn draw_sampling_layout(
    ui: &mut egui::Ui,
    sampling: &mut FieldSamplingLayout,
    scale_radius: Option<f64>,
) {
    crate::ui::menu::selection(
        ui,
        match sampling.plane {
            SamplingPlane::Volume => "3D volume",
            SamplingPlane::Xy => "XY plane",
            SamplingPlane::Xz => "XZ plane",
            SamplingPlane::Yz => "YZ plane",
        },
        &mut sampling.plane,
        [
            (SamplingPlane::Volume, "3D volume"),
            (SamplingPlane::Xy, "XY plane"),
            (SamplingPlane::Xz, "XZ plane"),
            (SamplingPlane::Yz, "YZ plane"),
        ],
    );
    ui.checkbox(&mut sampling.fit_scale_extent, "Fit selected scale");
    if sampling.fit_scale_extent {
        if let Some(radius) = scale_radius.filter(|radius| radius.is_finite() && *radius > 0.0) {
            ui.weak(format!("Half-width: {:.4e} world units", radius * 1.25));
        } else {
            ui.weak("No spatial extent is available; using the manual region.");
        }
    }
    for (axis, label) in ["X", "Y", "Z"].into_iter().enumerate() {
        ui.horizontal(|ui| {
            ui.label(label);
            ui.add_enabled_ui(!sampling.fit_scale_extent, |ui| {
                ui.add(
                    crate::ui::numeric_field::WrappedDragValue::new(
                        &mut sampling.half_extent[axis],
                    )
                    .speed(0.1)
                    .range(0.0..=1.0e9),
                );
            });
            ui.add(
                crate::ui::numeric_field::WrappedDragValue::new(&mut sampling.counts[axis])
                    .range(1..=15),
            );
        });
    }
    let locations = sampling.locations([0.0; 3], scale_radius).len();
    ui.weak(format!("{locations} addresses per render"));
}

fn choose_property(ui: &mut egui::Ui, label: &str, properties: &[String], selected: &mut String) {
    if properties.is_empty() {
        ui.weak(format!(
            "No observed 3D vector properties are available for {label}."
        ));
        return;
    }
    if !properties.contains(selected) {
        *selected = properties[0].clone();
    }
    crate::ui::menu::selection(
        ui,
        selected.clone(),
        selected,
        properties
            .iter()
            .map(|property| (property.clone(), property.as_str())),
    );
}

pub fn observed_vector_properties(snapshot: &UniverseSnapshot) -> Vec<String> {
    let mut properties = Vec::new();
    for property in snapshot
        .phenomena
        .iter()
        .flat_map(|phenomenon| &phenomenon.properties)
    {
        if matches!(&property.value, InspectableValue::Vector(values) if values.len() == 3 && values.iter().all(|value| value.is_finite()))
            && !properties.contains(&property.id)
        {
            properties.push(property.id.clone());
        }
    }
    properties
}

pub fn source_label(request: &ProviderRequest, snapshot: &UniverseSnapshot) -> String {
    match request {
        ProviderRequest::CoordinateFrame => "World".into(),
        ProviderRequest::StoredField { field_id, .. }
        | ProviderRequest::ComputedVectors { field_id, .. } => snapshot
            .fields
            .iter()
            .find(|field| field.id == *field_id)
            .map(|field| field.name.clone())
            .unwrap_or_else(|| "Unavailable Field".into()),
        ProviderRequest::ComputedScalars { field_id, .. } => snapshot
            .fields
            .iter()
            .find(|field| field.id == *field_id)
            .map(|field| {
                if computed_field_value_kind(&field.value_type)
                    == Some(ComputedFieldValueKind::BooleanOccupancy)
                {
                    format!("{} · sampled occupancy", field.name)
                } else {
                    field.name.clone()
                }
            })
            .unwrap_or_else(|| "Unavailable Field".into()),
        ProviderRequest::PhenomenonPoints { property_id, .. }
        | ProviderRequest::PhenomenonVectors { property_id, .. } => property_label(property_id),
        ProviderRequest::Trajectories { .. } => "Trajectories".into(),
        ProviderRequest::SpatialGeometry => "Spatial geometry".into(),
        ProviderRequest::Custom { label, .. } => label.clone(),
    }
}

fn property_label(id: &str) -> String {
    id.split(['_', '-', '.'])
        .filter(|part| !part.is_empty())
        .map(|part| {
            let mut chars = part.chars();
            chars
                .next()
                .map(|first| first.to_uppercase().collect::<String>() + chars.as_str())
                .unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}
