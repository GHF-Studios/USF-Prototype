//! Shared world canvas: resolve typed provider data, validate, then dispatch by method descriptor.
use super::{draw_single, InteractivePoint};
use crate::{viewport::ViewState, visualization::providers::provide};
use eframe::egui::{self, Rect};
use usf::runtime::{ObservationContext, UniverseSnapshot};

#[derive(Default)]
pub struct CanvasOutput {
    pub points: Vec<InteractivePoint>,
    pub errors: Vec<String>,
}

/// Shared by the Universe and inspection pages; each pane supplies its own view.
pub fn draw_instances(
    painter: &egui::Painter,
    rect: Rect,
    view: &ViewState,
    snapshot: &UniverseSnapshot,
    observation: &ObservationContext,
) -> CanvasOutput {
    let mut output = CanvasOutput::default();
    for instance in &view.instances {
        if !instance.visible {
            continue;
        }
        let result = provide(snapshot, observation, &instance.provider).and_then(|data| {
            instance.validate(&data)?;
            draw_single(
                painter,
                rect,
                view,
                &data,
                instance.settings,
                observation.selected_phenomenon,
                &mut output.points,
            )
        });
        if let Err(error) = result {
            output.errors.push(error);
        }
    }
    output
}

pub fn value_label(value: f64, declared_unit: Option<&str>) -> String {
    match declared_unit {
        Some(unit) if !unit.is_empty() => format!("{value:.3} {unit}"),
        _ => format!("{value:.3}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        session::WorkbenchSession,
        viewport::{ViewMode, ViewState},
        visualization::{
            providers::{ProviderId, ProviderRequest},
            representations::{MethodId, MethodSettings, VectorSettings, ViewInstance},
        },
    };
    use eframe::egui::{pos2, vec2};

    fn render(view: &ViewState) -> (usize, CanvasOutput) {
        let session = WorkbenchSession::new(usf_poc::gravity_poc(), 42);
        let snapshot = session.observe();
        let original = snapshot.clone();
        let ctx = egui::Context::default();
        ctx.begin_pass(Default::default());
        let painter = ctx.layer_painter(egui::LayerId::background());
        let output = draw_instances(
            &painter,
            Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0)),
            view,
            &snapshot,
            session.context(),
        );
        let mut frame = ctx.end_pass();
        frame.textures_delta.clear();
        assert_eq!(snapshot, original);
        (frame.shapes.len(), output)
    }

    #[test]
    fn hidden_grid_dispatch_draws_no_grid_axes_or_labels_in_any_projection() {
        for mode in [
            ViewMode::Xy,
            ViewMode::Xz,
            ViewMode::Yz,
            ViewMode::Perspective,
        ] {
            let mut view = ViewState::default();
            view.mode = mode;
            view.instances
                .retain(|instance| instance.provider.id == ProviderId::CoordinateFrame);
            let (visible_shapes, output) = render(&view);
            assert!(visible_shapes > 0);
            assert!(output.errors.is_empty());
            view.instances[0].visible = false;
            let (hidden_shapes, output) = render(&view);
            assert_eq!(hidden_shapes, 0, "{mode:?}");
            assert!(output.points.is_empty());
            assert!(output.errors.is_empty());
        }
    }
    #[test]
    fn incompatible_settings_are_reported_without_drawing_or_panicking() {
        let mut view = ViewState::default();
        view.instances = vec![ViewInstance::new(
            ProviderRequest::new(ProviderId::CoordinateFrame),
            MethodId::Grid,
        )
        .unwrap()];
        view.instances[0].settings = MethodSettings::Vectors(VectorSettings::default());
        let (shapes, output) = render(&view);
        assert_eq!(shapes, 0);
        assert_eq!(output.errors.len(), 1);
    }
    #[test]
    fn only_visible_point_instances_supply_selection_targets_with_source_identity() {
        let mut view = ViewState::default();
        view.instances
            .retain(|instance| instance.provider.id == ProviderId::PointMasses);
        let (_, visible) = render(&view);
        assert!(!visible.points.is_empty());
        assert!(visible.points.iter().all(|target| matches!(&target.point.source,
            crate::visualization::SourceIdentity::StoredField { field_id, address } if field_id == "point-masses" && address == "0")));
        view.instances[0].visible = false;
        let (_, hidden) = render(&view);
        assert!(hidden.points.is_empty());
    }
    #[test]
    fn point_value_labels_use_only_declared_units() {
        assert_eq!(value_label(3.0, None), "3.000");
        assert_eq!(value_label(3.0, Some("content-unit")), "3.000 content-unit");
    }
}
