//! One consistent mode and camera menu for every world view.
use crate::ui::viewport::{ViewMode, ViewState};
use eframe::egui;

pub fn draw_menu(ui: &mut egui::Ui, view: &mut ViewState) {
    crate::ui::menu::persistent(ui, format!("View · {}", mode_label(view.mode)), |ui| {
        ui.set_min_width(220.0);
        ui.weak("Perspective: hover the canvas and press Z for mouse look and WASD/QE movement.");
        ui.separator();
        ui.label("Projection");
        ui.horizontal(|ui| {
            for (mode, label) in [
                (ViewMode::Xy, "X / Y"),
                (ViewMode::Xz, "X / Z"),
                (ViewMode::Yz, "Y / Z"),
                (ViewMode::Perspective, "3D"),
            ] {
                ui.selectable_value(&mut view.mode, mode, label);
            }
        });
        ui.separator();
        ui.label("Observer position");
        for (index, axis) in ["X", "Y", "Z"].into_iter().enumerate() {
            ui.horizontal(|ui| {
                ui.label(axis);
                ui.add(
                    egui::DragValue::new(&mut view.position[index])
                        .speed(0.05)
                        .max_decimals(5),
                );
            });
        }
        if view.mode == ViewMode::Perspective {
            ui.add(
                egui::Slider::new(&mut view.vertical_fov_degrees, 15.0..=110.0)
                    .text("Field of view"),
            );
            ui.add(egui::Slider::new(&mut view.movement_speed, 0.1..=100.0).text("Fly speed"));
            ui.add(
                egui::Slider::new(&mut view.yaw, -std::f64::consts::PI..=std::f64::consts::PI)
                    .text("Yaw"),
            );
            ui.add(egui::Slider::new(&mut view.pitch, -1.5..=1.5).text("Pitch"));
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

fn mode_label(mode: ViewMode) -> &'static str {
    match mode {
        ViewMode::Xy => "X / Y",
        ViewMode::Xz => "X / Z",
        ViewMode::Yz => "Y / Z",
        ViewMode::Perspective => "3D",
    }
}
