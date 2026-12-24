//! Shared shell and scroll area for runtime workbench browsers.
use eframe::egui;

#[derive(Clone, Copy)]
pub struct Browser {
    context: &'static str,
    scroll_id: &'static str,
}

impl Browser {
    pub const fn new(context: &'static str, scroll_id: &'static str) -> Self {
        Self { context, scroll_id }
    }

    pub fn show<R>(self, ui: &mut egui::Ui, add_contents: impl FnOnce(&mut egui::Ui) -> R) -> R {
        self.header(ui);
        self.scroll(ui, add_contents)
    }

    pub fn header(self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.strong("Browser");
            ui.weak(self.context);
        });
        ui.separator();
    }

    pub fn scroll<R>(self, ui: &mut egui::Ui, add_contents: impl FnOnce(&mut egui::Ui) -> R) -> R {
        egui::ScrollArea::vertical()
            .id_salt(self.scroll_id)
            .auto_shrink([false, false])
            .max_height(ui.available_height())
            .show(ui, add_contents)
            .inner
    }
}
