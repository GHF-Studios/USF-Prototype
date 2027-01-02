use crate::runtime::UniverseSnapshot;
use crate::ui::visualization::representations::ViewportComposition;
pub use crate::ui::visualization::WorldGridLine;
use egui::{pos2, Pos2, Rect, Vec2};
use std::collections::BTreeMap;
use usf_core::{
    phenomenon::PhenomenonId, AddressedPosition, LocalPosition, Scale, ScalePathAddress,
    SemanticStateId,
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
}

/// A viewport's camera pose, perspective boom, and projection.
#[derive(Clone, Debug, PartialEq)]
pub struct ViewState {
    pub mode: ViewMode,
    pub cursor_locked: bool,
    /// User preference. An empty selection temporarily gives tracking no target.
    pub tracking_enabled: bool,
    pub tracking_target: Option<CameraTarget>,
    subject_camera_preferences: BTreeMap<CameraTarget, SubjectCameraPreference>,
    target_needs_framing: bool,
    tracked_center: Option<[f64; 3]>,
    /// Camera's world-space position. In perspective mode this is a view-only
    /// offset from `focus_point`.
    pub position: [f64; 3],
    /// World-space observation origin and start of the perspective camera boom.
    pub focus_point: [f64; 3],
    /// Address of the scale-local chart containing `focus_point`.
    pub focus_address: ScalePathAddress,
    /// User-controlled base distance from focus to camera. Wheel zoom is kept
    /// separately so scale changes do not rewrite this preference.
    pub boom_length: f64,
    /// Continuous local zoom, in decades, relative to this scale's center.
    /// It changes the effective camera distance and orthographic range, then
    /// wraps at a scale boundary. Perspective FOV stays fixed, and the
    /// configured boom preference is unchanged.
    pub(crate) scale_zoom_log10: f64,
    /// Vertical half-span for orthographic views.
    pub range: f64,
    pub yaw: f64,
    pub pitch: f64,
    pub vertical_fov_degrees: f64,
    pub movement_speed: f64,
    pub composition: ViewportComposition,
}

impl Default for ViewState {
    fn default() -> Self {
        Self {
            mode: ViewMode::Perspective,
            cursor_locked: false,
            tracking_enabled: true,
            tracking_target: None,
            subject_camera_preferences: BTreeMap::new(),
            target_needs_framing: false,
            tracked_center: None,
            position: [11.956_262, -11.956_262, 6.172_16],
            focus_point: [0.0; 3],
            focus_address: ScalePathAddress::root(Scale::COARSEST),
            boom_length: 18.0,
            scale_zoom_log10: 0.0,
            range: 10.0,
            yaw: -std::f64::consts::FRAC_PI_4,
            pitch: 0.35,
            vertical_fov_degrees: 60.0,
            movement_speed: 14.4,
            composition: ViewportComposition::default(),
        }
    }
}

impl ViewState {
    /// Full scale-local camera focus, including the nested cell path that
    /// selects which finer-scale realization contains it.
    pub(crate) fn addressed_focus(&self) -> Option<AddressedPosition> {
        AddressedPosition::new(
            self.focus_address.clone(),
            LocalPosition::new(self.focus_point).ok()?,
        )
        .ok()
    }

    /// Wheel zoom changes effective camera distance without changing the
    /// explicit boom preference exposed by the Camera controls.
    pub(crate) fn scale_zoom_factor(&self) -> f64 {
        10.0_f64.powf(-self.scale_zoom_log10)
    }

    /// Continuous spatial scale coordinate. This remains invariant when wheel
    /// zoom rebases the local chart by one scale and wraps its local phase.
    pub(crate) fn continuous_scale_position(&self) -> f64 {
        f64::from(self.focus_address.scale().exponent()) - self.scale_zoom_log10
    }

    pub(crate) fn effective_boom_length(&self) -> f64 {
        let base = if self.boom_length.is_finite() {
            self.boom_length.abs().clamp(MIN_DISTANCE, 1.0e6)
        } else {
            18.0
        };
        (base * self.scale_zoom_factor()).clamp(MIN_DISTANCE, 1.0e6)
    }

    pub(crate) fn effective_view_range(&self) -> f64 {
        (self.range.abs() * self.scale_zoom_factor()).clamp(MIN_RANGE, 1.0e6)
    }

    /// Re-express the camera in a different global scale while preserving its
    /// scale-local framing. The explicit base boom and fractional wheel zoom
    /// remain separate from the scale address.
    pub fn rebase_scale(&mut self, from: Scale, to: Scale) -> bool {
        let Ok(current) = AddressedPosition::new(
            self.focus_address.clone(),
            LocalPosition::new(self.focus_point).expect("camera focus is finite"),
        ) else {
            return false;
        };
        if current.scale() != from {
            return false;
        }
        let Ok(next) = current.at_scale(to) else {
            return false;
        };
        let old_focus = self.focus_point;
        let offset = std::array::from_fn::<_, 3, _>(|axis| self.position[axis] - old_focus[axis]);
        self.focus_point = next.local().coordinates();
        let scale_factor = from.coordinate_factor_to(to);
        self.position =
            std::array::from_fn(|axis| self.focus_point[axis] + offset[axis] * scale_factor);
        self.focus_address = next.address().clone();
        // Tracking centers are scale-local too. The next observation seeds a
        // center in the new chart instead of treating old local coordinates
        // as a physical displacement in this one.
        self.tracked_center = None;
        true
    }

    /// Set a focus point in the current chart while carrying its address when
    /// the new point crosses one or more cell boundaries.
    pub fn set_focus_local(&mut self, focus: [f64; 3]) -> bool {
        let Ok(mut addressed) = AddressedPosition::new(
            self.focus_address.clone(),
            LocalPosition::new(self.focus_point).expect("camera focus is finite"),
        ) else {
            return false;
        };
        let root_cell = addressed.address().root_cell();
        let delta = std::array::from_fn(|axis| focus[axis] - self.focus_point[axis]);
        if addressed.translate(delta).is_err() || addressed.address().root_cell() != root_cell {
            return false;
        }
        let offset =
            std::array::from_fn::<_, 3, _>(|axis| self.position[axis] - self.focus_point[axis]);
        self.focus_point = addressed.local().coordinates();
        self.position = std::array::from_fn(|axis| self.focus_point[axis] + offset[axis]);
        self.focus_address = addressed.address().clone();
        true
    }

    /// Focus a scale-local extent while adopting its authored chart address.
    pub fn focus_extent_in_address(
        &mut self,
        extent: [f64; 3],
        radius: f64,
        aspect: f32,
        address: Option<ScalePathAddress>,
    ) {
        if let Some(address) = address.filter(|address| {
            LocalPosition::new(extent)
                .ok()
                .and_then(|local| AddressedPosition::new(address.clone(), local).ok())
                .is_some()
        }) {
            self.focus_address = address;
            self.focus_point = extent;
        } else {
            self.set_focus_local(extent);
        }
        self.focus_extent(extent, radius, aspect);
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
                false
            } else {
                true
            }
        });
        self.tracked_center = None;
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
            self.tracked_center = None;
            return;
        }
        let current_scale = self.focus_address.scale().exponent().to_string();
        let Some(extent) = target_extent(snapshot, target, &current_scale) else {
            return;
        };
        if self.target_needs_framing {
            let address = target_realization(snapshot, target, &current_scale).and_then(|id| {
                snapshot
                    .spatial_geometry
                    .iter()
                    .find(|geometry| geometry.realization_id == Some(id))
                    .and_then(|geometry| geometry.realization_address.clone())
            });
            self.focus_extent_in_address(extent.center, extent.radius, aspect, address);
            self.target_needs_framing = false;
            self.tracked_center = Some(extent.center);
            return;
        }
        if let Some(previous_center) = self.tracked_center.replace(extent.center) {
            let movement: [f64; 3] =
                std::array::from_fn(|axis| extent.center[axis] - previous_center[axis]);
            let focus = std::array::from_fn(|axis| self.focus_point[axis] + movement[axis]);
            self.set_focus_local(focus);
            for (position, delta) in self.position.iter_mut().zip(movement) {
                *position += delta;
            }
        }
    }

    pub fn release_tracking(&mut self) {
        self.remember_tracking_view();
        self.tracking_enabled = false;
        self.tracking_target = None;
        self.target_needs_framing = false;
        self.tracked_center = None;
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
                self.set_focus_local(extent);
                self.position = self.focus_point;
                self.range = (radius * 1.3).max(0.1);
            }
            ViewMode::Perspective => {
                let aspect = f64::from(aspect).max(0.1);
                let half_fov = vertical_fov_radians(self) * 0.5;
                let horizontal_half_fov = (half_fov.tan() * aspect).atan();
                let limiting_half_fov = half_fov.min(horizontal_half_fov);
                let distance = (radius + radius * 1.15 / limiting_half_fov.tan()).max(0.1);
                let (_, _, forward) = camera_basis(self);
                self.set_focus_local(extent);
                self.boom_length = distance / self.scale_zoom_factor();
                self.position =
                    std::array::from_fn(|axis| self.focus_point[axis] - forward[axis] * distance);
            }
        }
        self.remember_tracking_view();
    }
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
    current_scale: &str,
) -> Option<crate::runtime::SpatialExtent> {
    match target {
        CameraTarget::Phenomenon(id) => snapshot
            .phenomenon_models
            .iter()
            .find(|item| {
                item.phenomenon_id == *id
                    && item.scale == current_scale
            })
            .or_else(|| {
                snapshot
                    .phenomenon_models
                    .iter()
                    .find(|item| item.phenomenon_id == *id)
            })
            .and_then(|item| item.spatial_extent),
        CameraTarget::SemanticState(id) => snapshot
            .semantic_states
            .iter()
            .find(|item| &item.id == id)
            .and_then(|item| item.spatial_extent),
    }
}

fn target_realization(
    snapshot: &UniverseSnapshot,
    target: &CameraTarget,
    current_scale: &str,
) -> Option<usf_core::RealizationId> {
    match target {
        CameraTarget::Phenomenon(id) => snapshot
            .phenomenon_models
            .iter()
            .find(|item| {
                item.phenomenon_id == *id
                    && item.scale == current_scale
            })
            .or_else(|| {
                snapshot
                    .phenomenon_models
                    .iter()
                    .find(|item| item.phenomenon_id == *id)
            })
            .map(|item| item.realization_id),
        CameraTarget::SemanticState(id) => snapshot
            .semantic_states
            .iter()
            .find(|item| &item.id == id)
            .and_then(|item| item.realization_id),
    }
}

/// A bounded chunk neighborhood around the boom origin, faded and highlighted
/// relative to the camera's physical position.
pub fn world_grid_lines(boom_origin: [f64; 3], camera_position: [f64; 3]) -> Vec<WorldGridLine> {
    world_grid_lines_with_radius(boom_origin, camera_position, WORLD_GRID_CHUNK_RADIUS, None)
}

pub(crate) fn composite_world_grid_lines(
    boom_origin: [f64; 3],
    camera_position: [f64; 3],
) -> Vec<WorldGridLine> {
    // One chart unit is one world partition at that scale. Projecting it
    // through the decimal ladder makes the next scale's partition exactly a
    // tenth the size inside its parent cell.
    world_grid_lines_with_radius(boom_origin, camera_position, 1, Some(1.0))
}

fn world_grid_lines_with_radius(
    boom_origin: [f64; 3],
    camera_position: [f64; 3],
    chunk_radius: i64,
    chunk_size_override: Option<f64>,
) -> Vec<WorldGridLine> {
    let boom_origin = finite_center(boom_origin)
        .map(|coordinate| coordinate.clamp(-MAX_GRID_WORLD_COORDINATE, MAX_GRID_WORLD_COORDINATE));
    let camera_position = finite_center(camera_position)
        .map(|coordinate| coordinate.clamp(-MAX_GRID_WORLD_COORDINATE, MAX_GRID_WORLD_COORDINATE));
    let camera_distance = length(subtract(camera_position, boom_origin));
    let chunk_size = chunk_size_override
        .filter(|size| size.is_finite() && *size > 0.0)
        .unwrap_or_else(|| world_grid_chunk_size(camera_distance));
    let base = boom_origin.map(|coordinate| (coordinate / chunk_size).floor() as i64);
    let mut edges = BTreeMap::<(usize, i64, i64, i64), f32>::new();
    let load_radius = chunk_size * chunk_radius as f64;
    let (fade_start, fade_end) = if camera_distance > load_radius {
        (camera_distance - load_radius, camera_distance + load_radius)
    } else {
        (WORLD_GRID_FADE_START_DISTANCE, WORLD_GRID_FADE_END_DISTANCE)
    };

    for z in -chunk_radius..=chunk_radius {
        for y in -chunk_radius..=chunk_radius {
            for x in -chunk_radius..=chunk_radius {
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
                scale_offset: 0,
                chart_anchor: boom_origin,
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
    project_world_with_basis(point, view, rect, None)
}

pub(crate) type CameraBasis = ([f64; 3], [f64; 3], [f64; 3]);

pub(crate) fn project_world_with_basis(
    point: [f64; 3],
    view: &ViewState,
    rect: Rect,
    basis: Option<&CameraBasis>,
) -> Option<Pos2> {
    project_world_in_rebased_chart(point, view, rect, view.focus_point, 1.0, basis)
}

/// Project a point from a scale-local chart around its addressed observer
/// position. `chart_anchor` is the observer's local position in that chart;
/// `scale_factor` converts chart displacements into active-chart units.
pub(crate) fn project_world_in_rebased_chart(
    point: [f64; 3],
    view: &ViewState,
    rect: Rect,
    chart_anchor: [f64; 3],
    scale_factor: f64,
    basis: Option<&CameraBasis>,
) -> Option<Pos2> {
    if !usable_rect(rect) || !point.iter().all(|v| v.is_finite()) {
        return None;
    }
    if !scale_factor.is_finite() || scale_factor <= 0.0 {
        return None;
    }
    if !chart_anchor.iter().all(|coordinate| coordinate.is_finite()) {
        return None;
    }
    let relative = std::array::from_fn(|axis| {
        (point[axis] - chart_anchor[axis]) * scale_factor
            - (view.position[axis] - view.focus_point[axis])
    });
    if !relative.iter().all(|coordinate| coordinate.is_finite()) {
        return None;
    }
    let range = view.effective_view_range();
    let (screen_x, screen_y) = match view.mode {
        ViewMode::Xy => orthographic_screen(relative[0], relative[1], range, rect),
        ViewMode::Xz => orthographic_screen(relative[0], relative[2], range, rect),
        ViewMode::Yz => orthographic_screen(relative[1], relative[2], range, rect),
        ViewMode::Perspective => {
            let (right, up, forward) = basis.copied().unwrap_or_else(|| camera_basis(view));
            let depth = dot(relative, forward);
            if !depth.is_finite() || depth <= camera_near_clip_distance(view) {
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
            let units_per_pixel = view.effective_view_range() * 2.0 / rect.height() as f64;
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
            let units_per_pixel = view.effective_boom_length()
                * 2.0
                * (vertical_fov_radians(view) * 0.5).tan()
                / rect.height() as f64;
            let (right, up, _) = camera_basis(view);
            add(
                scale(right, delta.x as f64 * units_per_pixel),
                scale(up, -delta.y as f64 * units_per_pixel),
            )
        }
    }
}

fn orthographic_screen(x: f64, y: f64, range: f64, rect: Rect) -> (f64, f64) {
    let range = safe_range(range);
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

/// Keep the near clip close to the camera as wheel zoom approaches a surface.
/// The surface renderer and software projections share this value so they do
/// not disagree about whether a nearby point is visible.
pub(crate) fn camera_near_clip_distance(view: &ViewState) -> f64 {
    (view.effective_boom_length() * 1.0e-4).clamp(1.0e-5, 1.0e-2)
}

pub(crate) fn camera_basis(view: &ViewState) -> CameraBasis {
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

pub(crate) fn view_basis(view: &ViewState) -> CameraBasis {
    match view.mode {
        ViewMode::Perspective => camera_basis(view),
        ViewMode::Xy => ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, -1.0]),
        ViewMode::Xz => ([-1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, -1.0, 0.0]),
        ViewMode::Yz => ([0.0, 1.0, 0.0], [0.0, 0.0, 1.0], [-1.0, 0.0, 0.0]),
    }
}

pub(crate) fn place_camera_on_boom(view: &mut ViewState) {
    let (_, _, forward) = camera_basis(view);
    let boom = view.effective_boom_length();
    if !view.boom_length.is_finite() {
        view.boom_length = 18.0;
    } else {
        view.boom_length = view.boom_length.abs().clamp(MIN_DISTANCE, 1.0e6);
    }
    view.position = std::array::from_fn(|axis| view.focus_point[axis] - forward[axis] * boom);
    view.remember_tracking_view();
}

pub(crate) fn translate_camera_rig(view: &mut ViewState, delta: [f64; 3]) {
    if delta.iter().any(|value| value.is_finite() && *value != 0.0) {
        view.release_tracking();
    }
    let focus = std::array::from_fn(|axis| view.focus_point[axis] + delta[axis]);
    view.set_focus_local(focus);
}

pub(crate) fn keep_focus_on_heading(view: &mut ViewState) {
    let (_, _, forward) = camera_basis(view);
    let boom = view.effective_boom_length();
    let focus = std::array::from_fn(|axis| view.position[axis] + forward[axis] * boom);
    view.set_focus_local(focus);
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
