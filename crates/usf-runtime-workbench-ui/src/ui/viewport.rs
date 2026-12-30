use crate::runtime::{ScaleSelection, SpatialExtent, UniverseSnapshot};
use crate::ui::chart_transform::ChartTransform;
pub use crate::ui::visualization::WorldGridLine;
use crate::ui::visualization::representations::ViewportComposition;
use eframe::egui::{Pos2, Rect, Vec2, pos2};
use std::collections::BTreeMap;
use usf_core::{
    SemanticStateId,
    phenomenon::{PhenomenonId, SpatialChartId},
    runtime::{ObservationContext, ViewDemand},
};

const MIN_WORLD_GRID_CHUNK_SIZE: f64 = 8.0;
const MAX_GRID_WORLD_COORDINATE: f64 = 1.0e15;
/// Hard radius in chunk centers: at most 343 candidates, fewer after spherical culling.
const WORLD_GRID_CHUNK_RADIUS: i64 = 3;
const WORLD_GRID_FADE_START_DISTANCE: f64 = 10.0;
const WORLD_GRID_FADE_END_DISTANCE: f64 = 24.0;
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

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CameraTarget {
    Phenomenon(PhenomenonId),
    SemanticState(SemanticStateId),
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct SubjectCameraPreference {
    boom_length: f64,
    yaw: f64,
    pitch: f64,
    roll: f64,
}

/// A viewport's camera pose, perspective boom, and projection.
#[derive(Clone, Debug, PartialEq)]
pub struct ViewState {
    pub mode: ViewMode,
    /// Scale presentation currently framed by this viewport.
    pub observed_scale: ScaleSelection,
    /// Finest scale currently included by the all-scales composite. Wheel
    /// zoom moves this with the active local chart without changing the
    /// simulation clock or scale definitions.
    pub composite_scale_floor: Option<String>,
    /// Scale-local chart that currently anchors the composite observer.
    /// Scale navigation follows one authored spatial mapping at a time.
    pub composite_chart_anchor: Option<SpatialChartId>,
    /// Smooth-scroll remainder used to move the composite view's detail floor
    /// one authored scale at a time.
    pub composite_scale_scroll: f64,
    pub cursor_locked: bool,
    /// User preference. An empty selection temporarily gives tracking no target.
    pub tracking_enabled: bool,
    pub tracking_target: Option<CameraTarget>,
    subject_camera_preferences: BTreeMap<CameraTarget, SubjectCameraPreference>,
    target_needs_framing: bool,
    /// Camera's world-space position. In perspective mode this is a view-only
    /// offset from `focus_point`.
    pub position: [f64; 3],
    /// World-space observation origin and start of the perspective camera boom.
    pub focus_point: [f64; 3],
    /// Distance from the focus point to the camera, changed by perspective zoom.
    pub boom_length: f64,
    /// Vertical half-span for orthographic views.
    pub range: f64,
    pub yaw: f64,
    pub pitch: f64,
    /// Camera roll is normally zero. Chart changes can rotate the observer's
    /// local up direction, so preserving it is part of a continuous mapping.
    pub roll: f64,
    pub vertical_fov_degrees: f64,
    pub movement_speed: f64,
    pub composition: ViewportComposition,
}

impl Default for ViewState {
    fn default() -> Self {
        Self {
            mode: ViewMode::Perspective,
            observed_scale: ScaleSelection::Default,
            composite_scale_floor: None,
            composite_chart_anchor: None,
            composite_scale_scroll: 0.0,
            cursor_locked: false,
            tracking_enabled: true,
            tracking_target: None,
            subject_camera_preferences: BTreeMap::new(),
            target_needs_framing: false,
            position: [11.956_262, -11.956_262, 6.172_16],
            focus_point: [0.0; 3],
            boom_length: 18.0,
            range: 10.0,
            yaw: -std::f64::consts::FRAC_PI_4,
            pitch: 0.35,
            roll: 0.0,
            vertical_fov_degrees: 60.0,
            movement_speed: 14.4,
            composition: ViewportComposition::default(),
        }
    }
}

impl ViewState {
    /// Describe the visible volume in the current scale-local chart. The near
    /// and far limits are world-space presentation limits; they never change
    /// simulation time or the authored scale hierarchy.
    pub fn view_demand(&self, aspect: f64, selection: &ScaleSelection) -> ViewDemand {
        let aspect = if aspect.is_finite() {
            aspect.max(1.0e-6)
        } else {
            1.0
        };
        let (right, up, forward) = match self.mode {
            ViewMode::Xy => ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]),
            ViewMode::Xz => ([1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, -1.0, 0.0]),
            ViewMode::Yz => ([0.0, 1.0, 0.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]),
            ViewMode::Perspective => camera_basis(self),
        };
        let camera = finite_center(self.position);
        let near = 0.01;
        let far = 1.0e15;
        let planes = match self.mode {
            ViewMode::Perspective => {
                let half_vertical = (vertical_fov_radians(self) * 0.5).clamp(1.0e-4, 1.5);
                let half_horizontal = (half_vertical.tan() * aspect).atan();
                let sin_h = half_horizontal.sin();
                let cos_h = half_horizontal.cos();
                let sin_v = half_vertical.sin();
                let cos_v = half_vertical.cos();
                [
                    plane(add(scale(forward, sin_h), scale(right, cos_h)), camera),
                    plane(subtract(scale(forward, sin_h), scale(right, cos_h)), camera),
                    plane(add(scale(forward, sin_v), scale(up, cos_v)), camera),
                    plane(subtract(scale(forward, sin_v), scale(up, cos_v)), camera),
                    plane(forward, add(camera, scale(forward, near))),
                    plane(scale(forward, -1.0), add(camera, scale(forward, far))),
                ]
            }
            ViewMode::Xy | ViewMode::Xz | ViewMode::Yz => {
                let half_height = self.range.abs().max(MIN_RANGE);
                let half_width = half_height * aspect;
                [
                    plane(right, add(camera, scale(right, -half_width))),
                    plane(scale(right, -1.0), add(camera, scale(right, half_width))),
                    plane(up, add(camera, scale(up, -half_height))),
                    plane(scale(up, -1.0), add(camera, scale(up, half_height))),
                    plane(forward, add(camera, scale(forward, near))),
                    plane(scale(forward, -1.0), add(camera, scale(forward, far))),
                ]
            }
        };
        ViewDemand {
            chart_anchor: if selection.is_all() {
                self.composite_chart_anchor
            } else {
                None
            },
            scale_floor: match selection {
                ScaleSelection::All => self.composite_scale_floor.clone(),
                ScaleSelection::Specific(scale) => Some(scale.clone()),
                ScaleSelection::Default => None,
            },
            planes,
        }
    }

    pub fn set_tracking_target(&mut self, target: Option<CameraTarget>) {
        if !self.tracking_enabled || self.tracking_target == target {
            return;
        }
        self.remember_tracking_view();
        self.target_needs_framing = target.as_ref().is_some_and(|target| {
            if let Some(preference) = self.subject_camera_preferences.get(target).copied() {
                self.boom_length = preference.boom_length;
                self.yaw = preference.yaw;
                self.pitch = preference.pitch;
                self.roll = preference.roll;
                false
            } else {
                true
            }
        });
        self.tracking_target = target;
    }

    fn remember_tracking_view(&mut self) {
        if self.mode != ViewMode::Perspective || !self.boom_length.is_finite() {
            return;
        }
        if let Some(target) = self.tracking_target.clone() {
            self.subject_camera_preferences.insert(
                target,
                SubjectCameraPreference {
                    boom_length: self.boom_length,
                    yaw: self.yaw,
                    pitch: self.pitch,
                    roll: self.roll,
                },
            );
        }
    }

    /// Follow the live center of the selected extent while preserving the
    /// user's current boom length or orthographic range.
    pub fn update_tracking(&mut self, snapshot: &UniverseSnapshot, aspect: f32) {
        if !self.tracking_enabled {
            return;
        }
        let Some(target) = self.tracking_target.as_ref() else {
            return;
        };
        if !target_exists(snapshot, target) {
            self.tracking_target = None;
            self.target_needs_framing = false;
            return;
        }
        let Some(mut extent) = target_extent(snapshot, target) else {
            return;
        };
        if let Some(anchor) = self.composite_chart_anchor {
            let Some(mapped) = extent_in_chart(snapshot, extent, anchor) else {
                return;
            };
            extent = mapped;
        }
        if self.target_needs_framing {
            self.focus_extent(extent.center, extent.radius, aspect);
            self.target_needs_framing = false;
            return;
        }
        match self.mode {
            ViewMode::Perspective => {
                self.focus_point = extent.center;
                place_camera_on_boom(self);
            }
            ViewMode::Xy | ViewMode::Xz | ViewMode::Yz => {
                self.position = extent.center;
                self.focus_point = extent.center;
            }
        }
    }

    pub fn release_tracking(&mut self) {
        self.remember_tracking_view();
        self.tracking_enabled = false;
        self.tracking_target = None;
        self.target_needs_framing = false;
    }

    /// The world-space point represented by this observer. In perspective
    /// mode, the camera position is only an offset used to project that point.
    pub fn observation_origin(&self) -> [f64; 3] {
        if self.mode == ViewMode::Perspective {
            self.focus_point
        } else {
            self.position
        }
    }

    /// Move the observer to a stable orbit around a world-space extent. In
    /// perspective mode the camera stays outside the extent and keeps its
    /// current viewing direction; wheel zoom changes the resulting boom.
    pub fn focus_extent(&mut self, extent: [f64; 3], radius: f64, aspect: f32) {
        if !extent.iter().all(|coordinate| coordinate.is_finite())
            || !radius.is_finite()
            || radius < 0.0
        {
            return;
        }
        match self.mode {
            ViewMode::Xy | ViewMode::Xz | ViewMode::Yz => {
                self.position = extent;
                self.focus_point = extent;
                self.range = (radius * 1.3).max(0.1);
            }
            ViewMode::Perspective => {
                let aspect = f64::from(aspect).max(0.1);
                let half_fov = vertical_fov_radians(self) * 0.5;
                let horizontal_half_fov = (half_fov.tan() * aspect).atan();
                let limiting_half_fov = half_fov.min(horizontal_half_fov);
                let distance = (radius + radius * 1.15 / limiting_half_fov.tan()).max(0.1);
                let (_, _, forward) = camera_basis(self);
                self.focus_point = extent;
                self.boom_length = distance;
                self.position = std::array::from_fn(|axis| extent[axis] - forward[axis] * distance);
            }
        }
        self.remember_tracking_view();
    }
}

/// Publish view demand only when a visible provider needs spatial realization.
/// Rendering-only overlays must not drive POC-owned residency work.
pub fn publish_view_demand(
    context: &mut ObservationContext,
    view: &mut ViewState,
    snapshot: &UniverseSnapshot,
    rect: Rect,
    providers: &crate::ui::visualization::providers::ProviderRegistry,
) {
    let chart_pose_is_publishable = if context.scale.is_all() {
        crate::ui::scale_navigation::reconcile_anchor(
            view,
            snapshot,
            rect.width() / rect.height().max(1.0),
        )
    } else {
        true
    };
    context.view_demand = (chart_pose_is_publishable
        && providers.composition_requests_spatial_realization(&view.composition))
    .then(|| {
        let aspect = f64::from(rect.width() / rect.height().max(1.0));
        view.view_demand(aspect, &context.scale)
    });
}

fn target_exists(snapshot: &UniverseSnapshot, target: &CameraTarget) -> bool {
    match target {
        CameraTarget::Phenomenon(id) => snapshot.phenomena.iter().any(|item| item.id == *id),
        CameraTarget::SemanticState(id) => {
            snapshot.semantic_states.iter().any(|item| &item.id == id)
        }
    }
}

fn target_extent(
    snapshot: &UniverseSnapshot,
    target: &CameraTarget,
) -> Option<crate::runtime::SpatialExtent> {
    match target {
        CameraTarget::Phenomenon(id) => snapshot
            .phenomena
            .iter()
            .find(|item| item.id == *id)
            .and_then(|item| item.spatial_extent),
        CameraTarget::SemanticState(id) => snapshot
            .semantic_states
            .iter()
            .find(|item| &item.id == id)
            .and_then(|item| item.spatial_extent),
    }
}

fn extent_in_chart(
    snapshot: &UniverseSnapshot,
    extent: SpatialExtent,
    target: SpatialChartId,
) -> Option<SpatialExtent> {
    let source = extent.chart_id?;
    if source == target {
        return Some(extent);
    }
    let mut queue = std::collections::VecDeque::from([(source, extent)]);
    let mut visited = std::collections::BTreeSet::new();
    while let Some((chart, current)) = queue.pop_front() {
        if !visited.insert(chart) {
            continue;
        }
        for mapping in &snapshot.spatial_chart_mappings {
            let (next, transform) = if mapping.source == chart {
                (mapping.target, ChartTransform::from_chart_mapping(mapping))
            } else if mapping.target == chart {
                (
                    mapping.source,
                    ChartTransform::from_chart_mapping(mapping).and_then(ChartTransform::inverse),
                )
            } else {
                continue;
            };
            let Some(transform) = transform else { continue };
            let center = transform.point(current.center);
            let radius = current.radius * transform_radius_factor(transform);
            if !center.iter().all(|coordinate| coordinate.is_finite()) || !radius.is_finite() {
                continue;
            }
            let mapped = SpatialExtent {
                chart_id: Some(next),
                center,
                radius,
            };
            if next == target {
                return Some(mapped);
            }
            queue.push_back((next, mapped));
        }
    }
    None
}

fn transform_radius_factor(transform: ChartTransform) -> f64 {
    (0..3)
        .map(|column| {
            (0..3)
                .map(|row| transform.linear[row][column].powi(2))
                .sum::<f64>()
                .sqrt()
        })
        .fold(0.0, f64::max)
}

/// A bounded chunk neighborhood around the boom origin, faded and highlighted
/// relative to the camera's physical position.
pub fn world_grid_lines(boom_origin: [f64; 3], camera_position: [f64; 3]) -> Vec<WorldGridLine> {
    let boom_origin = finite_center(boom_origin)
        .map(|coordinate| coordinate.clamp(-MAX_GRID_WORLD_COORDINATE, MAX_GRID_WORLD_COORDINATE));
    let camera_position = finite_center(camera_position)
        .map(|coordinate| coordinate.clamp(-MAX_GRID_WORLD_COORDINATE, MAX_GRID_WORLD_COORDINATE));
    let camera_distance = length(subtract(camera_position, boom_origin));
    let chunk_size = world_grid_chunk_size(camera_distance);
    let base = boom_origin.map(|coordinate| (coordinate / chunk_size).floor() as i64);
    let mut edges = BTreeMap::<(usize, i64, i64, i64), f32>::new();
    let load_radius = chunk_size * WORLD_GRID_CHUNK_RADIUS as f64;
    let (fade_start, fade_end) = if camera_distance > load_radius {
        (camera_distance - load_radius, camera_distance + load_radius)
    } else {
        (WORLD_GRID_FADE_START_DISTANCE, WORLD_GRID_FADE_END_DISTANCE)
    };

    for z in -WORLD_GRID_CHUNK_RADIUS..=WORLD_GRID_CHUNK_RADIUS {
        for y in -WORLD_GRID_CHUNK_RADIUS..=WORLD_GRID_CHUNK_RADIUS {
            for x in -WORLD_GRID_CHUNK_RADIUS..=WORLD_GRID_CHUNK_RADIUS {
                let cell = [base[0] + x, base[1] + y, base[2] + z];
                let center = cell.map(|index| (index as f64 + 0.5) * chunk_size);
                let origin_distance = length(subtract(center, boom_origin));
                if origin_distance > load_radius {
                    continue;
                }
                let camera_distance = length(subtract(center, camera_position));
                let fade = grid_chunk_fade(camera_distance, fade_start, fade_end);
                for axis in 0..3 {
                    let (first_axis, second_axis) = grid_other_axes(axis);
                    for first_side in 0..=1 {
                        for second_side in 0..=1 {
                            let mut start = cell;
                            start[first_axis] += first_side;
                            start[second_axis] += second_side;
                            edges
                                .entry((axis, start[0], start[1], start[2]))
                                .and_modify(|existing| *existing = existing.max(fade))
                                .or_insert(fade);
                        }
                    }
                }
            }
        }
    }

    let nearest = camera_position.map(|coordinate| (coordinate / chunk_size).round() as i64);
    edges
        .into_iter()
        .map(|((axis, x, y, z), opacity)| {
            let indices = [x, y, z];
            let start = indices.map(|index| index as f64 * chunk_size);
            let mut end = start;
            end[axis] += chunk_size;
            let (first_axis, second_axis) = grid_other_axes(axis);
            let major = indices[first_axis] == nearest[first_axis]
                && indices[second_axis] == nearest[second_axis];
            WorldGridLine {
                start,
                end,
                axis,
                major,
                opacity,
            }
        })
        .collect()
}

fn world_grid_chunk_size(camera_distance: f64) -> f64 {
    let desired = (camera_distance / 5.0).max(MIN_WORLD_GRID_CHUNK_SIZE);
    let magnitude = 10.0_f64.powf(desired.log10().floor());
    [1.0, 2.0, 5.0, 10.0]
        .into_iter()
        .map(|step| step * magnitude)
        .find(|step| *step >= desired)
        .unwrap_or(10.0 * magnitude)
}

fn grid_other_axes(axis: usize) -> (usize, usize) {
    match axis {
        0 => (1, 2),
        1 => (0, 2),
        _ => (0, 1),
    }
}

fn grid_chunk_fade(distance: f64, fade_start: f64, load_radius: f64) -> f32 {
    if distance <= fade_start {
        return 1.0;
    }
    let t = ((distance - fade_start) / (load_radius - fade_start)).clamp(0.0, 1.0);
    (1.0 - t * t * (3.0 - 2.0 * t)) as f32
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
    let roll = if view.roll.is_finite() {
        view.roll
    } else {
        0.0
    };
    let (sin, cos) = roll.sin_cos();
    let rolled_right = add(scale(right, cos), scale(up, sin));
    let rolled_up = add(scale(up, cos), scale(right, -sin));
    (rolled_right, rolled_up, forward)
}

pub(crate) fn place_camera_on_boom(view: &mut ViewState) {
    let (_, _, forward) = camera_basis(view);
    let boom = if view.boom_length.is_finite() {
        view.boom_length.abs().clamp(MIN_DISTANCE, 1.0e6)
    } else {
        18.0
    };
    view.boom_length = boom;
    view.position = std::array::from_fn(|axis| view.focus_point[axis] - forward[axis] * boom);
    view.remember_tracking_view();
}

pub(crate) fn translate_camera_rig(view: &mut ViewState, delta: [f64; 3]) {
    if delta.iter().any(|value| value.is_finite() && *value != 0.0) {
        view.release_tracking();
    }
    for (position, delta) in view.position.iter_mut().zip(delta) {
        *position += delta;
    }
    for (focus, delta) in view.focus_point.iter_mut().zip(delta) {
        *focus += delta;
    }
}

pub(crate) fn keep_focus_on_heading(view: &mut ViewState) {
    let (_, _, forward) = camera_basis(view);
    view.focus_point =
        std::array::from_fn(|axis| view.position[axis] + forward[axis] * view.boom_length);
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

fn plane(normal: [f64; 3], point: [f64; 3]) -> [f64; 4] {
    [normal[0], normal[1], normal[2], -dot(normal, point)]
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
