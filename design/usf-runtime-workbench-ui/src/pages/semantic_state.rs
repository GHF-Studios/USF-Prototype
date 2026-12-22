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
    workspace_layout::WorkspaceLayoutState,
};
use eframe::egui;
use usf::phenomenon::PhenomenonId;
use usf_runtime_api::{InspectableValue, ObservationContext, RuntimeCommand, UniverseSnapshot};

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
        layout: &mut WorkspaceLayoutState,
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
        let semantic_state = match &data {
            Ok(data) => match &data.data {
                Dataset::OrbitalSemantics(state) => Some(state),
                _ => None,
            },
            Err(_) => None,
        };
        let panes = layout.allocate(ui.available_rect_before_wrap());
        layout.interact(ui, &panes);
        if let Some(rect) = panes.browse {
            ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
                ui.heading("Classification");
                ui.weak("Current orbital semantic state supplied by the POC.");
                if let Some(state) = semantic_state {
                    draw_summary(ui, state, snapshot);
                } else if let Err(error) = &data {
                    ui.colored_label(
                        egui::Color32::LIGHT_RED,
                        format!("Semantic projection unavailable: {error}"),
                    );
                } else {
                    ui.colored_label(
                        egui::Color32::LIGHT_RED,
                        "Provider returned an unexpected dataset.",
                    );
                }
            });
        }
        ui.scope_builder(egui::UiBuilder::new().max_rect(panes.view), |ui| {
            ui.set_min_size(panes.view.size());
            ui.horizontal(|ui| {
                ui.menu_button("Workspace panes", |ui| {
                    ui.checkbox(&mut layout.browse_visible, "Browse");
                    ui.checkbox(&mut layout.inspect_visible, "Inspect");
                });
                ui.heading("Scale 0 · world map");
            });
            ui.label("Points are manifestations of the mass state; paths are observed or supplied geometry.");
            egui::ScrollArea::vertical().id_salt("semantic_map_view").show(ui, |ui| {
                if let Some(view) = &mut self.view {
                    controls::draw(ui, &mut view.instances, snapshot, observation);
                    let (rect, response) = ui.allocate_exact_size(
                        egui::vec2(ui.available_width().max(250.0), ui.available_height().max(300.0)),
                        egui::Sense::click_and_drag(),
                    );
                    canvas_navigation::handle_canvas(ui, &response, rect, view);
                    let painter = ui.painter_at(rect);
                    let output = canvas::draw_instances(&painter, rect, view, snapshot, observation);
                    for error in output.errors { ui.colored_label(egui::Color32::LIGHT_RED, error); }
                    if response.clicked() {
                        if let Some(pointer) = response.interact_pointer_pos() {
                            if let Some(hit) = output.points.iter().rev().find(|item| {
                                crate::viewport::project_world(item.point.position, view, rect)
                                    .is_some_and(|position| position.distance(pointer) <= item.radius_pixels + 4.0)
                            }) { observation.selected_phenomenon = hit.point.phenomenon_id; }
                        }
                    }
                }
                let active_geometry = snapshot.trajectories.iter().any(|path| {
                    path.kind == usf_runtime_api::TrajectoryKind::Geometry && path.points.len() > 1
                        && observation.selected_phenomenon.is_none_or(|id| path.phenomenon_id == id)
                });
                if !active_geometry { ui.weak("No active pair geometry is available. The map shows available histories and predictions only; no workbench orbit is inferred."); }
            });
        });
        if let Some(rect) = panes.inspector {
            ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
                ui.heading("Live orbital controls");
                ui.separator();
                if let Some(state) = semantic_state {
                    pending = draw_element_controls(ui, state, snapshot);
                } else {
                    ui.weak("Orbital controls are unavailable without a current classification.");
                }
                if let Some((success, message)) = &self.feedback {
                    ui.colored_label(
                        if *success {
                            egui::Color32::LIGHT_GREEN
                        } else {
                            egui::Color32::LIGHT_RED
                        },
                        message,
                    );
                }
            });
        }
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

fn draw_summary(ui: &mut egui::Ui, state: &OrbitalSemantics, snapshot: &UniverseSnapshot) {
    ui.label(format!("Model: {}", state.active_model));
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
        "Barycenter: [{:.5}, {:.5}, {:.5}]",
        state.barycenter[0], state.barycenter[1], state.barycenter[2]
    ));
    ui.label(format!(
        "Barycenter velocity: [{:.5}, {:.5}, {:.5}]",
        state.barycenter_velocity[0], state.barycenter_velocity[1], state.barycenter_velocity[2]
    ));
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
    ui.weak("For equatorial orbits, the ascending node convention is zero; argument of periapsis gives longitude of periapsis.");
    ui.weak("For circular orbits, argument of periapsis is zero; mean anomaly measures phase from the ascending node (+X when equatorial).");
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
    element_edit_command(snapshot, values)
}

fn element_edit_command(snapshot: &UniverseSnapshot, values: [f64; 6]) -> Option<RuntimeCommand> {
    let semantic = snapshot
        .semantic_states
        .iter()
        .find(|state| state.definition_id == "orbital-semantics")?;
    let InspectableValue::Record { fields, .. } = &semantic.value else {
        return None;
    };
    let Some((_, elements_value)) = fields.iter().find(|(name, _)| name == "elements") else {
        return None;
    };
    let mut value = elements_value.clone();
    let InspectableValue::Record { fields, .. } = &mut value else {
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
    Some(RuntimeCommand::SetSemanticStateValue {
        semantic_state_id: semantic.id.clone(),
        subject_ids: semantic.subject_ids.clone(),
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
    use super::*;

    #[test]
    fn live_controls_explain_orbital_angle_conventions_without_changing_state() {
        let mut session = crate::session::WorkbenchSession::new(usf_poc::gravity_poc(), 42);
        for _ in 0..4 {
            session.step();
        }
        let snapshot = session.observe();
        let Dataset::OrbitalSemantics(state) = providers::provide(
            &snapshot,
            session.context(),
            &ProviderRequest::new(ProviderId::OrbitalSemantics),
        )
        .unwrap()
        .data
        else {
            panic!("orbital dataset expected");
        };
        let context = egui::Context::default();
        let mut output = context.run_ui(egui::RawInput::default(), |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                assert!(draw_element_controls(ui, &state, &snapshot).is_none());
            });
        });
        output.textures_delta.clear();
        let visible_text = output
            .shapes
            .iter()
            .filter_map(|shape| {
                if let egui::Shape::Text(text) = &shape.shape {
                    Some(text.galley.text())
                } else {
                    None
                }
            })
            .collect::<Vec<_>>()
            .join("\n");
        assert!(visible_text.contains("radians"));
        assert!(visible_text.contains("equatorial"), "{visible_text}");
        assert!(visible_text.contains("circular"), "{visible_text}");
        assert!(visible_text.contains("zero"), "{visible_text}");
        assert_eq!(session.observe().semantic_states, snapshot.semantic_states);
    }

    #[test]
    fn live_element_controls_read_semantic_observation_and_apply_only_elements() {
        let mut session = crate::session::WorkbenchSession::new(usf_poc::gravity_poc(), 42);
        for _ in 0..4 {
            session.step();
        }
        let before = session.observe();
        let Dataset::OrbitalSemantics(state) = providers::provide(
            &before,
            session.context(),
            &ProviderRequest::new(ProviderId::OrbitalSemantics),
        )
        .unwrap()
        .data
        else {
            panic!("orbital dataset expected");
        };
        let elements = state.elements.unwrap();
        let command = element_edit_command(
            &before,
            [
                3.0,
                elements.eccentricity,
                elements.inclination,
                elements.longitude_ascending_node,
                elements.argument_periapsis,
                elements.mean_anomaly,
            ],
        )
        .expect("active orbit should be editable through its semantic observation");
        let RuntimeCommand::SetSemanticStateValue {
            semantic_state_id,
            value: InspectableValue::Record { type_name, .. },
            ..
        } = &command
        else {
            panic!("orbital element command expected");
        };
        assert_eq!(semantic_state_id, &before.semantic_states[0].id);
        assert_eq!(type_name, "OrbitalElements");
        session.apply(command).unwrap();
        let after = session.observe();
        assert_ne!(before.phenomena, after.phenomena);
        assert_eq!(before.fields, after.fields);
        let Dataset::OrbitalSemantics(state) = providers::provide(
            &after,
            session.context(),
            &ProviderRequest::new(ProviderId::OrbitalSemantics),
        )
        .unwrap()
        .data
        else {
            panic!("orbital dataset expected");
        };
        assert_eq!(state.elements.unwrap().semi_major_axis, 3.0);
        assert!(after.fields.is_empty());
    }

    #[test]
    fn semantic_edit_feedback_is_visible_and_page_view_persists() {
        let mut page = SemanticStatePage::default();
        page.ensure_view();
        let view = page.view.as_mut().unwrap();
        view.center = [12.0, -4.0, 3.0];
        view.range = 42.0;
        page.record_apply_result(Ok(()));
        assert_eq!(page.view.as_ref().unwrap().center, [12.0, -4.0, 3.0]);
        assert_eq!(page.view.as_ref().unwrap().range, 42.0);
        assert_eq!(page.feedback.as_ref().unwrap().0, true);
        assert!(page.feedback.as_ref().unwrap().1.contains("applied"));
        page.record_apply_result(Err("invalid elements".into()));
        assert_eq!(page.feedback.as_ref().unwrap().0, false);
        assert!(page
            .feedback
            .as_ref()
            .unwrap()
            .1
            .contains("invalid elements"));
    }
}
