use eframe::egui::{pos2, Pos2, Rect, Vec2};
use usf::runtime::FieldProbe;

const GRID_COLUMNS: usize = 9;
const GRID_ROWS: usize = 7;
const FIELD_VOLUME_STEPS: usize = 5;
const FIELD_VOLUME_HALF_EXTENT: f64 = 8.0;
const MIN_RANGE: f64 = 1.0e-3;
const MIN_DISTANCE: f64 = 5.0e-2;
const MIN_VIEWPORT_SIZE: f32 = 1.0e-3;
const VERTICAL_FOV_RADIANS: f64 = std::f64::consts::FRAC_PI_3;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ViewMode {
    Xy,
    Xz,
    Yz,
    #[default]
    Perspective,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ViewLayers {
    pub point_masses: bool,
    pub gravity_vectors: bool,
    pub gravity_magnitude: bool,
    pub velocity_vectors: bool,
    pub trajectory_history: bool,
    pub trajectory_prediction: bool,
    pub orbital_geometry: bool,
}

impl Default for ViewLayers {
    fn default() -> Self {
        Self {
            point_masses: true,
            gravity_vectors: true,
            gravity_magnitude: false,
            velocity_vectors: false,
            trajectory_history: true,
            trajectory_prediction: true,
            orbital_geometry: true,
        }
    }
}

/// State local to one viewport, so a later multi-pane layout can give each pane
/// its own projection and camera without changing simulation state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ViewState {
    pub mode: ViewMode,
    pub center: [f64; 3],
    /// Vertical half-span for orthographic views.
    pub range: f64,
    pub yaw: f64,
    pub pitch: f64,
    pub distance: f64,
    pub layers: ViewLayers,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WorldGridLine {
    pub start: [f64; 3],
    pub end: [f64; 3],
    pub axis: usize,
    pub major: bool,
}

impl Default for ViewState {
    fn default() -> Self {
        Self {
            mode: ViewMode::Perspective,
            center: [0.0; 3],
            range: 10.0,
            yaw: -std::f64::consts::FRAC_PI_4,
            pitch: 0.35,
            distance: 18.0,
            layers: ViewLayers::default(),
        }
    }
}

/// Build a modest, deterministic probe grid on the displayed slice. In
/// perspective mode the grid lies on a plane parallel to the camera at center.
pub fn build_probes(view: &ViewState, rect: Rect) -> Vec<FieldProbe> {
    if !usable_rect(rect) {
        return Vec::new();
    }

    if view.mode == ViewMode::Perspective {
        return field_volume_probes();
    }

    let center = finite_center(view.center);
    let mut probes = Vec::with_capacity(GRID_COLUMNS * GRID_ROWS);
    for row in 0..GRID_ROWS {
        let y_fraction = row as f64 / (GRID_ROWS - 1) as f64 * 2.0 - 1.0;
        for column in 0..GRID_COLUMNS {
            let x_fraction = column as f64 / (GRID_COLUMNS - 1) as f64 * 2.0 - 1.0;
            let location = match view.mode {
                ViewMode::Xy => [
                    center[0] + x_fraction * orthographic_half_width(view, rect),
                    center[1] + y_fraction * safe_range(view.range),
                    center[2],
                ],
                ViewMode::Xz => [
                    center[0] + x_fraction * orthographic_half_width(view, rect),
                    center[1],
                    center[2] + y_fraction * safe_range(view.range),
                ],
                ViewMode::Yz => [
                    center[0],
                    center[1] + x_fraction * orthographic_half_width(view, rect),
                    center[2] + y_fraction * safe_range(view.range),
                ],
                ViewMode::Perspective => unreachable!(),
            };
            probes.push(FieldProbe {
                id: (row * GRID_COLUMNS + column) as u64,
                location: location.to_vec(),
            });
        }
    }
    probes
}

fn field_volume_probes() -> Vec<FieldProbe> {
    let coordinates = field_grid_coordinates();
    let mut probes = Vec::with_capacity(FIELD_VOLUME_STEPS.pow(3));
    for z in 0..FIELD_VOLUME_STEPS {
        for y in 0..FIELD_VOLUME_STEPS {
            for x in 0..FIELD_VOLUME_STEPS {
                let id = (z * FIELD_VOLUME_STEPS * FIELD_VOLUME_STEPS
                    + y * FIELD_VOLUME_STEPS
                    + x) as u64;
                probes.push(FieldProbe {
                    id,
                    location: vec![coordinates[x], coordinates[y], coordinates[z]],
                });
            }
        }
    }
    probes
}

fn field_grid_coordinates() -> [f64; FIELD_VOLUME_STEPS] {
    let step = (FIELD_VOLUME_HALF_EXTENT * 2.0) / (FIELD_VOLUME_STEPS - 1) as f64;
    std::array::from_fn(|index| -FIELD_VOLUME_HALF_EXTENT + index as f64 * step)
}

/// A bounded, world-axis-aligned wire grid shared with the 3D field probes.
/// Its vertices and extent are independent of camera position and projection.
pub fn world_grid_lines() -> Vec<WorldGridLine> {
    let coordinates = field_grid_coordinates();
    let mut lines = Vec::with_capacity(3 * FIELD_VOLUME_STEPS * FIELD_VOLUME_STEPS);
    for axis in 0..3 {
        let other_axes: Vec<_> = (0..3).filter(|other| *other != axis).collect();
        for &first in &coordinates {
            for &second in &coordinates {
                let mut start = [0.0; 3];
                let mut end = [0.0; 3];
                start[axis] = coordinates[0];
                end[axis] = coordinates[FIELD_VOLUME_STEPS - 1];
                start[other_axes[0]] = first;
                end[other_axes[0]] = first;
                start[other_axes[1]] = second;
                end[other_axes[1]] = second;
                lines.push(WorldGridLine {
                    start,
                    end,
                    axis,
                    major: first == 0.0 && second == 0.0,
                });
            }
        }
    }
    lines
}

/// Project a world point through this viewport. Returns `None` for unusable
/// rectangles, non-finite world points, or points behind the perspective camera.
pub fn project_world(point: [f64; 3], view: &ViewState, rect: Rect) -> Option<Pos2> {
    if !usable_rect(rect) || !point.iter().all(|v| v.is_finite()) {
        return None;
    }
    let center = finite_center(view.center);
    let relative = subtract(point, center);
    let (screen_x, screen_y) = match view.mode {
        ViewMode::Xy => orthographic_screen(relative[0], relative[1], view, rect),
        ViewMode::Xz => orthographic_screen(relative[0], relative[2], view, rect),
        ViewMode::Yz => orthographic_screen(relative[1], relative[2], view, rect),
        ViewMode::Perspective => {
            let (right, up, forward) = camera_basis(view);
            let depth = safe_distance(view.distance) + dot(relative, forward);
            if !depth.is_finite() || depth <= MIN_DISTANCE * 0.25 {
                return None;
            }
            let focal = rect.height() as f64 / (2.0 * (VERTICAL_FOV_RADIANS / 2.0).tan());
            let x = dot(relative, right) * focal / depth;
            let y = dot(relative, up) * focal / depth;
            (rect.center().x as f64 + x, rect.center().y as f64 - y)
        }
    };
    if !screen_x.is_finite() || !screen_y.is_finite() {
        return None;
    }
    let screen = pos2(screen_x as f32, screen_y as f32);
    (screen.x.is_finite() && screen.y.is_finite()).then_some(screen)
}

/// Convert an egui screen-space drag into a world-space displacement in the
/// displayed plane. Orthographic drags preserve the hidden slice axis.
pub fn screen_delta_to_world(delta: Vec2, view: &ViewState, rect: Rect) -> [f64; 3] {
    if !usable_rect(rect) || !delta.x.is_finite() || !delta.y.is_finite() {
        return [0.0; 3];
    }
    match view.mode {
        ViewMode::Xy | ViewMode::Xz | ViewMode::Yz => {
            let units_per_pixel = safe_range(view.range) * 2.0 / rect.height() as f64;
            let x = delta.x as f64 * units_per_pixel;
            let y = -delta.y as f64 * units_per_pixel;
            match view.mode {
                ViewMode::Xy => [x, y, 0.0],
                ViewMode::Xz => [x, 0.0, y],
                ViewMode::Yz => [0.0, x, y],
                ViewMode::Perspective => unreachable!(),
            }
        }
        ViewMode::Perspective => {
            let units_per_pixel = perspective_half_height(view) * 2.0 / rect.height() as f64;
            let (right, up, _) = camera_basis(view);
            add(
                scale(right, delta.x as f64 * units_per_pixel),
                scale(up, -delta.y as f64 * units_per_pixel),
            )
        }
    }
}

fn orthographic_screen(x: f64, y: f64, view: &ViewState, rect: Rect) -> (f64, f64) {
    let range = safe_range(view.range);
    let pixels_per_unit = rect.height() as f64 / (2.0 * range);
    (
        rect.center().x as f64 + x * pixels_per_unit,
        rect.center().y as f64 - y * pixels_per_unit,
    )
}

fn orthographic_half_width(view: &ViewState, rect: Rect) -> f64 {
    safe_range(view.range) * aspect(rect)
}

fn aspect(rect: Rect) -> f64 {
    (rect.width() as f64 / rect.height() as f64).max(1.0e-6)
}

fn perspective_half_height(view: &ViewState) -> f64 {
    safe_distance(view.distance) * (VERTICAL_FOV_RADIANS / 2.0).tan()
}

fn camera_basis(view: &ViewState) -> ([f64; 3], [f64; 3], [f64; 3]) {
    let yaw = if view.yaw.is_finite() { view.yaw } else { 0.0 };
    let pitch = if view.pitch.is_finite() {
        view.pitch.clamp(-1.55, 1.55)
    } else {
        0.0
    };
    let forward = normalize([
        -pitch.cos() * yaw.cos(),
        -pitch.cos() * yaw.sin(),
        -pitch.sin(),
    ]);
    let mut right = normalize(cross(forward, [0.0, 0.0, 1.0]));
    if length(right) < 1.0e-9 {
        right = normalize(cross(forward, [0.0, 1.0, 0.0]));
    }
    let up = normalize(cross(right, forward));
    (right, up, forward)
}

fn finite_center(center: [f64; 3]) -> [f64; 3] {
    center.map(|value| if value.is_finite() { value } else { 0.0 })
}

fn usable_rect(rect: Rect) -> bool {
    rect.min.x.is_finite()
        && rect.min.y.is_finite()
        && rect.max.x.is_finite()
        && rect.max.y.is_finite()
        && rect.width() >= MIN_VIEWPORT_SIZE
        && rect.height() >= MIN_VIEWPORT_SIZE
}

fn safe_range(range: f64) -> f64 {
    if range.is_finite() {
        range.abs().max(MIN_RANGE)
    } else {
        MIN_RANGE
    }
}

fn safe_distance(distance: f64) -> f64 {
    if distance.is_finite() {
        distance.abs().max(MIN_DISTANCE)
    } else {
        MIN_DISTANCE
    }
}

fn add(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn subtract(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn scale(value: [f64; 3], amount: f64) -> [f64; 3] {
    [value[0] * amount, value[1] * amount, value[2] * amount]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn length(value: [f64; 3]) -> f64 {
    dot(value, value).sqrt()
}

fn normalize(value: [f64; 3]) -> [f64; 3] {
    let magnitude = length(value);
    if magnitude.is_finite() && magnitude > 1.0e-12 {
        scale(value, 1.0 / magnitude)
    } else {
        [0.0; 3]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{pos2, vec2, Rect};

    fn rect() -> Rect {
        Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0))
    }

    #[test]
    fn default_layers_show_the_simulation_and_all_path_kinds() {
        assert_eq!(
            ViewLayers::default(),
            ViewLayers {
                point_masses: true,
                gravity_vectors: true,
                gravity_magnitude: false,
                velocity_vectors: false,
                trajectory_history: true,
                trajectory_prediction: true,
                orbital_geometry: true,
            }
        );
    }

    #[test]
    fn orthographic_probes_hold_the_hidden_axis_at_the_slice() {
        for (mode, hidden_axis) in [(ViewMode::Xy, 2), (ViewMode::Xz, 1), (ViewMode::Yz, 0)] {
            let mut view = ViewState::default();
            view.mode = mode;
            view.center = [2.0, 3.0, 4.0];

            let probes = build_probes(&view, rect());

            assert!(!probes.is_empty());
            assert!(probes
                .iter()
                .all(|probe| probe.location[hidden_axis] == view.center[hidden_axis]));
            assert_eq!(
                probes
                    .iter()
                    .map(|probe| probe.id)
                    .collect::<std::collections::BTreeSet<_>>()
                    .len(),
                probes.len()
            );
        }
    }

    #[test]
    fn orthographic_drag_changes_only_visible_axes() {
        for (mode, expected_axes) in [
            (ViewMode::Xy, [true, true, false]),
            (ViewMode::Xz, [true, false, true]),
            (ViewMode::Yz, [false, true, true]),
        ] {
            let mut view = ViewState::default();
            view.mode = mode;
            view.range = 10.0;
            let delta = screen_delta_to_world(vec2(60.0, -30.0), &view, rect());
            assert_eq!(delta.map(|value| value.abs() > 1e-9), expected_axes);
        }
    }

    #[test]
    fn perspective_probes_fill_a_fixed_world_volume_independent_of_camera() {
        let view = ViewState::default();
        let viewport = rect();
        assert_eq!(
            project_world(view.center, &view, viewport),
            Some(viewport.center())
        );
        let probes = build_probes(&view, viewport);
        assert_eq!(probes.len(), 125);
        for axis in 0..3 {
            let coordinates = probes
                .iter()
                .map(|probe| probe.location[axis])
                .map(f64::to_bits)
                .collect::<std::collections::BTreeSet<_>>();
            let expected = [-8.0_f64, -4.0, 0.0, 4.0, 8.0]
                .into_iter()
                .map(f64::to_bits)
                .collect();
            assert_eq!(coordinates, expected);
        }

        let mut moved_camera = view;
        moved_camera.center = [300.0, -200.0, 50.0];
        moved_camera.yaw = 2.4;
        moved_camera.pitch = -0.8;
        moved_camera.distance = 100.0;
        assert_eq!(probes, build_probes(&moved_camera, Rect::from_min_size(pos2(0.0, 0.0), vec2(1200.0, 300.0))));
    }

    #[test]
    fn field_grid_is_a_fixed_world_space_xyz_lattice() {
        let lines = world_grid_lines();
        assert_eq!(lines.len(), 75);
        for axis in 0..3 {
            assert_eq!(lines.iter().filter(|line| line.axis == axis).count(), 25);
        }
        for line in &lines {
            assert!(line.start.iter().chain(line.end.iter()).all(|value| (-8.0..=8.0).contains(value)));
            assert_eq!(line.start[line.axis], -8.0);
            assert_eq!(line.end[line.axis], 8.0);
            for other_axis in 0..3 {
                if other_axis != line.axis {
                    assert_eq!(line.start[other_axis], line.end[other_axis]);
                }
            }
        }
        assert_eq!(world_grid_lines(), lines);
    }

    #[test]
    fn projections_and_drag_mapping_stay_finite_at_degenerate_inputs() {
        let mut view = ViewState::default();
        view.distance = 0.0;
        view.range = 0.0;
        view.pitch = f64::NAN;
        assert!(project_world([1.0, 2.0, 3.0], &view, rect())
            .is_some_and(|point| { point.x.is_finite() && point.y.is_finite() }));

        let tiny = Rect::from_min_size(pos2(2.0, 3.0), vec2(0.0, 0.0));

        assert!(project_world([1.0, 2.0, 3.0], &view, tiny).is_none());
        assert!(screen_delta_to_world(vec2(1.0, 1.0), &view, tiny)
            .iter()
            .all(|value| value.is_finite()));
        assert!(build_probes(&view, tiny)
            .iter()
            .all(|probe| probe.location.iter().all(|value| value.is_finite())));
    }
}
