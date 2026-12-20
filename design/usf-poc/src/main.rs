mod definition;
mod gravity;
mod workbench;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        renderer: eframe::Renderer::Glow,
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1440.0, 900.0])
            .with_min_inner_size([960.0, 640.0]),
        ..Default::default()
    };
    eframe::run_native(
        "USF Workbench",
        options,
        Box::new(|creation| Ok(Box::new(workbench::WorkbenchApp::new(creation)))),
    )
}
