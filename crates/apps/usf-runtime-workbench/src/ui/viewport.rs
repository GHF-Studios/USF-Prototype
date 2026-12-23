use crate::runtime_api::FieldProbe;
use crate::ui::visualization::representations::ViewInstance;
pub use crate::ui::visualization::WorldGridLine;
use eframe::egui::{pos2, Pos2, Rect, Vec2};

const MAX_PROBE_COUNT_PER_AXIS: usize = 15;
const MAX_PROBE_HALF_EXTENT: f64 = 1.0e9;
const WORLD_GRID_STEPS: usize = 5;
const WORLD_GRID_HALF_EXTENT: f64 = 8.0;
const WORLD_GRID_CHUNK_SIZE: f64 = 16.0;
const MIN_RANGE: f64 = 1.0e-3;
const MIN_DISTANCE: f64 = 5.0e-2;
const MIN_VIEWPORT_SIZE: f32 = 1.0e-3;
const MIN_VERTICAL_FOV_DEGREES: f64 = 15.0;
const MAX_VERTICAL_FOV_DEGREES: f64 = 110.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ViewMode {
    Xy,
    Xz,
    Yz,
    #[default]
    Perspective,
}

/// A viewport's projection and the world-space origin of its observer.
#[derive(Clone, Debug, PartialEq)]
pub struct ViewState {
    pub mode: ViewMode,
    pub cursor_locked: bool,
    pub position: [f64; 3],
    /// Vertical half-span for orthographic views.
    pub range: f64,
    pub yaw: f64,
    pub pitch: f64,
    pub vertical_fov_degrees: f64,
    pub movement_speed: f64,
    pub instances: Vec<ViewInstance>,
}

impl Default for ViewState {
    fn default() -> Self {
        Self {
            mode: ViewMode::Perspective,
            cursor_locked: false,
            position: [12.0, -12.0, 6.0],
            range: 10.0,
            yaw: -std::f64::consts::FRAC_PI_4,
            pitch: 0.35,
            vertical_fov_degrees: 60.0,
            movement_speed: 14.4,
            instances: Vec::new(),
        }
    }
}

/// Workbench-owned world-space sample lattice. Its definition is independent
/// of projection, camera, and panel dimensions; all viewport modes inspect the
/// same points until this configuration is deliberately changed.
#[derive(Clone, Debug, PartialEq)]
pub struct ProbeGridConfig {
    pub layout: ProbeLayout,
    /// Offset from the active observer position.
    pub observer_offset: [f64; 3],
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
            observer_offset: [0.0; 3],
            half_extent: [8.0; 3],
            counts: [5; 3],
        }
    }
}

impl ProbeGridConfig {
    pub fn probes(&self, observer_position: [f64; 3]) -> Vec<FieldProbe> {
        let counts = self
            .counts
            .map(|count| count.clamp(1, MAX_PROBE_COUNT_PER_AXIS));
        let observer = finite_center(observer_position);
        let offset = finite_center(self.observer_offset);
        let center: [f64; 3] = std::array::from_fn(|axis| observer[axis] + offset[axis]);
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

/// A bounded, world-axis-aligned grid chunk around the active observer.
pub fn world_grid_lines(observer_position: [f64; 3]) -> Vec<WorldGridLine> {
    let coordinates = world_grid_coordinates(observer_position);
    let center = coordinates.map(|axis| axis[WORLD_GRID_STEPS / 2]);
    let mut lines = Vec::with_capacity(3 * WORLD_GRID_STEPS * WORLD_GRID_STEPS);
    for axis in 0..3 {
        let other_axes: Vec<_> = (0..3).filter(|other| *other != axis).collect();
        for &first in &coordinates[other_axes[0]] {
            for &second in &coordinates[other_axes[1]] {
                let mut start = [0.0; 3];
                let mut end = [0.0; 3];
                start[axis] = coordinates[axis][0];
                end[axis] = coordinates[axis][WORLD_GRID_STEPS - 1];
                start[other_axes[0]] = first;
                end[other_axes[0]] = first;
                start[other_axes[1]] = second;
                end[other_axes[1]] = second;
                lines.push(WorldGridLine {
                    start,
                    end,
                    axis,
                    major: first == center[other_axes[0]] && second == center[other_axes[1]],
                });
            }
        }
    }
    lines
}

fn world_grid_coordinates(observer_position: [f64; 3]) -> [[f64; WORLD_GRID_STEPS]; 3] {
    let step = (WORLD_GRID_HALF_EXTENT * 2.0) / (WORLD_GRID_STEPS - 1) as f64;
    let observer = finite_center(observer_position);
    let chunk_center = observer
        .map(|coordinate| (coordinate / WORLD_GRID_CHUNK_SIZE).round() * WORLD_GRID_CHUNK_SIZE);
    std::array::from_fn(|axis| {
        std::array::from_fn(|index| {
            chunk_center[axis] - WORLD_GRID_HALF_EXTENT + index as f64 * step
        })
    })
}

/// Project a world point through this viewport. Returns `None` for unusable
/// rectangles, non-finite world points, or points behind the perspective camera.
pub fn project_world(point: [f64; 3], view: &ViewState, rect: Rect) -> Option<Pos2> {
    if !usable_rect(rect) || !point.iter().all(|v| v.is_finite()) {
        return None;
    }
    let position = finite_center(view.position);
    let relative = subtract(point, position);
    let (screen_x, screen_y) = match view.mode {
        ViewMode::Xy => orthographic_screen(relative[0], relative[1], view, rect),
        ViewMode::Xz => orthographic_screen(relative[0], relative[2], view, rect),
        ViewMode::Yz => orthographic_screen(relative[1], relative[2], view, rect),
        ViewMode::Perspective => {
            let (right, up, forward) = camera_basis(view);
            let depth = dot(relative, forward);
            if !depth.is_finite() || depth <= MIN_DISTANCE * 0.25 {
                return None;
            }
            let focal = rect.height() as f64 / (2.0 * (vertical_fov_radians(view) / 2.0).tan());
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
            let units_per_pixel =
                safe_movement_speed(view.movement_speed) * 2.0 / rect.height() as f64;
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

pub(crate) fn vertical_fov_radians(view: &ViewState) -> f64 {
    let degrees = if view.vertical_fov_degrees.is_finite() {
        view.vertical_fov_degrees
            .clamp(MIN_VERTICAL_FOV_DEGREES, MAX_VERTICAL_FOV_DEGREES)
    } else {
        60.0
    };
    degrees.to_radians()
}

pub(crate) fn camera_basis(view: &ViewState) -> ([f64; 3], [f64; 3], [f64; 3]) {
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

fn safe_movement_speed(speed: f64) -> f64 {
    if speed.is_finite() {
        speed.abs().clamp(0.1, 1.0e6)
    } else {
        10.0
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
