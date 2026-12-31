//! One depth-tested GPU pass shared by all spatial surface layers in a viewport.
use crate::ui::viewport::{self, ViewMode, ViewState};
use eframe::{egui, egui_glow as egui_gl, glow};
use egui::{Color32, Painter, Rect, Shape};
use glow::HasContext as _;
use std::sync::{Arc, Mutex};

const CLIP_DEPTH_SCALE: f64 = 1.0e35;

#[derive(Clone, Copy, Debug)]
pub(super) struct ApertureVolume {
    pub(super) center: [f64; 3],
    pub(super) world_to_local: [[f64; 3]; 3],
    pub(super) camera: [f64; 3],
    pub(super) forward: [f64; 3],
}

impl ApertureVolume {
    fn point(self, point: [f64; 3]) -> [f32; 3] {
        std::array::from_fn(|row| {
            (0..3)
                .map(|column| {
                    self.world_to_local[row][column] * (point[column] - self.center[column])
                })
                .sum::<f64>() as f32
        })
    }

    fn vector(self, vector: [f64; 3]) -> [f32; 3] {
        std::array::from_fn(|row| {
            (0..3)
                .map(|column| self.world_to_local[row][column] * vector[column])
                .sum::<f64>() as f32
        })
    }
}

#[derive(Default)]
pub(crate) struct SurfaceBatch {
    triangles: Vec<SurfaceTriangle>,
    edges: Vec<SurfaceEdge>,
    labels: Vec<SurfaceLabel>,
}

pub(super) struct SurfaceTriangle {
    pub points: [[f64; 3]; 3],
    pub chart_points: [[f64; 3]; 3],
    pub colors: [Color32; 3],
    pub aperture: Option<ApertureVolume>,
}

pub(super) struct SurfaceEdge {
    pub start: [f64; 3],
    pub end: [f64; 3],
    pub chart_start: [f64; 3],
    pub chart_end: [f64; 3],
    pub color: Color32,
    pub width: f32,
    pub aperture: Option<ApertureVolume>,
}

pub(super) struct SurfaceLabel {
    pub position: [f64; 3],
    pub text: String,
}

#[derive(Clone, Copy)]
struct SurfaceProjection {
    view: ViewMode,
    position: [f64; 3],
    right: [f64; 3],
    up: [f64; 3],
    forward: [f64; 3],
    tangent: f64,
    aspect: f64,
    range: f64,
}

impl SurfaceProjection {
    fn new(view: &ViewState, rect: Rect) -> Self {
        let (right, up, forward) = viewport::camera_basis(view);
        Self {
            view: view.mode,
            position: view.position,
            right,
            up,
            forward,
            tangent: (viewport::vertical_fov_radians(view) * 0.5).tan(),
            aspect: rect.width() as f64 / rect.height().max(1.0) as f64,
            range: view.range.abs().max(1.0e-3),
        }
    }

    fn depth(self, point: [f64; 3]) -> f64 {
        match self.view {
            ViewMode::Perspective => (0..3)
                .map(|axis| (point[axis] - self.position[axis]) * self.forward[axis])
                .sum(),
            ViewMode::Xy => point[2],
            ViewMode::Xz => point[1],
            ViewMode::Yz => point[0],
        }
    }

    fn clip(self, point: [f64; 3]) -> Option<[f32; 4]> {
        if !point.iter().all(|coordinate| coordinate.is_finite()) {
            return None;
        }
        let relative = std::array::from_fn::<_, 3, _>(|axis| point[axis] - self.position[axis]);
        match self.view {
            ViewMode::Perspective => {
                let dot = |axis: [f64; 3]| {
                    (0..3)
                        .map(|index| relative[index] * axis[index])
                        .sum::<f64>()
                };
                let depth = dot(self.forward);
                if !depth.is_finite()
                    || depth <= 0.0
                    || !self.tangent.is_finite()
                    || self.tangent <= 0.0
                    || self.aspect <= 0.0
                {
                    return None;
                }
                let clip_depth = depth / CLIP_DEPTH_SCALE;
                (clip_depth.is_finite() && clip_depth > 0.0).then_some([
                    (dot(self.right) / (self.tangent * self.aspect * CLIP_DEPTH_SCALE)) as f32,
                    (dot(self.up) / (self.tangent * CLIP_DEPTH_SCALE)) as f32,
                    0.0,
                    clip_depth as f32,
                ])
            }
            mode => {
                let (x, y) = match mode {
                    ViewMode::Xy => (relative[0], relative[1]),
                    ViewMode::Xz => (relative[0], relative[2]),
                    ViewMode::Yz => (relative[1], relative[2]),
                    ViewMode::Perspective => unreachable!(),
                };
                Some([
                    (x / (self.range * self.aspect)) as f32,
                    (y / self.range) as f32,
                    0.0,
                    1.0,
                ])
            }
        }
    }
}

impl SurfaceBatch {
    pub(super) fn triangle(
        &mut self,
        points: [[f64; 3]; 3],
        chart_points: [[f64; 3]; 3],
        colors: [Color32; 3],
        aperture: Option<ApertureVolume>,
    ) {
        self.triangles.push(SurfaceTriangle {
            points,
            chart_points,
            colors,
            aperture,
        });
    }

    pub(super) fn edge(
        &mut self,
        start: [f64; 3],
        end: [f64; 3],
        chart_start: [f64; 3],
        chart_end: [f64; 3],
        color: Color32,
        width: f32,
        aperture: Option<ApertureVolume>,
    ) {
        self.edges.push(SurfaceEdge {
            start,
            end,
            chart_start,
            chart_end,
            color,
            width,
            aperture,
        });
    }

    pub fn label(&mut self, position: [f64; 3], text: String) {
        self.labels.push(SurfaceLabel { position, text });
    }

    pub fn is_empty(&self) -> bool {
        self.triangles.is_empty() && self.edges.is_empty() && self.labels.is_empty()
    }
}

#[derive(Clone, Copy)]
struct Vertex {
    clip: [f32; 4],
    color: [f32; 4],
    depth: f32,
    aperture_position: [f32; 3],
    aperture_camera: [f32; 3],
    aperture_forward: [f32; 3],
    aperture_enabled: f32,
}

/// Adds all collected surface triangles and feature edges as one GPU callback.
/// A shared pass makes depth values comparable across different meshes/layers.
pub(super) fn paint(painter: &Painter, rect: Rect, view: &ViewState, batch: SurfaceBatch) {
    if batch.is_empty() {
        return;
    }
    let perspective = view.mode == ViewMode::Perspective;
    let projection = SurfaceProjection::new(view, rect);
    let mut max_depth = 1.0_f64;
    let mut ortho_min = f64::INFINITY;
    let mut ortho_max = f64::NEG_INFINITY;
    for point in batch
        .triangles
        .iter()
        .flat_map(|triangle| triangle.points)
        .chain(batch.edges.iter().flat_map(|edge| [edge.start, edge.end]))
    {
        let depth = projection.depth(point);
        if !depth.is_finite() || (perspective && depth <= 0.0) {
            continue;
        }
        max_depth = max_depth.max(depth);
        ortho_min = ortho_min.min(depth);
        ortho_max = ortho_max.max(depth);
    }
    let ortho_span = (ortho_max - ortho_min).max(f64::EPSILON);

    let mut vertices = Vec::with_capacity(batch.triangles.len() * 3 + batch.edges.len() * 2);
    for triangle in &batch.triangles {
        let [Some(a), Some(b), Some(c)] = triangle.points.map(|point| projection.clip(point))
        else {
            continue;
        };
        for (index, ((clip, point), color)) in [a, b, c]
            .into_iter()
            .zip(triangle.points)
            .zip(triangle.colors)
            .enumerate()
        {
            let depth = projection.depth(point);
            vertices.push(Vertex {
                clip,
                color: rgba(color),
                depth: if perspective {
                    normalized_log_depth(depth, max_depth)
                } else {
                    ((ortho_max - depth) / ortho_span) as f32
                },
                aperture_position: triangle.aperture.map_or([0.0; 3], |aperture| {
                    aperture.point(triangle.chart_points[index])
                }),
                aperture_camera: triangle
                    .aperture
                    .map_or([0.0; 3], |aperture| aperture.point(aperture.camera)),
                aperture_forward: triangle
                    .aperture
                    .map_or([0.0; 3], |aperture| aperture.vector(aperture.forward)),
                aperture_enabled: f32::from(triangle.aperture.is_some()),
            });
        }
    }
    let triangle_vertex_count = vertices.len();
    let mut ordinary_lines = Vec::new();
    let mut selected_lines = Vec::new();
    for edge in &batch.edges {
        let Some(start) = projection.clip(edge.start) else {
            continue;
        };
        let Some(end) = projection.clip(edge.end) else {
            continue;
        };
        let edge_depth = |point| {
            if perspective {
                normalized_log_depth(projection.depth(point), max_depth)
            } else {
                ((ortho_max - projection.depth(point)) / ortho_span) as f32
            }
        };
        let line = if edge.width > 1.0 {
            &mut selected_lines
        } else {
            &mut ordinary_lines
        };
        line.push(Vertex {
            clip: start,
            color: rgba(edge.color),
            depth: edge_depth(edge.start),
            aperture_position: edge
                .aperture
                .map_or([0.0; 3], |aperture| aperture.point(edge.chart_start)),
            aperture_camera: edge
                .aperture
                .map_or([0.0; 3], |aperture| aperture.point(aperture.camera)),
            aperture_forward: edge
                .aperture
                .map_or([0.0; 3], |aperture| aperture.vector(aperture.forward)),
            aperture_enabled: f32::from(edge.aperture.is_some()),
        });
        line.push(Vertex {
            clip: end,
            color: rgba(edge.color),
            depth: edge_depth(edge.end),
            aperture_position: edge
                .aperture
                .map_or([0.0; 3], |aperture| aperture.point(edge.chart_end)),
            aperture_camera: edge
                .aperture
                .map_or([0.0; 3], |aperture| aperture.point(aperture.camera)),
            aperture_forward: edge
                .aperture
                .map_or([0.0; 3], |aperture| aperture.vector(aperture.forward)),
            aperture_enabled: f32::from(edge.aperture.is_some()),
        });
    }
    let line_vertex_start = triangle_vertex_count as i32;
    let line_vertex_count = ordinary_lines.len() as i32;
    let selected_line_start = line_vertex_start + line_vertex_count;
    let selected_line_count = selected_lines.len() as i32;
    vertices.extend(ordinary_lines);
    vertices.extend(selected_lines);
    let mut packed = Vec::<f32>::with_capacity(vertices.len() * 19);
    for vertex in vertices {
        packed.extend_from_slice(&vertex.clip);
        packed.extend_from_slice(&vertex.color);
        packed.push(vertex.depth);
        packed.extend_from_slice(&vertex.aperture_position);
        packed.extend_from_slice(&vertex.aperture_camera);
        packed.extend_from_slice(&vertex.aperture_forward);
        packed.push(vertex.aperture_enabled);
    }

    if triangle_vertex_count > 0 || line_vertex_count > 0 || selected_line_count > 0 {
        let renderer = renderer_for(painter);
        let callback = egui_gl::CallbackFn::new(move |info, gl_painter| {
            if let Ok(mut renderer) = renderer.lock() {
                renderer.paint(
                    gl_painter.gl(),
                    info,
                    &packed,
                    triangle_vertex_count as i32,
                    line_vertex_start,
                    line_vertex_count,
                    selected_line_start,
                    selected_line_count,
                    perspective,
                );
            }
        });
        painter.add(Shape::Callback(egui::PaintCallback {
            rect,
            callback: Arc::new(callback),
        }));
    }

    for label in batch.labels {
        if let Some(position) = viewport::project_world(label.position, view, rect) {
            painter.text(
                position,
                egui::Align2::CENTER_BOTTOM,
                label.text,
                egui::FontId::proportional(11.0),
                Color32::WHITE,
            );
        }
    }
}

fn renderer_for(painter: &Painter) -> Arc<Mutex<GlRenderer>> {
    let id = egui::Id::unique("usf.depth_buffered_surface_renderer");
    painter.ctx().data_mut(|data| {
        data.get_temp::<Arc<Mutex<GlRenderer>>>(id)
            .unwrap_or_else(|| {
                let renderer = Arc::new(Mutex::new(GlRenderer::default()));
                data.insert_temp(id, renderer.clone());
                renderer
            })
    })
}

fn rgba(color: Color32) -> [f32; 4] {
    let [red, green, blue, alpha] = color.to_normalized_gamma_f32();
    [red, green, blue, alpha]
}

fn normalized_log_depth(depth: f64, farthest_depth: f64) -> f32 {
    let depth = depth.max(0.0);
    let farthest_depth = farthest_depth.max(1.0);
    ((1.0 + depth).log2() / (1.0 + farthest_depth).log2()).clamp(0.0, 1.0) as f32
}

#[derive(Default)]
struct GlRenderer {
    objects: Option<GlObjects>,
}

struct GlObjects {
    gl: Arc<glow::Context>,
    program: glow::Program,
    vertex_array: glow::VertexArray,
    buffer: glow::Buffer,
}

impl Drop for GlObjects {
    fn drop(&mut self) {
        unsafe {
            self.gl.delete_buffer(self.buffer);
            self.gl.delete_vertex_array(self.vertex_array);
            self.gl.delete_program(self.program);
        }
    }
}

impl GlRenderer {
    fn paint(
        &mut self,
        gl: &Arc<glow::Context>,
        info: egui::PaintCallbackInfo,
        vertices: &[f32],
        triangle_count: i32,
        line_start: i32,
        line_count: i32,
        selected_line_start: i32,
        selected_line_count: i32,
        perspective: bool,
    ) {
        if self.objects.is_none() {
            self.objects = create_objects(gl.clone()).ok();
        }
        let Some(objects) = self.objects.as_ref() else {
            return;
        };
        let bytes = bytemuck::cast_slice(vertices);
        let viewport = info.viewport_in_pixels();
        let clip = info.clip_rect_in_pixels();
        let left = viewport.left_px.max(clip.left_px);
        let right = (viewport.left_px + viewport.width_px).min(clip.left_px + clip.width_px);
        let bottom = viewport.from_bottom_px.max(clip.from_bottom_px);
        let top = (viewport.from_bottom_px + viewport.height_px)
            .min(clip.from_bottom_px + clip.height_px);
        if right <= left || top <= bottom {
            return;
        }

        unsafe {
            objects.gl.enable(glow::SCISSOR_TEST);
            objects.gl.scissor(left, bottom, right - left, top - bottom);
            objects.gl.clear_depth_f32(1.0);
            objects.gl.depth_mask(true);
            objects.gl.clear(glow::DEPTH_BUFFER_BIT);
            objects.gl.enable(glow::DEPTH_TEST);
            objects.gl.disable(glow::CULL_FACE);
            objects.gl.bind_vertex_array(Some(objects.vertex_array));
            objects
                .gl
                .bind_buffer(glow::ARRAY_BUFFER, Some(objects.buffer));
            objects
                .gl
                .buffer_data_u8_slice(glow::ARRAY_BUFFER, &bytes, glow::DYNAMIC_DRAW);
            objects.gl.use_program(Some(objects.program));
            if let Some(location) = objects
                .gl
                .get_uniform_location(objects.program, "u_perspective")
            {
                objects
                    .gl
                    .uniform_1_i32(Some(&location), i32::from(perspective));
            }
            if triangle_count > 0 {
                objects.gl.disable(glow::BLEND);
                objects.gl.color_mask(false, false, false, false);
                objects.gl.depth_mask(true);
                objects.gl.depth_func(glow::LESS);
                objects.gl.draw_arrays(glow::TRIANGLES, 0, triangle_count);
                objects.gl.color_mask(true, true, true, true);
                objects.gl.enable(glow::BLEND);
                objects
                    .gl
                    .blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
                objects.gl.depth_mask(false);
                objects.gl.depth_func(glow::EQUAL);
                objects.gl.draw_arrays(glow::TRIANGLES, 0, triangle_count);
            }
            if triangle_count == 0 {
                objects.gl.depth_mask(false);
                objects.gl.depth_func(glow::LEQUAL);
            }
            if line_count > 0 {
                objects.gl.enable(glow::BLEND);
                objects
                    .gl
                    .blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
                objects.gl.depth_mask(false);
                objects.gl.depth_func(glow::LEQUAL);
                objects.gl.line_width(1.0);
                objects.gl.draw_arrays(glow::LINES, line_start, line_count);
            }
            if selected_line_count > 0 {
                objects.gl.enable(glow::BLEND);
                objects
                    .gl
                    .blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
                objects.gl.depth_mask(false);
                objects.gl.depth_func(glow::LEQUAL);
                objects.gl.line_width(2.0);
                objects
                    .gl
                    .draw_arrays(glow::LINES, selected_line_start, selected_line_count);
            }
            objects.gl.bind_vertex_array(None);
        }
    }
}

fn create_objects(gl: Arc<glow::Context>) -> Result<GlObjects, String> {
    const VERTEX_SHADER: &str = "#version 150\n\
        in vec4 a_clip;\n\
        in vec4 a_color;\n\
        in float a_depth;\n\
        in vec3 a_aperture_position;\n\
        in vec3 a_aperture_camera;\n\
        in vec3 a_aperture_forward;\n\
        in float a_aperture_enabled;\n\
        uniform int u_perspective;\n\
        out vec4 v_color;\n\
        out float v_depth;\n\
        out vec3 v_aperture_position;\n\
        flat out vec3 v_aperture_camera;\n\
        flat out vec3 v_aperture_forward;\n\
        flat out float v_aperture_enabled;\n\
        void main() { gl_Position = a_clip; v_color = a_color; v_depth = a_depth; v_aperture_position = a_aperture_position; v_aperture_camera = a_aperture_camera; v_aperture_forward = a_aperture_forward; v_aperture_enabled = a_aperture_enabled; }";
    const FRAGMENT_SHADER: &str = "#version 150\n\
        in vec4 v_color;\n\
        in float v_depth;\n\
        in vec3 v_aperture_position;\n\
        flat in vec3 v_aperture_camera;\n\
        flat in vec3 v_aperture_forward;\n\
        flat in float v_aperture_enabled;\n\
        uniform int u_perspective;\n\
        out vec4 out_color;\n\
        bool aperture_behind_fragment(vec3 origin, vec3 direction, float fragment_t) {\n\
            float near_t = -1.0e30;\n\
            float far_t = 1.0e30;\n\
            for (int axis = 0; axis < 3; ++axis) {\n\
                if (abs(direction[axis]) < 1.0e-8) {\n\
                    if (origin[axis] < -1.0 || origin[axis] > 1.0) return false;\n\
                } else {\n\
                    float a = (-1.0 - origin[axis]) / direction[axis];\n\
                    float b = (1.0 - origin[axis]) / direction[axis];\n\
                    near_t = max(near_t, min(a, b));\n\
                    far_t = min(far_t, max(a, b));\n\
                }\n\
            }\n\
            return far_t >= max(near_t, 0.0) && far_t > fragment_t + 1.0e-5;\n\
        }\n\
        void main() {\n\
            if (v_aperture_enabled > 0.5) {\n\
                vec3 ray_origin = u_perspective != 0 ? v_aperture_camera : v_aperture_position;\n\
                vec3 ray_direction = u_perspective != 0 ? v_aperture_position - v_aperture_camera : v_aperture_forward;\n\
                float fragment_t = u_perspective != 0 ? 1.0 : 0.0;\n\
                if (aperture_behind_fragment(ray_origin, ray_direction, fragment_t)) discard;\n\
            }\n\
            out_color = v_color;\n\
            if (u_perspective != 0) {\n\
                gl_FragDepth = clamp(v_depth, 0.0, 1.0);\n\
            } else {\n\
                gl_FragDepth = clamp(v_depth, 0.0, 1.0);\n\
            }\n\
        }";
    unsafe {
        let vertex = compile_shader(&gl, glow::VERTEX_SHADER, VERTEX_SHADER)?;
        let fragment = compile_shader(&gl, glow::FRAGMENT_SHADER, FRAGMENT_SHADER)?;
        let program = gl.create_program().map_err(|error| error.to_string())?;
        gl.attach_shader(program, vertex);
        gl.attach_shader(program, fragment);
        gl.bind_attrib_location(program, 0, "a_clip");
        gl.bind_attrib_location(program, 1, "a_color");
        gl.bind_attrib_location(program, 2, "a_depth");
        gl.bind_attrib_location(program, 3, "a_aperture_position");
        gl.bind_attrib_location(program, 4, "a_aperture_camera");
        gl.bind_attrib_location(program, 5, "a_aperture_forward");
        gl.bind_attrib_location(program, 6, "a_aperture_enabled");
        gl.link_program(program);
        gl.delete_shader(vertex);
        gl.delete_shader(fragment);
        if !gl.get_program_link_status(program) {
            let error = gl.get_program_info_log(program);
            gl.delete_program(program);
            return Err(error);
        }
        let vertex_array = gl
            .create_vertex_array()
            .map_err(|error| error.to_string())?;
        let buffer = gl.create_buffer().map_err(|error| error.to_string())?;
        gl.bind_vertex_array(Some(vertex_array));
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(buffer));
        let stride = 19 * std::mem::size_of::<f32>() as i32;
        gl.enable_vertex_attrib_array(0);
        gl.vertex_attrib_pointer_f32(0, 4, glow::FLOAT, false, stride, 0);
        gl.enable_vertex_attrib_array(1);
        gl.vertex_attrib_pointer_f32(1, 4, glow::FLOAT, false, stride, 4 * 4);
        gl.enable_vertex_attrib_array(2);
        gl.vertex_attrib_pointer_f32(2, 1, glow::FLOAT, false, stride, 8 * 4);
        gl.enable_vertex_attrib_array(3);
        gl.vertex_attrib_pointer_f32(3, 3, glow::FLOAT, false, stride, 9 * 4);
        gl.enable_vertex_attrib_array(4);
        gl.vertex_attrib_pointer_f32(4, 3, glow::FLOAT, false, stride, 12 * 4);
        gl.enable_vertex_attrib_array(5);
        gl.vertex_attrib_pointer_f32(5, 3, glow::FLOAT, false, stride, 15 * 4);
        gl.enable_vertex_attrib_array(6);
        gl.vertex_attrib_pointer_f32(6, 1, glow::FLOAT, false, stride, 18 * 4);
        gl.bind_vertex_array(None);
        Ok(GlObjects {
            gl,
            program,
            vertex_array,
            buffer,
        })
    }
}

unsafe fn compile_shader(
    gl: &glow::Context,
    kind: u32,
    source: &str,
) -> Result<glow::Shader, String> {
    let shader = gl.create_shader(kind).map_err(|error| error.to_string())?;
    gl.shader_source(shader, source);
    gl.compile_shader(shader);
    if !gl.get_shader_compile_status(shader) {
        let error = gl.get_shader_info_log(shader);
        gl.delete_shader(shader);
        return Err(error);
    }
    Ok(shader)
}
