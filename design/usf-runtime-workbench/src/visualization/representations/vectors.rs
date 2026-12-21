//! Quantitative vector glyphs: transform values to world endpoints, then project.
use super::{VectorLengthMode, VectorSettings};
use crate::{
    viewport::{project_world, ViewState},
    visualization::WorldSample,
};
use eframe::egui::{self, Color32, Rect, Stroke};

pub fn vector_endpoint(
    origin: [f64; 3],
    vector: [f64; 3],
    settings: VectorSettings,
) -> Option<[f64; 3]> {
    if !origin
        .iter()
        .chain(vector.iter())
        .all(|value| value.is_finite())
    {
        return None;
    }
    let magnitude = vector[0].hypot(vector[1]).hypot(vector[2]);
    if magnitude == 0.0 || !magnitude.is_finite() {
        return None;
    }
    let requested = match settings.length_mode {
        VectorLengthMode::Magnitude => {
            if !settings.scale.is_finite() || settings.scale < 0.0 {
                return None;
            }
            magnitude * settings.scale
        }
        VectorLengthMode::DirectionOnly => settings.direction_world_length,
    };
    if requested.is_nan()
        || requested <= 0.0
        || !settings.max_world_length.is_finite()
        || settings.max_world_length <= 0.0
    {
        return None;
    }
    let length = requested.min(settings.max_world_length);
    let endpoint = std::array::from_fn(|axis| origin[axis] + vector[axis] / magnitude * length);
    endpoint
        .iter()
        .all(|value| value.is_finite())
        .then_some(endpoint)
}

pub fn draw(
    painter: &egui::Painter,
    rect: Rect,
    view: &ViewState,
    samples: &[WorldSample<[f64; 3]>],
    settings: VectorSettings,
) {
    for sample in samples {
        let Ok(value) = sample.value else { continue };
        let Some(endpoint) = vector_endpoint(sample.position, value, settings) else {
            continue;
        };
        let (Some(start), Some(end)) = (
            project_world(sample.position, view, rect),
            project_world(endpoint, view, rect),
        ) else {
            continue;
        };
        if start.distance(end) > 0.1 {
            painter.arrow(
                start,
                end - start,
                Stroke::new(1.6, Color32::from_rgb(91, 220, 184)),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::viewport::{project_world, ViewMode, ViewState};
    use eframe::egui::{pos2, vec2, Rect};

    #[test]
    fn magnitude_length_scales_linearly_before_clamping_in_world_coordinates() {
        let origin = [2.0, 3.0, 4.0];
        let mut settings = VectorSettings {
            max_world_length: 0.75,
            ..VectorSettings::default()
        };
        assert_eq!(
            vector_endpoint(origin, [0.0, 0.3, 0.4], settings),
            Some([2.0, 3.3, 4.4])
        );
        settings.scale = 0.5;
        assert_eq!(
            vector_endpoint(origin, [0.0, 0.3, 0.4], settings),
            Some([2.0, 3.15, 4.2])
        );
        settings.scale = 2.0;
        let endpoint = vector_endpoint(origin, [0.0, 3.0, 4.0], settings).unwrap();
        assert!((endpoint[1] - 3.45).abs() < 1e-12);
        assert!((endpoint[2] - 4.6).abs() < 1e-12);
        settings.max_world_length = 0.5;
        assert_eq!(
            vector_endpoint(origin, [0.0, 3.0, 4.0], settings),
            Some([2.0, 3.3, 4.4])
        );
    }

    #[test]
    fn default_vector_length_is_short_and_capped_in_world_coordinates() {
        let settings = VectorSettings::default();
        assert_eq!(settings.max_world_length, 0.2);
        assert_eq!(settings.direction_world_length, 0.2);
        let endpoint = vector_endpoint([0.0; 3], [0.0, 3.0, 4.0], settings).unwrap();
        assert!((endpoint[1] - 0.12).abs() < 1e-12);
        assert!((endpoint[2] - 0.16).abs() < 1e-12);
    }

    #[test]
    fn direction_only_uses_its_own_length_and_zero_never_creates_a_glyph() {
        let settings = VectorSettings {
            length_mode: VectorLengthMode::DirectionOnly,
            direction_world_length: 0.2,
            scale: 50.0,
            ..VectorSettings::default()
        };
        assert_eq!(
            vector_endpoint([0.0; 3], [0.0, -4.0, 0.0], settings),
            Some([0.0, -0.2, 0.0])
        );
        assert_eq!(vector_endpoint([0.0; 3], [0.0; 3], settings), None);
        assert_eq!(
            vector_endpoint([0.0; 3], [f64::NAN, 1.0, 0.0], settings),
            None
        );
        assert_eq!(
            vector_endpoint(
                [0.0; 3],
                [1.0, 0.0, 0.0],
                VectorSettings {
                    scale: -1.0,
                    ..VectorSettings::default()
                }
            ),
            None
        );
    }

    #[test]
    fn camera_zoom_changes_projection_without_changing_samples_or_world_endpoints() {
        let origin = [1.0, 2.0, 3.0];
        let vector = [0.5, 0.0, 0.0];
        let settings = VectorSettings {
            max_world_length: 0.75,
            ..VectorSettings::default()
        };
        let endpoint = vector_endpoint(origin, vector, settings).unwrap();
        let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0));
        let mut view = ViewState::default();
        view.mode = ViewMode::Xy;
        let first = project_world(origin, &view, rect)
            .unwrap()
            .distance(project_world(endpoint, &view, rect).unwrap());
        view.range *= 2.0;
        let zoomed = project_world(origin, &view, rect)
            .unwrap()
            .distance(project_world(endpoint, &view, rect).unwrap());
        assert!((first - 2.0 * zoomed).abs() < 1e-6);
        view.mode = ViewMode::Perspective;
        view.yaw += 1.0;
        view.center = [8.0, 2.0, -5.0];
        assert!(project_world(endpoint, &view, rect).is_some());
        assert_eq!(
            vector_endpoint(origin, vector, settings),
            Some([1.5, 2.0, 3.0])
        );
        assert_eq!(origin, [1.0, 2.0, 3.0]);
        assert_eq!(vector, [0.5, 0.0, 0.0]);
    }
}
