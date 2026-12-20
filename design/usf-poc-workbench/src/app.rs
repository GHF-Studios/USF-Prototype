use crate::runtime::{
    ComputedFieldSample, EguiWorkbenchContent, FieldAddress, FieldEntrySnapshot, FieldSnapshot,
    CompiledFieldUseSnapshot, CompiledInputSnapshot, CompiledNodeSnapshot, InspectableValue,
    PhenomenonSnapshot, RuntimeView, WorkbenchBackend, WorkbenchCommand, WorkbenchPage,
    WorkbenchSnapshot,
};
use crate::session::WorkbenchSession;
use eframe::egui::{self, Color32, Pos2, Sense, Stroke, Vec2};
use usf_poc::runtime::SpatialScale;
use usf_poc::{
    gravity::{GravitationalField, GravitySettings, Vec3},
    phenomena::PhenomenonId,
};

pub struct PocWorkbench {
    session: WorkbenchSession,
    settings_draft: GravitySettings,
    notice: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct GravitySettingRow {
    name: &'static str,
    active: f64,
}

fn gravity_setting_rows(active: GravitySettings) -> [GravitySettingRow; 3] {
    [
        GravitySettingRow {
            name: "dt",
            active: active.dt,
        },
        GravitySettingRow {
            name: "G",
            active: active.gravitational_constant,
        },
        GravitySettingRow {
            name: "softening",
            active: active.softening,
        },
    ]
}

impl PocWorkbench {
    pub fn new(seed: u64) -> Self {
        let session = WorkbenchSession::new(seed);
        Self {
            settings_draft: session.settings(),
            session,
            notice: None,
        }
    }

    fn scale_selector(&mut self, view: &mut RuntimeView, scales: &[i32], ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            for index in scales.iter().copied() {
                if ui
                    .selectable_label(view.scale == index, index.to_string())
                    .clicked()
                {
                    view.scale = index;
                }
            }
        });
    }

    fn radar(&mut self, view: &mut RuntimeView, ui: &mut egui::Ui) {
        let available = ui.available_size();
        let side = available.x.min((available.y - 28.0).max(240.0)).max(240.0);
        let (rect, response) = ui.allocate_exact_size(Vec2::splat(side), Sense::click());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 4.0, Color32::from_rgb(15, 23, 31));
        painter.rect_stroke(
            rect,
            4.0,
            Stroke::new(1.0, Color32::from_rgb(66, 82, 96)),
            egui::StrokeKind::Inside,
        );
        let center = rect.center();
        painter.line_segment(
            [
                Pos2::new(rect.left(), center.y),
                Pos2::new(rect.right(), center.y),
            ],
            Stroke::new(1.0, Color32::from_gray(52)),
        );
        painter.line_segment(
            [
                Pos2::new(center.x, rect.top()),
                Pos2::new(center.x, rect.bottom()),
            ],
            Stroke::new(1.0, Color32::from_gray(52)),
        );

        if let Some(masses) = self.session.masses_at(SpatialScale::new(view.scale)) {
            if let Ok(field) = GravitationalField::new(masses, self.session.settings()) {
                for row in 0..7 {
                    for column in 0..7 {
                        let u = (column as f64 + 0.5) / 7.0;
                        let v = (row as f64 + 0.5) / 7.0;
                        let world = Vec3([
                            view.position[0] + (u - 0.5) * 2.0 * view.radius,
                            view.position[1] + (0.5 - v) * 2.0 * view.radius,
                            view.position[2],
                        ]);
                        let Ok(acceleration) = field.sample(world) else {
                            continue;
                        };
                        let magnitude = acceleration.magnitude();
                        if magnitude <= f64::EPSILON {
                            continue;
                        }
                        let direction = Vec2::new(
                            (acceleration.0[0] / magnitude) as f32,
                            -(acceleration.0[1] / magnitude) as f32,
                        );
                        let start = Pos2::new(
                            rect.left() + u as f32 * rect.width(),
                            rect.top() + v as f32 * rect.height(),
                        );
                        let length = (3.0 + magnitude.sqrt() * 4.0).clamp(3.0, 10.0) as f32;
                        painter.arrow(
                            start,
                            direction * length,
                            Stroke::new(1.2, Color32::from_rgb(90, 160, 190)),
                        );
                    }
                }
            }
        }

        painter.circle_stroke(center, 5.0, Stroke::new(1.0, Color32::LIGHT_GRAY));
        painter.text(
            center + Vec2::new(9.0, -9.0),
            egui::Align2::LEFT_BOTTOM,
            "viewpoint",
            egui::FontId::proportional(12.0),
            Color32::LIGHT_GRAY,
        );
        if let Some(masses) = self
            .session
            .masses_at(SpatialScale::new(view.scale))
            .map(<[usf_poc::gravity::PointMass]>::to_vec)
        {
            for body in &masses {
                let x = (body.position.0[0] - view.position[0]) / (2.0 * view.radius);
                let y = (body.position.0[1] - view.position[1]) / (2.0 * view.radius);
                if (-0.5..=0.5).contains(&x) && (-0.5..=0.5).contains(&y) {
                    let point = Pos2::new(
                        rect.left() + ((x + 0.5) as f32) * rect.width(),
                        rect.bottom() - ((y + 0.5) as f32) * rect.height(),
                    );
                    let color = if view.selected_phenomenon == Some(body.phenomenon.0) {
                        Color32::from_rgb(255, 190, 75)
                    } else {
                        Color32::from_rgb(105, 205, 255)
                    };
                    painter.circle_filled(point, 7.0, color);
                    let label = self
                        .session
                        .phenomenon(body.phenomenon)
                        .map_or_else(|| format!("#{}", body.phenomenon.0), |p| p.name.clone());
                    painter.text(
                        point + Vec2::new(10.0, -8.0),
                        egui::Align2::LEFT_BOTTOM,
                        label,
                        egui::FontId::proportional(13.0),
                        color,
                    );
                }
            }
        }
        if response.clicked() {
            if let Some(pointer) = response.interact_pointer_pos() {
                let uv = [
                    ((pointer.x - rect.left()) / rect.width()) as f64,
                    ((pointer.y - rect.top()) / rect.height()) as f64,
                ];
                if uv.iter().all(|coordinate| (0.0..=1.0).contains(coordinate)) {
                    view.position[0] += (uv[0] - 0.5) * 2.0 * view.radius;
                    view.position[1] += (0.5 - uv[1]) * 2.0 * view.radius;
                }
            }
        }
    }

    fn viewpoint_controls(&mut self, view: &mut RuntimeView, ui: &mut egui::Ui) {
        ui.label("Viewpoint in gravity example coordinates");
        ui.horizontal(|ui| {
            for (axis, name) in ["x", "y", "z"].into_iter().enumerate() {
                ui.label(name);
                ui.add(
                    egui::DragValue::new(&mut view.position[axis])
                        .speed(0.01)
                        .max_decimals(9),
                );
            }
            ui.label("view radius");
            ui.add(
                egui::DragValue::new(&mut view.radius)
                    .speed(0.05)
                    .range(0.01..=1_000_000.0),
            );
        });
    }

    fn draw_poc_inspector(
        &mut self,
        snapshot: &WorkbenchSnapshot,
        view: &mut RuntimeView,
        ui: &mut egui::Ui,
    ) {
        ui.heading("Inspector");
        ui.separator();
        self.viewpoint_controls(view, ui);
        ui.add_space(12.0);
        ui.heading(format!("PointMasses · Scale {}", view.scale));
        let masses_at_scale = self
            .session
            .masses_at(SpatialScale::new(view.scale))
            .map(<[usf_poc::gravity::PointMass]>::to_vec);
        let mass_ids = masses_at_scale
            .as_deref()
            .unwrap_or_default()
            .iter()
            .map(|body| body.phenomenon.0)
            .collect::<Vec<_>>();
        reconcile_phenomenon_selection(view, &snapshot.phenomena, &mass_ids);

        let Some(mut masses) = masses_at_scale else {
            let selected_name = view
                .selected_phenomenon
                .and_then(|id| snapshot.phenomena.iter().find(|item| item.id == id))
                .map_or("The selected Phenomenon", |item| item.name.as_str());
            ui.label(format!(
                "{selected_name} has no PointMasses value at Scale {} in the current POC.",
                view.scale
            ));
            return;
        };
        ui.horizontal(|ui| {
            for body in &masses {
                if ui
                    .selectable_label(
                        view.selected_phenomenon == Some(body.phenomenon.0),
                        self.session
                            .phenomenon(body.phenomenon)
                            .map_or_else(|| format!("#{}", body.phenomenon.0), |p| p.name.clone()),
                    )
                    .clicked()
                {
                    view.selected_phenomenon = Some(body.phenomenon.0);
                }
            }
        });
        let Some(body_index) = masses
            .iter()
            .position(|body| Some(body.phenomenon.0) == view.selected_phenomenon)
        else {
            ui.label("The selected Phenomenon has no point-mass state at this scale.");
            return;
        };
        let body = &mut masses[body_index];
        let mut changed = false;
        ui.horizontal(|ui| {
            ui.label("mass");
            changed |= ui
                .add(
                    egui::DragValue::new(&mut body.mass)
                        .speed(0.01)
                        .range(0.001..=1_000_000.0),
                )
                .changed();
        });
        ui.label("position");
        changed |= vector_editor(ui, &mut body.position);
        ui.label("velocity");
        changed |= vector_editor(ui, &mut body.velocity);
        if changed && !self.session.edit_body(body.phenomenon, *body) {
            self.notice = Some("Body values must be finite and mass must be positive.".into());
        }
        ui.label("Edits update the live field and become the reset state.");
    }

    fn draw_settings(&mut self, snapshot: &WorkbenchSnapshot, ui: &mut egui::Ui) {
        ui.heading("Gravity definition");
        ui.label("This prototype's gravity rule is an update closure.");
        ui.label("Edit the draft; the running universe keeps the active values until applied.");
        ui.add_space(8.0);
        let rows = gravity_setting_rows(self.session.settings());
        egui::Grid::new("gravity_definition_settings")
            .num_columns(3)
            .striped(true)
            .show(ui, |ui| {
                ui.strong("Setting");
                ui.strong("Active");
                ui.strong("Draft");
                ui.end_row();
                for row in rows {
                    ui.label(row.name);
                    ui.monospace(format!("{:.9}", row.active));
                    let (value, speed) = match row.name {
                        "dt" => (&mut self.settings_draft.dt, 0.001),
                        "G" => (&mut self.settings_draft.gravitational_constant, 0.01),
                        "softening" => (&mut self.settings_draft.softening, 0.01),
                        _ => unreachable!("gravity setting rows have fixed names"),
                    };
                    ui.add(egui::DragValue::new(value).speed(speed).max_decimals(9));
                    ui.end_row();
                }
            });
        if ui.button("Apply draft and reset simulation").clicked() {
            if self.session.apply_settings(self.settings_draft) {
                self.notice = Some("Applied gravity definition and reset the universe.".into());
            } else {
                self.notice = Some(
                    "Settings must be finite; dt and softening positive, G nonnegative.".into(),
                );
            }
        }
        ui.add_space(10.0);
        ui.label("Apply replaces the active gravity settings, restores current scene inputs, and clears elapsed updates.");
        ui.add_space(16.0);
        ui.separator();
        ui.heading("Compiled Rust composition");
        ui.label("Generated call order from the validated build graph. Port types and field access are authored in the Rust-unit catalogue; Rust compilation checks the generated calls.");
        if snapshot.compiled_composition.is_empty() {
            ui.label("No compiled graph description was provided by this POC.");
        }
        for (index, node) in snapshot.compiled_composition.iter().enumerate() {
            ui.group(|ui| {
                ui.horizontal(|ui| {
                    ui.strong(format!("{:02} · {}", index + 1, node.id));
                    ui.label(format!("Rust unit: {}", node.unit));
                    if let Some(variant) = &node.variant {
                        ui.label(format!("configuration: {variant}"));
                    }
                });
                ui.monospace(node.callable.as_str());
                for input in &node.inputs {
                    ui.label(format!(
                        "input {}: {} from {}.{} ({})",
                        input.port,
                        input.value_type,
                        input.source_node,
                        input.source_port,
                        input.transfer
                    ));
                }
                for field in &node.fields {
                    ui.label(format!(
                        "field {}: {} at {} · binding {} · key {} · {}",
                        field.port,
                        field.value_type,
                        field.address_type,
                        field.binding_id,
                        field.rust_key_type,
                        field.access
                    ));
                }
            });
        }
    }

    fn draw_phenomena_actions(
        &mut self,
        _snapshot: &WorkbenchSnapshot,
        view: &mut RuntimeView,
        ui: &mut egui::Ui,
    ) -> bool {
        let mut changed = false;
        ui.add_space(12.0);
        if ui.button("Add point mass at viewpoint").clicked() {
            changed = true;
            match self
                .session
                .add_body(1.0, Vec3(view.position), Vec3([0.0; 3]))
            {
                Ok(id) => {
                    view.scale = 0;
                    view.selected_phenomenon = Some(id.0);
                    self.notice = Some(format!("Added point mass #{} to the current scene.", id.0));
                    changed = true;
                }
                Err(error) => self.notice = Some(format!("Point mass was not added: {error:?}")),
            }
        }
        if let Some(selected) = view.selected_phenomenon.map(PhenomenonId) {
            let can_remove = !usf_poc::phenomena::is_permanent(selected)
                && self.session.phenomenon(selected).is_some();
            if ui
                .add_enabled(can_remove, egui::Button::new("Remove selected point mass"))
                .clicked()
            {
                changed = true;
                if self.session.remove_body(selected) {
                    self.notice = Some(format!(
                        "Removed point mass #{} from the current scene.",
                        selected.0
                    ));
                }
            }
        }
        ui.label("Mass A and Mass B are permanent. Added masses can be removed; Reset keeps scene edits and restarts the motion.");
        changed
    }
}

impl WorkbenchBackend for PocWorkbench {
    fn snapshot(&self, view: &RuntimeView) -> WorkbenchSnapshot {
        let fields = self
            .session
            .masses_at(SpatialScale::new(0))
            .map(|masses| {
                vec![FieldSnapshot {
                    id: "point_masses".into(),
                    name: "PointMasses".into(),
                    address_type: "SpatialScale".into(),
                    value_type: "Vec<PointMass>".into(),
                    entries: vec![FieldEntrySnapshot {
                        address: FieldAddress::Scale(0),
                        value: InspectableValue::Sequence(
                            masses
                                .iter()
                                .map(|body| InspectableValue::Record {
                                    type_name: "PointMass".into(),
                                    fields: vec![
                                        (
                                            "Phenomenon ID".into(),
                                            InspectableValue::PhenomenonRef(body.phenomenon.0),
                                        ),
                                        ("mass".into(), InspectableValue::Scalar(body.mass)),
                                        (
                                            "position".into(),
                                            InspectableValue::Vector3(body.position.0),
                                        ),
                                        (
                                            "velocity".into(),
                                            InspectableValue::Vector3(body.velocity.0),
                                        ),
                                    ],
                                })
                                .collect(),
                        ),
                    }],
                }]
            })
            .unwrap_or_default();
        let computed_field_samples = self
            .session
            .masses_at(SpatialScale::new(view.scale))
            .map(|masses| {
                let Ok(field) = GravitationalField::new(masses, self.session.settings()) else {
                    return Vec::new();
                };
                let Ok(acceleration) = field.sample(Vec3(view.position)) else {
                    return Vec::new();
                };
                vec![ComputedFieldSample {
                    field_id: "gravitational_acceleration".into(),
                    source_field_id: "point_masses".into(),
                    field_name: "Gravitational acceleration".into(),
                    description: "Sampled from the computed 3D gravitational interaction field, using current PointMasses as its sources.".into(),
                    address: FieldAddress::Scale(view.scale),
                    location: view.position,
                    value: InspectableValue::Vector3(acceleration.0),
                }]
            })
            .unwrap_or_default();

        WorkbenchSnapshot {
            seed: self.session.seed(),
            update_count: self.session.update_count(),
            status: self
                .notice
                .clone()
                .unwrap_or_else(|| "Gravity POC · 36 configured scales · 2D radar".into()),
            scales: self.session.spatial_scale_indices().collect(),
            fields,
            phenomena: self
                .session
                .phenomena()
                .iter()
                .map(|phenomenon| PhenomenonSnapshot {
                    id: phenomenon.id.0,
                    name: phenomenon.name.clone(),
                    kind: phenomenon.kind.clone(),
                    parent_id: phenomenon.parent.map(|parent| parent.0),
                })
                .collect(),
            computed_field_samples,
            compiled_composition: self
                .session
                .compiled_composition()
                .iter()
                .map(|node| CompiledNodeSnapshot {
                    id: node.id.into(),
                    unit: node.unit.into(),
                    variant: node.variant.map(str::to_owned),
                    callable: node.callable.into(),
                    inputs: node
                        .inputs
                        .iter()
                        .map(|input| CompiledInputSnapshot {
                            port: input.port.into(),
                            value_type: input.value_type.into(),
                            source_node: input.source_node.into(),
                            source_port: input.source_port.into(),
                            transfer: input.transfer.into(),
                        })
                        .collect(),
                    fields: node
                        .fields
                        .iter()
                        .map(|field| CompiledFieldUseSnapshot {
                            binding_id: field.binding_id.into(),
                            port: field.port.into(),
                            value_type: field.value_type.into(),
                            address_type: field.address_type.into(),
                            rust_key_type: field.rust_key_type.into(),
                            access: field.access.into(),
                        })
                        .collect(),
                })
                .collect(),
        }
    }

    fn apply(&mut self, command: WorkbenchCommand) {
        match command {
            WorkbenchCommand::Step => {
                if let Err(error) = self.session.step() {
                    self.notice = Some(format!("Gravity update rejected: {error:?}"));
                } else {
                    self.notice = None;
                }
            }
            WorkbenchCommand::Reset => {
                self.session.reset();
                self.settings_draft = self.session.settings();
                self.notice = Some("Reset to the current scene's initial state.".into());
            }
        }
    }
}

impl EguiWorkbenchContent for PocWorkbench {
    fn draw_page(
        &mut self,
        page: WorkbenchPage,
        snapshot: &WorkbenchSnapshot,
        view: &mut RuntimeView,
        ui: &mut egui::Ui,
    ) {
        match page {
            WorkbenchPage::Universe => {
                ui.label("Scale view · top down (x/y projection; z does not affect the radar)");
                self.scale_selector(view, &snapshot.scales, ui);
                ui.add_space(8.0);
                if self
                    .session
                    .masses_at(SpatialScale::new(view.scale))
                    .is_some()
                {
                    self.radar(view, ui);
                    ui.label(
                        "Click the radar to move the viewpoint in x/y. Scale and z stay unchanged.",
                    );
                } else {
                    ui.add_space(24.0);
                    ui.label(format!(
                        "No PointMasses value is defined at Scale {}.",
                        view.scale
                    ));
                    ui.label("This only describes this field in the current POC.");
                }
            }
            WorkbenchPage::Definition => self.draw_settings(snapshot, ui),
            WorkbenchPage::Scales | WorkbenchPage::Fields => {}
            WorkbenchPage::Phenomena => {}
            WorkbenchPage::SemanticState => {
                ui.label("Semantic state is not represented in this executable yet.");
            }
        }
    }
    fn draw_phenomena_actions(
        &mut self,
        snapshot: &WorkbenchSnapshot,
        view: &mut RuntimeView,
        ui: &mut egui::Ui,
    ) -> bool {
        self.draw_phenomena_actions(snapshot, view, ui)
    }
    fn draw_inspector(
        &mut self,
        snapshot: &WorkbenchSnapshot,
        view: &mut RuntimeView,
        ui: &mut egui::Ui,
    ) {
        self.draw_poc_inspector(snapshot, view, ui);
    }
}

fn reconcile_phenomenon_selection(
    view: &mut RuntimeView,
    phenomena: &[crate::runtime::PhenomenonSnapshot],
    point_mass_ids: &[u64],
) {
    if view
        .selected_phenomenon
        .is_some_and(|selected| phenomena.iter().any(|item| item.id == selected))
    {
        return;
    }

    // Missing/stale selections return to the first body; with no body, select the stable root.
    view.selected_phenomenon = point_mass_ids
        .iter()
        .copied()
        .find(|id| phenomena.iter().any(|item| item.id == *id))
        .or_else(|| {
            phenomena
                .iter()
                .find(|item| item.parent_id.is_none())
                .map(|root| root.id)
        });
}

fn vector_editor(ui: &mut egui::Ui, vector: &mut Vec3) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        for (axis, name) in ["x", "y", "z"].into_iter().enumerate() {
            ui.label(name);
            changed |= ui
                .add(
                    egui::DragValue::new(&mut vector.0[axis])
                        .speed(0.01)
                        .max_decimals(9),
                )
                .changed();
        }
    });
    changed
}

#[cfg(test)]
mod tests {
    use super::{gravity_setting_rows, reconcile_phenomenon_selection, PocWorkbench};
    use crate::runtime::{
        FieldAddress, InspectableValue, PhenomenonSnapshot, RuntimeView, WorkbenchBackend,
    };
    use usf_poc::gravity::{GravitationalField, GravitySettings, Vec3, initial_masses};

    #[test]
    fn definition_rows_keep_active_settings_distinct_from_the_editable_draft() {
        let mut backend = PocWorkbench::new(42);
        assert!(backend.session.step().is_ok());
        backend.settings_draft.dt = 0.025;

        let rows = gravity_setting_rows(backend.session.settings());
        assert_eq!(rows[0].name, "dt");
        assert_eq!(rows[0].active, GravitySettings::default().dt);
        assert_eq!(backend.settings_draft.dt, 0.025);

        assert!(backend.session.apply_settings(backend.settings_draft));
        assert_eq!(backend.session.update_count(), 0);
        let applied = gravity_setting_rows(backend.session.settings());
        assert!(applied
            .iter()
            .zip([
                backend.settings_draft.dt,
                backend.settings_draft.gravitational_constant,
                backend.settings_draft.softening,
            ])
            .all(|(row, draft)| row.active == draft));
    }

    #[test]
    fn snapshot_keeps_field_addresses_values_and_phenomena_separate() {
        let backend = PocWorkbench::new(42);
        let snapshot = backend.snapshot(&RuntimeView::default());

        assert_eq!(snapshot.scales, (0..=35).collect::<Vec<_>>());
        assert_eq!(snapshot.fields.len(), 1);
        let field = &snapshot.fields[0];
        assert_eq!(field.name, "PointMasses");
        assert_eq!(field.address_type, "SpatialScale");
        assert_eq!(field.value_type, "Vec<PointMass>");
        assert_eq!(field.entries[0].address, FieldAddress::Scale(0));
        assert!(matches!(
            &field.entries[0].value,
            InspectableValue::Sequence(values) if values.len() == 2
        ));
        let InspectableValue::Sequence(values) = &field.entries[0].value else {
            panic!("PointMasses should project as a sequence");
        };
        let InspectableValue::Record { fields, .. } = &values[0] else {
            panic!("each point mass should project as a record");
        };
        assert_eq!(fields[0].1, InspectableValue::PhenomenonRef(1));
        assert_eq!(snapshot.phenomena.len(), 3);
        assert_eq!(
            snapshot.phenomena[1].parent_id,
            Some(snapshot.phenomena[0].id)
        );
        assert_eq!(snapshot.phenomena[0].kind, "POC grouping root");
        assert_eq!(
            snapshot.computed_field_samples[0].field_id,
            "gravitational_acceleration"
        );
        assert_eq!(snapshot.computed_field_samples[0].source_field_id, field.id);
        assert_eq!(
            snapshot.computed_field_samples[0].address,
            FieldAddress::Scale(0)
        );
        assert_eq!(
            snapshot
                .compiled_composition
                .iter()
                .map(|node| node.id.as_str())
                .collect::<Vec<_>>(),
            ["initial-masses", "initialize-masses", "advance-masses"]
        );
        assert_eq!(snapshot.compiled_composition[0].variant.as_deref(), Some("scene"));
        assert_eq!(
            snapshot.compiled_composition[0].callable,
            "crate::definition::gravity::take_initial_masses"
        );
        assert_eq!(
            snapshot.compiled_composition[1].inputs[0].source_node,
            "initial-masses"
        );
        assert_eq!(
            snapshot.compiled_composition[2].fields[0].access,
            "read_write"
        );
        assert_eq!(snapshot.computed_field_samples[0].location, [0.0; 3]);
        assert_eq!(
            snapshot.computed_field_samples[0].value,
            InspectableValue::Vector3(
                GravitationalField::new(&initial_masses(), GravitySettings::default())
                    .unwrap()
                    .sample(Vec3([0.0; 3]))
                    .unwrap()
                    .0
            )
        );
    }

    #[test]
    fn changing_viewpoint_moves_only_the_derived_sample() {
        let backend = PocWorkbench::new(42);
        let initial = backend.snapshot(&RuntimeView::default());
        let viewed = backend.snapshot(&RuntimeView {
            position: [1.0, -2.0, 0.5],
            ..RuntimeView::default()
        });

        assert_eq!(viewed.fields, initial.fields);
        assert_eq!(viewed.phenomena, initial.phenomena);
        assert_eq!(viewed.update_count, initial.update_count);
        assert_eq!(viewed.computed_field_samples[0].location, [1.0, -2.0, 0.5]);
        assert_ne!(
            viewed.computed_field_samples,
            initial.computed_field_samples
        );
    }

    #[test]
    fn snapshot_tracks_added_and_removed_identity_in_both_field_and_hierarchy() {
        let mut backend = PocWorkbench::new(42);
        let id = backend
            .session
            .add_body(1.0, Vec3([0.0, 3.0, 0.0]), Vec3([0.0; 3]))
            .unwrap();
        let added = backend.snapshot(&RuntimeView::default());
        assert_eq!(added.phenomena.len(), 4);
        assert!(
            added
                .phenomena
                .iter()
                .any(|phenomenon| phenomenon.id == id.0)
        );
        assert!(matches!(
            &added.fields[0].entries[0].value,
            InspectableValue::Sequence(values)
                if values.iter().any(|value| matches!(value,
                    InspectableValue::Record { fields, .. }
                        if fields.iter().any(|(_, value)| *value == InspectableValue::PhenomenonRef(id.0))
                ))
        ));

        assert!(backend.session.remove_body(id));
        let removed = backend.snapshot(&RuntimeView::default());
        assert_eq!(removed.phenomena.len(), 3);
        assert!(
            !removed
                .phenomena
                .iter()
                .any(|phenomenon| phenomenon.id == id.0)
        );
        assert!(matches!(
            &removed.fields[0].entries[0].value,
            InspectableValue::Sequence(values)
                if values.iter().all(|value| !matches!(value,
                    InspectableValue::Record { fields, .. }
                        if fields.iter().any(|(_, value)| *value == InspectableValue::PhenomenonRef(id.0))
                ))
        ));
    }

    #[test]
    fn existing_hierarchy_selection_is_preserved_without_a_point_mass_at_selected_scale() {
        let root = PhenomenonSnapshot {
            id: 0,
            name: "Universe".into(),
            kind: "POC grouping root".into(),
            parent_id: None,
        };
        let body = PhenomenonSnapshot {
            id: 1,
            name: "Mass A".into(),
            kind: "Point mass".into(),
            parent_id: Some(root.id),
        };
        let mut view = RuntimeView {
            scale: 35,
            selected_phenomenon: Some(root.id),
            ..RuntimeView::default()
        };

        reconcile_phenomenon_selection(&mut view, &[root, body], &[]);

        assert_eq!(view.selected_phenomenon, Some(0));
    }

    #[test]
    fn missing_selection_uses_first_point_mass_then_root_as_stable_fallback() {
        let phenomena = [
            PhenomenonSnapshot {
                id: 0,
                name: "Universe".into(),
                kind: "POC grouping root".into(),
                parent_id: None,
            },
            PhenomenonSnapshot {
                id: 1,
                name: "Mass A".into(),
                kind: "Point mass".into(),
                parent_id: Some(0),
            },
        ];
        let mut view = RuntimeView::default();

        reconcile_phenomenon_selection(&mut view, &phenomena, &[1]);
        assert_eq!(view.selected_phenomenon, Some(1));

        view.selected_phenomenon = Some(99);
        reconcile_phenomenon_selection(&mut view, &phenomena, &[1]);
        assert_eq!(view.selected_phenomenon, Some(1));

        view.selected_phenomenon = Some(99);
        reconcile_phenomenon_selection(&mut view, &phenomena, &[]);
        assert_eq!(view.selected_phenomenon, Some(0));
    }
}
