use crate::visualization::representations::{default_world_instances, ViewInstance};
pub use crate::visualization::WorldGridLine;
use eframe::egui::{pos2, Pos2, Rect, Vec2};
use usf_runtime_api::FieldProbe;

const MAX_PROBE_COUNT_PER_AXIS: usize = 15;
const MAX_PROBE_HALF_EXTENT: f64 = 1.0e9;
const WORLD_GRID_STEPS: usize = 5;
const WORLD_GRID_HALF_EXTENT: f64 = 8.0;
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

/// State local to one viewport, so a later multi-pane layout can give each pane
/// its own projection and camera without changing simulation state.
#[derive(Clone, Debug, PartialEq)]
pub struct ViewState {
    pub mode: ViewMode,
    pub center: [f64; 3],
    /// Vertical half-span for orthographic views.
    pub range: f64,
    pub yaw: f64,
    pub pitch: f64,
    pub distance: f64,
    pub instances: Vec<ViewInstance>,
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
            instances: default_world_instances(),
        }
    }
}

/// Workbench-owned world-space sample lattice. Its definition is independent
/// of projection, camera, and panel dimensions; all viewport modes inspect the
/// same points until this configuration is deliberately changed.
#[derive(Clone, Debug, PartialEq)]
pub struct ProbeGridConfig {
    pub layout: ProbeLayout,
    pub center: [f64; 3],
    pub half_extent: [f64; 3],
    pub counts: [usize; 3],
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ProbeLayout {
    Plane(ProbePlane),
    #[default]
    Volume,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ProbePlane {
    #[default]
    Xy,
    Xz,
    Yz,
}

impl Default for ProbeGridConfig {
    fn default() -> Self {
        Self {
            layout: ProbeLayout::Volume,
            center: [0.0; 3],
            half_extent: [8.0; 3],
            counts: [5; 3],
        }
    }
}

impl ProbeGridConfig {
    pub fn probes(&self) -> Vec<FieldProbe> {
        let counts = self
            .counts
            .map(|count| count.clamp(1, MAX_PROBE_COUNT_PER_AXIS));
        let center = finite_center(self.center);
        let extents = self.half_extent.map(|extent| {
            if extent.is_finite() {
                extent.abs().min(MAX_PROBE_HALF_EXTENT)
            } else {
                0.0
            }
        });
        let coordinates = std::array::from_fn::<_, 3, _>(|axis| {
            let count = counts[axis];
            (0..count)
                .map(|index| {
                    let fraction = if count == 1 {
                        0.0
                    } else {
                        index as f64 / (count - 1) as f64 * 2.0 - 1.0
                    };
                    center[axis] + fraction * extents[axis]
                })
                .collect::<Vec<_>>()
        });
        let fixed_axis = match self.layout {
            ProbeLayout::Plane(ProbePlane::Xy) => Some(2),
            ProbeLayout::Plane(ProbePlane::Xz) => Some(1),
            ProbeLayout::Plane(ProbePlane::Yz) => Some(0),
            ProbeLayout::Volume => None,
        };
        let ranges = std::array::from_fn::<_, 3, _>(|axis| {
            if fixed_axis == Some(axis) {
                1
            } else {
                counts[axis]
            }
        });
        let total = ranges.into_iter().product();
        let mut probes = Vec::with_capacity(total);
        for z in 0..ranges[2] {
            for y in 0..ranges[1] {
                for x in 0..ranges[0] {
                    let id = (z * ranges[1] * ranges[0] + y * ranges[0] + x) as u64;
                    let indices = [x, y, z];
                    let location = std::array::from_fn::<_, 3, _>(|axis| {
                        if fixed_axis == Some(axis) {
                            center[axis]
                        } else {
                            coordinates[axis][indices[axis]]
                        }
                    });
                    probes.push(FieldProbe {
                        id,
                        location: location.to_vec(),
                    });
                }
            }
        }
        probes
    }
}

/// A bounded, world-axis-aligned wire grid shared with the 3D field probes.
/// Its vertices and extent are independent of camera position and projection.
pub fn world_grid_lines() -> Vec<WorldGridLine> {
    let coordinates = world_grid_coordinates();
    let mut lines = Vec::with_capacity(3 * WORLD_GRID_STEPS * WORLD_GRID_STEPS);
    for axis in 0..3 {
        let other_axes: Vec<_> = (0..3).filter(|other| *other != axis).collect();
        for &first in &coordinates {
            for &second in &coordinates {
                let mut start = [0.0; 3];
                let mut end = [0.0; 3];
                start[axis] = coordinates[0];
                end[axis] = coordinates[WORLD_GRID_STEPS - 1];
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

fn world_grid_coordinates() -> [f64; WORLD_GRID_STEPS] {
    let step = (WORLD_GRID_HALF_EXTENT * 2.0) / (WORLD_GRID_STEPS - 1) as f64;
    std::array::from_fn(|index| -WORLD_GRID_HALF_EXTENT + index as f64 * step)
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
    fn probe_samples_are_independent_of_camera_and_panel_geometry() {
        let config = ProbeGridConfig::default();
        let probes = config.probes();
        let mut view = ViewState::default();
        view.center = [30.0, -20.0, 50.0];
        view.range = 0.1;
        view.distance = 500.0;
        view.yaw = 2.4;
        view.pitch = -0.8;
        assert_eq!(config.probes(), probes);
        assert_eq!(
            project_world(view.center, &view, rect()),
            Some(rect().center())
        );
        assert_eq!(
            config.probes(),
            config.probes(),
            "resizing or panning a view has no path to the configured probe lattice"
        );
    }

    #[test]
    fn configured_plane_and_volume_have_stable_unique_bounded_probe_ids() {
        let mut config = ProbeGridConfig::default();
        config.layout = ProbeLayout::Plane(ProbePlane::Xz);
        config.center = [2.0, 3.0, 4.0];
        config.half_extent = [4.0, 7.0, 6.0];
        config.counts = [3, 5, 7];
        let plane = config.probes();
        assert_eq!(plane.len(), 21);
        assert!(plane.iter().all(|probe| probe.location[1] == 3.0));
        let ids = plane
            .iter()
            .map(|probe| probe.id)
            .collect::<std::collections::BTreeSet<_>>();
        assert_eq!(ids.len(), plane.len());
        assert_eq!(plane, config.probes());
        assert_eq!(plane[0].location, vec![-2.0, 3.0, -2.0]);

        config.layout = ProbeLayout::Volume;
        assert_eq!(config.probes().len(), 105);
        config.counts = [usize::MAX, 0, 2];
        let bounded = config.probes();
        assert_eq!(bounded.len(), MAX_PROBE_COUNT_PER_AXIS * 1 * 2);
        assert_eq!(
            bounded
                .iter()
                .map(|probe| probe.id)
                .collect::<std::collections::BTreeSet<_>>()
                .len(),
            bounded.len()
        );
    }

    #[test]
    fn explicit_probe_configuration_changes_world_samples() {
        let config = ProbeGridConfig::default();
        let mut changed = config.clone();
        changed.center = [2.0, 0.0, 0.0];
        assert_ne!(config.probes(), changed.probes());
        changed.center = config.center;
        changed.half_extent[0] = 4.0;
        assert_ne!(config.probes(), changed.probes());
        changed.half_extent = config.half_extent;
        changed.counts = [3, 5, 5];
        assert_ne!(config.probes(), changed.probes());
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
        let probes = ProbeGridConfig::default().probes();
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

        assert_eq!(probes, ProbeGridConfig::default().probes());
    }

    #[test]
    fn field_grid_is_a_fixed_world_space_xyz_lattice() {
        let lines = world_grid_lines();
        assert_eq!(lines.len(), 75);
        for axis in 0..3 {
            assert_eq!(lines.iter().filter(|line| line.axis == axis).count(), 25);
        }
        for line in &lines {
            assert!(line
                .start
                .iter()
                .chain(line.end.iter())
                .all(|value| (-8.0..=8.0).contains(value)));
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
        assert!(ProbeGridConfig::default()
            .probes()
            .iter()
            .all(|probe| probe.location.iter().all(|value| value.is_finite())));
    }
}
