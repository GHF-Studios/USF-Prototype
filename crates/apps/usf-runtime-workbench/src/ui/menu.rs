//! Menus that stay open while their controls are being adjusted.
use eframe::egui::{self, IntoAtoms};

pub fn persistent<'a>(
    ui: &mut egui::Ui,
    label: impl IntoAtoms<'a>,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    let config = egui::menu::MenuConfig::default()
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
    if egui::menu::is_in_menu(ui) {
        egui::menu::SubMenuButton::new(label)
            .config(config)
            .ui(ui, add_contents);
    } else {
        egui::menu::MenuButton::new(label)
            .config(config)
            .ui(ui, add_contents);
    }
}
