//! One consistent mode and camera menu for every world view.
use crate::ui::viewport::{ViewMode, ViewState, keep_focus_on_heading, place_camera_on_boom};
use eframe::egui;

pub fn draw_menu(ui: &mut egui::Ui, view: &mut ViewState) {
    crate::ui::menu::toolbar(ui, "View", crate::ui::menu::ToolbarIcon::View, |ui| {
        ui.set_min_width(440.0);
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
        ui.horizontal(|ui| {
            ui.label("Camera");
            for (index, axis) in ["X", "Y", "Z"].into_iter().enumerate() {
                ui.add(
                    egui::DragValue::new(&mut view.position[index])
                        .prefix(format!("{axis} "))
                        .speed(0.05)
                        .max_decimals(5),
                );
            }
        });
        if view.mode == ViewMode::Perspective {
            ui.horizontal(|ui| {
                ui.label("Origin");
                for (index, axis) in ["X", "Y", "Z"].into_iter().enumerate() {
                    ui.add(
                        egui::DragValue::new(&mut view.focus_point[index])
                            .prefix(format!("{axis} "))
                            .speed(0.05)
                            .max_decimals(5),
                    );
                }
            });
            ui.columns(2, |columns| {
                columns[0].add(egui::Slider::new(&mut view.boom_length, 0.1..=1.0e4).text("Boom"));
                columns[1].add(
                    egui::Slider::new(&mut view.vertical_fov_degrees, 15.0..=110.0).text("FOV"),
                );
            });
            ui.columns(3, |columns| {
                columns[0].add(
                    egui::Slider::new(&mut view.movement_speed, 0.1..=100.0).text("Fly speed"),
                );
                columns[1].add(
                    egui::Slider::new(&mut view.yaw, -std::f64::consts::PI..=std::f64::consts::PI)
                        .text("Yaw"),
                );
                columns[2].add(egui::Slider::new(&mut view.pitch, -1.5..=1.5).text("Pitch"));
            });
        } else {
            ui.horizontal(|ui| {
                ui.label("View span");
                ui.add(
                    egui::DragValue::new(&mut view.range)
                        .speed(0.1)
                        .range(0.01..=1.0e6)
                        .prefix("Half range "),
                );
            });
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
