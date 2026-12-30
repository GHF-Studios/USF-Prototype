//! Shared canvas allocation, camera input, background, and viewport overlay.
use crate::runtime::{ObservationContext, UniverseSnapshot};
use crate::ui::visualization::providers::ProviderRegistry;
use crate::ui::visualization::representations::InteractivePoint;
use crate::ui::{canvas_navigation, viewport::ViewState};
use eframe::egui::{self, Color32, Pos2, Rect, Response, Sense, Stroke, Vec2};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Interaction {
    /// Standard left-drag orbit/pan, secondary-drag pan, and wheel zoom.
    #[default]
    Camera,
    /// The page owns pointer gestures (selection and transform tools).
    Tools,
}

pub struct Frame {
    pub rect: Rect,
    pub response: Response,
    pub painter: egui::Painter,
}

/// Pick the last drawn point under a pointer for inspection-page canvases.
/// The main viewport has a different picking policy because it also resolves
/// geometry and scale realization before point selection.
pub fn hit_test_last_drawn_point<'a>(
    points: &'a [InteractivePoint],
    pointer: Pos2,
    view: &ViewState,
    rect: Rect,
) -> Option<&'a InteractivePoint> {
    points.iter().rev().find(|item| {
        crate::ui::viewport::project_world(item.point.position, view, rect)
            .is_some_and(|position| position.distance(pointer) <= item.radius_pixels + 4.0)
    })
}

/// Begin the same world viewport on every page, with interaction selected by
/// the page's tools rather than a separate canvas implementation.
pub fn begin(
    ui: &mut egui::Ui,
    view: &mut ViewState,
    interaction: Interaction,
    snapshot: &UniverseSnapshot,
    observation: &mut ObservationContext,
    providers: &ProviderRegistry,
) -> Frame {
    let available = ui.available_size().max(Vec2::splat(1.0));
    let (response, painter) =
        ui.allocate_painter(available, Sense::click_and_drag().union(Sense::drag()));
    let rect = response.rect;
    match interaction {
        Interaction::Camera => {
            canvas_navigation::handle_canvas(ui, &response, rect, view, snapshot)
        }
        Interaction::Tools => {
            canvas_navigation::handle_cursor_navigation(ui, &response, view);
            canvas_navigation::handle_wheel_zoom(ui, &response, view, snapshot);
        }
    }
    view.update_tracking(snapshot, rect.width() / rect.height().max(1.0));
    crate::ui::viewport::publish_view_demand(observation, view, snapshot, rect, providers);
    observation.location = view.observation_origin().to_vec();
    painter.rect_filled(rect, 5.0, Color32::from_rgb(19, 25, 34));
    painter.rect_stroke(
        rect,
        5.0,
        Stroke::new(1.0, Color32::from_rgb(60, 72, 88)),
        egui::StrokeKind::Inside,
    );
    Frame {
        rect,
        response,
        painter,
    }
}

/// Finish the shared viewport with its fixed-screen-size 3D crosshair.
pub fn finish(frame: &Frame, view: &ViewState) {
    if view.mode != crate::ui::viewport::ViewMode::Perspective {
        return;
    }
    let center = frame.rect.center();
    const GAP: f32 = 3.0;
    const ARM: f32 = 9.0;
    let segments = [
        [
            Pos2::new(center.x - ARM, center.y),
            Pos2::new(center.x - GAP, center.y),
        ],
        [
            Pos2::new(center.x + GAP, center.y),
            Pos2::new(center.x + ARM, center.y),
        ],
        [
            Pos2::new(center.x, center.y - ARM),
            Pos2::new(center.x, center.y - GAP),
        ],
        [
            Pos2::new(center.x, center.y + GAP),
            Pos2::new(center.x, center.y + ARM),
        ],
    ];
    for segment in segments {
        frame
            .painter
            .line_segment(segment, Stroke::new(3.0, Color32::from_black_alpha(180)));
        frame
            .painter
            .line_segment(segment, Stroke::new(1.2, Color32::from_rgb(230, 239, 248)));
    }
}
