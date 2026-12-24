//! One consistent mode and camera menu for every world view.
use crate::ui::viewport::{keep_focus_on_heading, place_camera_on_boom, ViewMode, ViewState};
use eframe::egui;

pub fn draw_menu(ui: &mut egui::Ui, view: &mut ViewState) {
    crate::ui::menu::persistent(ui, format!("View · {}", mode_label(view.mode)), |ui| {
        ui.set_min_width(220.0);
        ui.weak("3D: left drag orbits the look-at point; Ctrl+wheel changes boom distance. Press Z for free camera movement.");
        let initial_mode = view.mode;
        let initial_position = view.position;
        let initial_focus = view.focus_point;
        let initial_boom = view.boom_length;
        let initial_orientation = [view.yaw, view.pitch];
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
        ui.label("Camera position");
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
            ui.label("Observer origin / look-at point");
            for (index, axis) in ["X", "Y", "Z"].into_iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(axis);
                    ui.add(
                        egui::DragValue::new(&mut view.focus_point[index])
                            .speed(0.05)
                            .max_decimals(5),
                    );
                });
            }
            ui.add(egui::Slider::new(&mut view.boom_length, 0.1..=1.0e4).text("Boom distance"));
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
        if view.mode != initial_mode {
            if view.mode == ViewMode::Perspective {
                keep_focus_on_heading(view);
            } else {
                view.position = view.focus_point;
            }
        } else if view.mode == ViewMode::Perspective
            && (view.focus_point != initial_focus
                || view.boom_length != initial_boom
                || [view.yaw, view.pitch] != initial_orientation)
        {
            place_camera_on_boom(view);
        } else if view.position != initial_position {
            let delta: [f64; 3] =
                std::array::from_fn(|axis| view.position[axis] - initial_position[axis]);
            for (coordinate, delta) in view.focus_point.iter_mut().zip(delta) {
                *coordinate += delta;
            }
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
