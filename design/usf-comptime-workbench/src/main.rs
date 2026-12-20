use eframe::egui;

fn main() -> eframe::Result {
    eframe::run_native(
        "USF Compile-time Workbench",
        eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default()
                .with_inner_size([1120.0, 720.0])
                .with_min_inner_size([800.0, 560.0]),
            ..Default::default()
        },
        Box::new(|_| Ok(Box::<ComptimeWorkbench>::default())),
    )
}

#[derive(Default)]
struct ComptimeWorkbench;

impl eframe::App for ComptimeWorkbench {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::Panel::top("header").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.heading("USF Compile-time Workbench");
                ui.separator();
                ui.label("Compose Rust-backed Nodes before runtime");
            });
        });

        egui::CentralPanel::default().show(ui, |ui| {
            ui.add_space(12.0);
            ui.label("This is a separate tool from the running-Universe workbench.");
            ui.label("Node registration and graph composition are not implemented yet.");
            ui.add_space(18.0);

            ui.columns(3, |columns| {
                empty_area(
                    &mut columns[0],
                    "Rust Nodes",
                    "No Rust-backed Nodes registered.",
                );
                empty_area(
                    &mut columns[1],
                    "Composition",
                    "No Node composition loaded.",
                );
                empty_area(
                    &mut columns[2],
                    "Rust output",
                    "No Rust composition to emit.",
                );
            });
        });
    }
}

fn empty_area(ui: &mut egui::Ui, title: &str, message: &str) {
    ui.group(|ui| {
        ui.set_min_height(360.0);
        ui.heading(title);
        ui.separator();
        ui.add_space(12.0);
        ui.label(message);
    });
}
