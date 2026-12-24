//! One consistent mode and camera menu for every world view.
use crate::runtime_api::{ObservationContext, UniverseSnapshot};
use crate::ui::selection::SelectionState;
use crate::ui::viewport::{
    keep_focus_on_heading, place_camera_on_boom, CameraTarget, ViewMode, ViewState,
};
use eframe::egui;

pub fn draw_menu(ui: &mut egui::Ui, view: &mut ViewState) {
    crate::ui::menu::toolbar(ui, "View", crate::ui::menu::ToolbarIcon::View, |ui| {
        ui.set_min_width(250.0);
        ui.weak("Choose a world projection. Use the Camera menu to control the observer.");
        let initial_mode = view.mode;
        ui.separator();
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
        if view.mode != ViewMode::Perspective {
            ui.horizontal(|ui| {
                ui.label("View span");
                ui.add(
                    crate::ui::numeric_field::WrappedDragValue::new(&mut view.range)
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
        }
    });
}

pub fn draw_camera_menu(
    ui: &mut egui::Ui,
    view: &mut ViewState,
    selection: &SelectionState,
    snapshot: &UniverseSnapshot,
    observation: &ObservationContext,
) {
    let selected_target = selection
        .semantic_state()
        .filter(|id| {
            snapshot
                .semantic_states
                .iter()
                .any(|state| &state.id == *id)
        })
        .cloned()
        .map(CameraTarget::SemanticState)
        .or_else(|| {
            observation
                .selected_phenomenon
                .filter(|id| snapshot.phenomena.iter().any(|item| item.id == *id))
                .map(CameraTarget::Phenomenon)
        });
    let mut track_selected = false;
    crate::ui::menu::toolbar(ui, "Camera", crate::ui::menu::ToolbarIcon::Camera, |ui| {
        ui.set_min_width(420.0);
        let initial_position = view.position;
        let initial_focus = view.focus_point;
        let initial_boom = view.boom_length;
        let initial_orientation = [view.yaw, view.pitch];
        let previous_enabled = view.tracking_enabled;
        ui.checkbox(&mut view.tracking_enabled, "Track selected subject");
        if previous_enabled && !view.tracking_enabled {
            view.release_tracking();
        }
        ui.add_enabled_ui(selected_target.is_some(), |ui| {
            track_selected = ui.button("Track selected").clicked();
        });
        if let Some(target) = &view.tracking_target {
            ui.weak(match target {
                CameraTarget::Phenomenon(id) => format!("Following Phenomenon #{}", id.get()),
                CameraTarget::SemanticState(id) => {
                    format!("Following Semantic State {}", id.as_str())
                }
            });
        } else {
            ui.weak("No spatial subject is being tracked.");
        }
        ui.separator();
        ui.horizontal(|ui| {
            ui.label("Position");
            for (index, axis) in ["X", "Y", "Z"].into_iter().enumerate() {
                ui.add(
                    crate::ui::numeric_field::WrappedDragValue::new(&mut view.position[index])
                        .prefix(format!("{axis} "))
                        .speed(0.05)
                        .max_decimals(5),
                );
            }
        });
        if view.mode == ViewMode::Perspective {
            ui.horizontal(|ui| {
                ui.label("Target");
                for (index, axis) in ["X", "Y", "Z"].into_iter().enumerate() {
                    ui.add(
                        crate::ui::numeric_field::WrappedDragValue::new(
                            &mut view.focus_point[index],
                        )
                        .prefix(format!("{axis} "))
                        .speed(0.05)
                        .max_decimals(5),
                    );
                }
            });
            ui.columns(2, |columns| {
                columns[0].add(
                    crate::ui::slider::ValueSlider::new(&mut view.boom_length, 0.1..=1.0e4)
                        .logarithmic(true)
                        .text("Boom"),
                );
                columns[1].add(
                    crate::ui::slider::ValueSlider::new(
                        &mut view.vertical_fov_degrees,
                        15.0..=110.0,
                    )
                    .text("FOV"),
                );
            });
            ui.columns(3, |columns| {
                columns[0].add(
                    crate::ui::slider::ValueSlider::new(&mut view.movement_speed, 0.1..=100.0)
                        .text("Fly speed"),
                );
                columns[1].add(
                    crate::ui::slider::ValueSlider::new(
                        &mut view.yaw,
                        -std::f64::consts::PI..=std::f64::consts::PI,
                    )
                    .text("Yaw"),
                );
                columns[2].add(
                    crate::ui::slider::ValueSlider::new(&mut view.pitch, -1.5..=1.5).text("Pitch"),
                );
            });
        }
        let position_changed = view.position != initial_position;
        let focus_changed = view.focus_point != initial_focus;
        let boom_or_orientation_changed =
            view.boom_length != initial_boom || [view.yaw, view.pitch] != initial_orientation;
        if focus_changed || position_changed {
            view.release_tracking();
        }
        if view.mode == ViewMode::Perspective
            && (focus_changed || position_changed || boom_or_orientation_changed)
        {
            if position_changed && !focus_changed {
                let delta: [f64; 3] =
                    std::array::from_fn(|axis| view.position[axis] - initial_position[axis]);
                for (coordinate, delta) in view.focus_point.iter_mut().zip(delta) {
                    *coordinate += delta;
                }
            } else {
                place_camera_on_boom(view);
            }
        } else if position_changed {
            view.release_tracking();
            let delta: [f64; 3] =
                std::array::from_fn(|axis| view.position[axis] - initial_position[axis]);
            for (coordinate, delta) in view.focus_point.iter_mut().zip(delta) {
                *coordinate += delta;
            }
        }
    });
    if track_selected {
        view.tracking_enabled = true;
        view.set_tracking_target(None);
    }
    if view.tracking_enabled {
        view.set_tracking_target(selected_target);
    }
}
