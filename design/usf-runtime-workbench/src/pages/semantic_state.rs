//! Semantic-state adapter UI. Values and edits remain in the current POC
//! projection; this page does not perform orbital classification or propagation.
use crate::{
    canvas_navigation,
    viewport::{ViewMode, ViewState},
    visualization::{
        providers::{self, ProviderId, ProviderRequest},
        representations::{canvas, controls, MethodId, ViewInstance},
        Dataset, OrbitalSemantics,
    },
};
use eframe::egui;
use usf::{
    phenomenon::PhenomenonId,
    runtime::{InspectableValue, ObservationContext, RuntimeCommand, UniverseSnapshot},
};

#[derive(Default)]
pub struct SemanticStatePage {
    view: Option<ViewState>,
    feedback: Option<(bool, String)>,
}

impl SemanticStatePage {
    pub fn draw(
        &mut self,
        ui: &mut egui::Ui,
        snapshot: &UniverseSnapshot,
        observation: &mut ObservationContext,
    ) -> Option<RuntimeCommand> {
        self.ensure_view();
        let semantic = ProviderRequest {
            id: ProviderId::OrbitalSemantics,
            field_id: None,
            address: Some("0".into()),
            phenomenon_id: None,
        };
        let data = providers::provide(snapshot, observation, &semantic);
        let mut pending = None;
        let layout = if !uses_stacked_layout(ui.available_width()) {
            egui::Layout::left_to_right(egui::Align::Min)
        } else {
            egui::Layout::top_down(egui::Align::Min)
        };
        ui.allocate_ui_with_layout(ui.available_size(), layout, |ui| {
            ui.vertical(|ui| {
                ui.set_min_width(300.0);
                ui.heading("Current classification");
                ui.weak("Adapter over the POC's field-shaped orbital projection; transport shape does not define ontology.");
                match data {
                    Ok(data) => match &data.data {
                        Dataset::OrbitalSemantics(state) => {
                            draw_summary(ui, state, snapshot);
                            pending = draw_element_controls(ui, state, snapshot);
                        }
                        _ => {
                            ui.colored_label(egui::Color32::LIGHT_RED, "Provider returned an unexpected dataset.");
                        }
                    },
                    Err(error) => {
                        ui.colored_label(egui::Color32::LIGHT_RED, format!("Semantic projection unavailable: {error}"));
                        ui.label("Selection and the map remain available while semantic data is absent.");
                    }
                }
                if let Some((success, message)) = &self.feedback {
                    ui.colored_label(
                        if *success { egui::Color32::LIGHT_GREEN } else { egui::Color32::LIGHT_RED },
                        message,
                    );
                }
            });
            ui.separator();
            ui.vertical(|ui| {
                ui.heading("Scale 0 · world map");
                ui.label("This POC's orbital projection and paths are currently exposed at Scale 0. Points are manifestations of the mass state; paths are observed or supplied geometry.");
                if let Some(view) = &mut self.view {
                    draw_view_controls(ui, view);
                    controls::draw(ui, &mut view.instances, snapshot, observation);
                    let (rect, response) = ui.allocate_exact_size(
                        egui::vec2(
                            ui.available_width().max(250.0),
                            ui.available_height().max(300.0),
                        ),
                        egui::Sense::click_and_drag(),
                    );
                    canvas_navigation::handle_canvas(ui, &response, rect, view);
                    let painter = ui.painter_at(rect);
                    let output = canvas::draw_instances(&painter, rect, view, snapshot, observation);
                    for error in output.errors {
                        ui.colored_label(egui::Color32::LIGHT_RED, error);
                    }
                    if response.clicked() {
                        if let Some(pointer) = response.interact_pointer_pos() {
                            if let Some(hit) = output.points.iter().rev().find(|item| {
                                crate::viewport::project_world(item.point.position, view, rect)
                                    .is_some_and(|position| position.distance(pointer) <= item.radius_pixels + 4.0)
                            }) {
                                observation.selected_phenomenon = hit.point.phenomenon_id;
                            }
                        }
                    }
                }
                let active_geometry = snapshot.trajectories.iter().any(|path| {
                    path.kind == usf::runtime::TrajectoryKind::Geometry
                        && path.points.len() > 1
                        && observation.selected_phenomenon.is_none_or(|id| path.phenomenon_id == id)
                });
                if !active_geometry {
                    ui.weak("No active pair geometry is available. The map shows available histories and predictions only; no workbench orbit is inferred.");
                }
            });
        });
        pending
    }

    pub fn record_apply_result(&mut self, result: Result<(), String>) {
        self.feedback = Some(match result {
            Ok(()) => (
                true,
                "Orbital elements applied through the runtime command.".into(),
            ),
            Err(error) => (false, format!("Orbital edit rejected: {error}")),
        });
    }

    fn ensure_view(&mut self) {
        if self.view.is_some() {
            return;
        }
        let mut view = ViewState::default();
        view.mode = ViewMode::Xy;
        view.instances = vec![
            ViewInstance::new(
                ProviderRequest::new(ProviderId::CoordinateFrame),
                MethodId::Grid,
            )
            .unwrap(),
            ViewInstance::new(
                ProviderRequest {
                    id: ProviderId::PointMasses,
                    field_id: None,
                    address: Some("0".into()),
                    phenomenon_id: None,
                },
                MethodId::Points,
            )
            .unwrap(),
            ViewInstance::new(
                ProviderRequest::new(ProviderId::Trajectories),
                MethodId::Paths,
            )
            .unwrap(),
        ];
        self.view = Some(view);
    }
}

fn uses_stacked_layout(width: f32) -> bool {
    width < 900.0
}

fn draw_view_controls(ui: &mut egui::Ui, view: &mut ViewState) {
    ui.horizontal_wrapped(|ui| {
        for (mode, label) in [
            (ViewMode::Xy, "X/Y"),
            (ViewMode::Xz, "X/Z"),
            (ViewMode::Yz, "Y/Z"),
            (ViewMode::Perspective, "3D"),
        ] {
            ui.selectable_value(&mut view.mode, mode, label);
        }
    });
    ui.collapsing("Camera / world center", |ui| {
        for (index, axis) in ["X", "Y", "Z"].into_iter().enumerate() {
            ui.horizontal(|ui| {
                ui.label(axis);
                ui.add(
                    egui::DragValue::new(&mut view.center[index])
                        .speed(0.1)
                        .max_decimals(4),
                );
            });
        }
        if view.mode == ViewMode::Perspective {
            ui.add(
                egui::Slider::new(&mut view.yaw, -std::f64::consts::PI..=std::f64::consts::PI)
                    .text("Yaw"),
            );
            ui.add(egui::Slider::new(&mut view.pitch, -1.5..=1.5).text("Pitch"));
            ui.add(
                egui::DragValue::new(&mut view.distance)
                    .speed(0.1)
                    .range(0.1..=1.0e6)
                    .prefix("Distance "),
            );
        } else {
            ui.add(
                egui::DragValue::new(&mut view.range)
                    .speed(0.1)
                    .range(0.01..=1.0e6)
                    .prefix("Half range "),
            );
        }
    });
}

fn draw_summary(ui: &mut egui::Ui, state: &OrbitalSemantics, snapshot: &UniverseSnapshot) {
    ui.label(format!("Model: {}", state.active_model));
    ui.label(format!("Classification: {}", state.classification));
    ui.label(format!("Reason: {}", state.reason));
    ui.label(format!(
        "Pair: {}",
        state
            .pair
            .iter()
            .map(|id| phenomenon_name(snapshot, *id))
            .collect::<Vec<_>>()
            .join(" ↔ ")
    ));
    ui.label(format!(
        "Perturbation ratio: {:.5e}",
        state.perturbation_ratio
    ));
    ui.label(format!("Simulation time: {:.6}", state.simulation_time));
    ui.label(format!(
        "Barycenter: [{:.5}, {:.5}, {:.5}]",
        state.barycenter[0], state.barycenter[1], state.barycenter[2]
    ));
    if !state.angle_conventions.is_empty() {
        ui.collapsing("Angular conventions", |ui| {
            for (name, convention) in &state.angle_conventions {
                ui.label(format!("{name}: {convention}"));
            }
        });
    }
}

fn draw_element_controls(
    ui: &mut egui::Ui,
    state: &OrbitalSemantics,
    snapshot: &UniverseSnapshot,
) -> Option<RuntimeCommand> {
    let active = state.active_model == "kepler-two-body";
    let elements = state.elements.as_ref()?;
    if state.active_model != "kepler-two-body" {
        return None;
    }
    let mut values = [
        elements.semi_major_axis,
        elements.eccentricity,
        elements.inclination,
        elements.longitude_ascending_node,
        elements.argument_periapsis,
        elements.mean_anomaly,
    ];
    let mut changed = false;
    ui.separator();
    ui.strong("Live orbital controls");
    ui.label("Angles are radians. Changes are validated by the POC and applied to the live state.");
    ui.add_enabled_ui(active, |ui| {
        for (index, label) in [
            "Semi-major axis",
            "Eccentricity",
            "Inclination",
            "Ascending node",
            "Argument of periapsis",
            "Mean anomaly",
        ]
        .into_iter()
        .enumerate()
        {
            ui.horizontal(|ui| {
                ui.label(label);
                changed |= ui
                    .add(
                        egui::DragValue::new(&mut values[index])
                            .speed(0.01)
                            .max_decimals(6),
                    )
                    .changed();
            });
        }
    });
    if !active {
        return None;
    }
    if !changed {
        return None;
    }
    let field = snapshot
        .fields
        .iter()
        .find(|field| field.id == "orbital-semantics")?;
    let entry = field.entries.iter().find(|entry| entry.address == "0")?;
    let mut value = entry.value.clone();
    let InspectableValue::Record { fields, .. } = &mut value else {
        return None;
    };
    let Some((_, elements_value)) = fields.iter_mut().find(|(name, _)| name == "elements") else {
        return None;
    };
    let InspectableValue::Record { fields, .. } = elements_value else {
        return None;
    };
    for (name, number) in [
        ("semi_major_axis", values[0]),
        ("eccentricity", values[1]),
        ("inclination", values[2]),
        ("longitude_ascending_node", values[3]),
        ("argument_periapsis", values[4]),
        ("mean_anomaly", values[5]),
    ] {
        if let Some((_, value)) = fields.iter_mut().find(|(key, _)| key == name) {
            *value = InspectableValue::Scalar(number);
        }
    }
    Some(RuntimeCommand::SetFieldValue {
        field_id: "orbital-semantics".into(),
        address: "0".into(),
        value,
    })
}

fn phenomenon_name(snapshot: &UniverseSnapshot, id: PhenomenonId) -> String {
    snapshot
        .phenomena
        .iter()
        .find(|item| item.id == id)
        .map(|item| item.name.clone())
        .unwrap_or_else(|| format!("Phenomenon #{}", id.get()))
}

#[cfg(test)]
mod tests {
    use super::uses_stacked_layout;

    #[test]
    fn semantic_page_stacks_at_the_supported_narrow_window_width() {
        assert!(uses_stacked_layout(430.0));
        assert!(uses_stacked_layout(899.0));
        assert!(!uses_stacked_layout(900.0));
    }
}
