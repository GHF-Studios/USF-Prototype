use super::{Viewpoint, WorkbenchPage, WorkbenchSession};
use crate::gravity::{GravitySettings, Vec3};
use eframe::egui::{self, Color32, Pos2, Sense, Stroke, Vec2};
use std::time::Duration;
use usf::scale::SpatialScale;

const SCALE_COUNT: usize = 36;
const UPDATE_INTERVAL: Duration = Duration::from_millis(10);

pub struct WorkbenchApp {
    session: WorkbenchSession,
    viewpoint: Viewpoint,
    page: WorkbenchPage,
    selected_body: usize,
    settings_draft: GravitySettings,
    running: bool,
    next_update: std::time::Instant,
    notice: Option<String>,
}

impl WorkbenchApp {
    pub fn new(_creation: &eframe::CreationContext<'_>) -> Self {
        let session = WorkbenchSession::new(42);
        Self {
            settings_draft: session.settings(),
            session,
            viewpoint: Viewpoint::new(SpatialScale::new(0), Vec3([0.0; 3]), 2.0),
            page: WorkbenchPage::Universe,
            selected_body: 0,
            running: false,
            next_update: std::time::Instant::now() + UPDATE_INTERVAL,
            notice: None,
        }
    }

    fn page_label(page: WorkbenchPage) -> &'static str {
        match page {
            WorkbenchPage::Universe => "Universe",
            WorkbenchPage::Definition => "Definition / Kernels",
            WorkbenchPage::Scales => "Scales",
            WorkbenchPage::Fields => "Fields",
            WorkbenchPage::Phenomena => "Phenomena",
            WorkbenchPage::SemanticState => "Semantic state",
        }
    }

    fn scale_selector(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            for index in 0..SCALE_COUNT {
                if ui
                    .selectable_label(
                        self.viewpoint.scale().index() == index as i32,
                        index.to_string(),
                    )
                    .clicked()
                {
                    self.viewpoint.set_scale(SpatialScale::new(index as i32));
                }
            }
        });
    }

    fn radar(&mut self, ui: &mut egui::Ui) {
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
        for fraction in [-0.5_f32, 0.5] {
            let x = center.x + fraction * rect.width();
            let y = center.y + fraction * rect.height();
            painter.line_segment(
                [Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())],
                Stroke::new(0.5, Color32::from_gray(34)),
            );
            painter.line_segment(
                [Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)],
                Stroke::new(0.5, Color32::from_gray(34)),
            );
        }

        let scale = self.viewpoint.scale();
        let position = self.viewpoint.position();
        let radius = self.viewpoint.view_radius();
        painter.circle_stroke(center, 5.0, Stroke::new(1.0, Color32::LIGHT_GRAY));
        painter.text(
            center + Vec2::new(9.0, -9.0),
            egui::Align2::LEFT_BOTTOM,
            "viewpoint",
            egui::FontId::proportional(12.0),
            Color32::LIGHT_GRAY,
        );

        if let Some(masses) = self.session.masses_at(scale).copied() {
            for (index, body) in masses.iter().enumerate() {
                let x = (body.position.0[0] - position.0[0]) / (2.0 * radius);
                let y = (body.position.0[1] - position.0[1]) / (2.0 * radius);
                if (-0.5..=0.5).contains(&x) && (-0.5..=0.5).contains(&y) {
                    let point = Pos2::new(
                        rect.left() + ((x + 0.5) as f32) * rect.width(),
                        rect.bottom() - ((y + 0.5) as f32) * rect.height(),
                    );
                    let color = if index == self.selected_body {
                        Color32::from_rgb(255, 190, 75)
                    } else {
                        Color32::from_rgb(105, 205, 255)
                    };
                    painter.circle_filled(point, 7.0, color);
                    painter.text(
                        point + Vec2::new(10.0, -8.0),
                        egui::Align2::LEFT_BOTTOM,
                        format!("M{}", index + 1),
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
                self.viewpoint.move_to_radar(uv);
            }
        }
    }

    fn viewpoint_controls(&mut self, ui: &mut egui::Ui) {
        ui.label("Viewpoint in gravity example coordinates");
        let mut position = self.viewpoint.position();
        let mut changed = false;
        ui.horizontal(|ui| {
            for (axis, name) in ["x", "y", "z"].into_iter().enumerate() {
                ui.label(name);
                changed |= ui
                    .add(
                        egui::DragValue::new(&mut position.0[axis])
                            .speed(0.01)
                            .max_decimals(9),
                    )
                    .changed();
            }
            ui.label("view radius");
            let mut radius = self.viewpoint.view_radius();
            if ui
                .add(
                    egui::DragValue::new(&mut radius)
                        .speed(0.05)
                        .range(0.01..=1_000_000.0),
                )
                .changed()
            {
                self.viewpoint.set_view_radius(radius);
            }
        });
        if changed {
            self.viewpoint.set_position(position);
        }
    }

    fn draw_inspector(&mut self, ui: &mut egui::Ui) {
        ui.heading("Inspector");
        ui.separator();
        self.viewpoint_controls(ui);
        ui.add_space(12.0);
        ui.heading(format!(
            "PointMasses · Scale {}",
            self.viewpoint.scale().index()
        ));
        let Some(mut masses) = self.session.masses_at(self.viewpoint.scale()).copied() else {
            ui.label("No PointMasses value at this scale in the current POC.");
            return;
        };
        ui.horizontal(|ui| {
            for index in 0..2 {
                if ui
                    .selectable_label(self.selected_body == index, format!("Mass {}", index + 1))
                    .clicked()
                {
                    self.selected_body = index;
                }
            }
        });
        let body = &mut masses[self.selected_body];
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
        if changed && !self.session.edit_body(self.selected_body, *body) {
            self.notice = Some("Body values must be finite and mass must be positive.".into());
        }
        ui.label("Edits update the live field and become the reset state.");
    }

    fn draw_settings(&mut self, ui: &mut egui::Ui) {
        ui.heading("Gravity update");
        ui.label("The current rule is an update closure in this prototype.");
        ui.add_space(8.0);
        setting_value(ui, "dt", &mut self.settings_draft.dt, 0.001);
        setting_value(
            ui,
            "G",
            &mut self.settings_draft.gravitational_constant,
            0.01,
        );
        setting_value(ui, "softening", &mut self.settings_draft.softening, 0.01);
        if ui.button("Apply and restart from seed").clicked() {
            if self.session.apply_settings(self.settings_draft) {
                self.running = false;
                self.notice = Some("Applied settings and reset the universe.".into());
            } else {
                self.notice = Some(
                    "Settings must be finite; dt positive, G and softening nonnegative.".into(),
                );
            }
        }
        ui.add_space(10.0);
        ui.label("Applying these values rebuilds the two body demonstration from its current initial state.");
    }
}

impl eframe::App for WorkbenchApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let context = ui.ctx().clone();
        let mut step_requested = false;
        let mut reset_requested = false;

        egui::Panel::top("workbench_header").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.heading("USF Workbench");
                ui.separator();
                ui.label(format!(
                    "Seed {} · Update {}",
                    self.session.seed(),
                    self.session.update_count()
                ));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Reset").clicked() {
                        reset_requested = true;
                    }
                    if ui.button("Step").clicked() {
                        step_requested = true;
                    }
                    if ui
                        .button(if self.running { "Pause" } else { "Run" })
                        .clicked()
                    {
                        self.running = !self.running;
                        if self.running {
                            self.next_update = std::time::Instant::now() + UPDATE_INTERVAL;
                        }
                    }
                });
            });
        });

        egui::Panel::bottom("workbench_status")
            .exact_size(36.0)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(Self::page_label(self.page));
                    ui.separator();
                    ui.label("Gravity POC · 36 configured scales · 2D radar");
                    if let Some(notice) = &self.notice {
                        ui.separator();
                        ui.label(notice);
                    }
                });
            });

        egui::Panel::left("workbench_navigator")
            .default_size(190.0)
            .resizable(true)
            .show(ui, |ui| {
                ui.heading("Navigate");
                ui.separator();
                for page in [
                    WorkbenchPage::Universe,
                    WorkbenchPage::Definition,
                    WorkbenchPage::Scales,
                    WorkbenchPage::Fields,
                    WorkbenchPage::Phenomena,
                    WorkbenchPage::SemanticState,
                ] {
                    if ui
                        .selectable_label(self.page == page, Self::page_label(page))
                        .clicked()
                    {
                        self.page = page;
                    }
                }
                ui.add_space(12.0);
                ui.label("Visible sections track the current USF model.");
            });

        egui::Panel::right("workbench_inspector")
            .default_size(340.0)
            .resizable(true)
            .show(ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| self.draw_inspector(ui));
            });

        egui::Panel::top("workbench_workspace_title")
            .resizable(false)
            .show(ui, |ui| {
                ui.heading(Self::page_label(self.page));
                ui.separator();
            });

        {
            match self.page {
                WorkbenchPage::Universe => {
                    ui.label("Scale view · top down (x/y projection; z does not affect the radar)");
                    self.scale_selector(ui);
                    ui.add_space(8.0);
                    if self.session.masses_at(self.viewpoint.scale()).is_some() {
                        self.radar(ui);
                        ui.label("Click the radar to move the viewpoint in x/y. Scale and z stay unchanged.");
                    } else {
                        ui.add_space(24.0);
                        ui.label(format!(
                            "No PointMasses value is defined at Scale {}.",
                            self.viewpoint.scale().index()
                        ));
                        ui.label("This only describes this field in the current POC.");
                    }
                }
                WorkbenchPage::Definition => self.draw_settings(ui),
                WorkbenchPage::Scales => {
                    ui.label("The gravity definition configures scales 0 through 35.");
                    self.scale_selector(ui);
                    ui.label(format!("Selected Scale {}. The demo currently populates PointMasses at Scale 0 only.", self.viewpoint.scale().index()));
                }
                WorkbenchPage::Fields => {
                    ui.heading("Fields available in this executable");
                    ui.label("PointMasses — per scale, populated at Scale 0");
                    ui.label("The prototype has no runtime field catalogue yet; this list is specific to the gravity example.");
                }
                WorkbenchPage::Phenomena => {
                    ui.label("Phenomena are not represented in this executable yet.");
                }
                WorkbenchPage::SemanticState => {
                    ui.label("Semantic state is not represented in this executable yet.");
                }
            }
        }

        if reset_requested {
            self.session.reset();
            self.settings_draft = self.session.settings();
            self.running = false;
            self.notice = Some("Reset to the saved initial state.".into());
        } else if step_requested {
            self.session.step();
        } else if self.running {
            let now = std::time::Instant::now();
            if simulation_tick_due(now, self.next_update) {
                self.session.step();
                self.next_update = now + UPDATE_INTERVAL;
            }
        }

        if self.running {
            context.request_repaint_after(
                self.next_update
                    .saturating_duration_since(std::time::Instant::now()),
            );
        }
    }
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

fn setting_value(ui: &mut egui::Ui, label: &str, value: &mut f64, speed: f64) {
    ui.horizontal(|ui| {
        ui.label(label);
        ui.add(egui::DragValue::new(value).speed(speed).max_decimals(9));
    });
}

fn simulation_tick_due(now: std::time::Instant, deadline: std::time::Instant) -> bool {
    now >= deadline
}

#[cfg(test)]
mod tests {
    use super::simulation_tick_due;
    use std::time::{Duration, Instant};

    #[test]
    fn redraws_before_deadline_do_not_advance_simulation() {
        let deadline = Instant::now() + Duration::from_millis(10);

        assert!(!simulation_tick_due(
            deadline - Duration::from_millis(1),
            deadline
        ));
        assert!(simulation_tick_due(deadline, deadline));
    }
}
