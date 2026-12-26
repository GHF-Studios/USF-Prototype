use eframe::egui;

#[derive(Default)]
pub struct ActionFeedback {
    result: Option<(usize, Vec<String>)>,
}

impl ActionFeedback {
    pub fn clear(&mut self) {
        self.result = None;
    }

    pub fn record(&mut self, results: impl IntoIterator<Item = Result<(), String>>) {
        let mut applied = 0;
        let mut rejected = Vec::new();
        for result in results {
            match result {
                Ok(()) => applied += 1,
                Err(error) => rejected.push(error),
            }
        }
        if applied > 0 || !rejected.is_empty() {
            self.result = Some((applied, rejected));
        }
    }

    pub fn draw(&self, ui: &mut egui::Ui, noun: &str) {
        let Some((applied, rejected)) = &self.result else {
            return;
        };
        if *applied > 0 {
            let noun = if *applied == 1 {
                noun.to_owned()
            } else {
                format!("{noun}s")
            };
            ui.colored_label(
                egui::Color32::LIGHT_GREEN,
                format!("{applied} {noun} applied"),
            );
        }
        for error in rejected {
            ui.colored_label(egui::Color32::LIGHT_RED, format!("Rejected: {error}"));
        }
    }
}
