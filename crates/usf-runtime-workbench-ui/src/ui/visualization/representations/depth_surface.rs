//! One depth-tested GPU pass shared by all spatial surface layers in a viewport.
use crate::ui::viewport::{self, ViewMode, ViewState};
use eframe::{egui, egui_glow as egui_gl, glow};
use egui::{Color32, Painter, Rect, Shape};
use glow::HasContext as _;
use std::sync::{Arc, Mutex};

#[derive(Default)]
pub(crate) struct SurfaceBatch {
    triangles: Vec<SurfaceTriangle>,
    edges: Vec<SurfaceEdge>,
    labels: Vec<SurfaceLabel>,
}

pub(super) struct SurfaceTriangle {
    pub points: [[f64; 3]; 3],
    pub colors: [Color32; 3],
}

pub(super) struct SurfaceEdge {
    pub start: [f64; 3],
    pub end: [f64; 3],
    pub color: Color32,
    pub width: f32,
}

pub(super) struct SurfaceLabel {
    pub position: [f64; 3],
    pub text: String,
}

impl SurfaceBatch {
    pub fn triangle(&mut self, points: [[f64; 3]; 3], colors: [Color32; 3]) {
        self.triangles.push(SurfaceTriangle { points, colors });
    }

    pub fn edge(&mut self, start: [f64; 3], end: [f64; 3], color: Color32, width: f32) {
        self.edges.push(SurfaceEdge {
            start,
            end,
            color,
            width,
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
}

/// Adds all collected surface triangles and feature edges as one GPU callback.
/// A shared pass makes depth values comparable across different meshes/layers.
pub(super) fn paint(painter: &Painter, rect: Rect, view: &ViewState, batch: SurfaceBatch) {
    if batch.is_empty() {
        return;
    }
    let perspective = view.mode == ViewMode::Perspective;
    let depths = batch
        .triangles
        .iter()
        .flat_map(|triangle| triangle.points)
        .chain(batch.edges.iter().flat_map(|edge| [edge.start, edge.end]))
        .map(|point| view_depth(point, view))
        .filter(|depth| depth.is_finite() && (!perspective || *depth > 0.0))
        .collect::<Vec<_>>();
    let closest = depths
        .iter()
        .copied()
        .filter(|depth| *depth > 0.0)
        .fold(f64::INFINITY, f64::min);
    let near = if closest.is_finite() {
        (closest * 0.5).max(1.0e-3)
    } else {
        0.1
    };
    let far = depths
        .iter()
        .copied()
        .fold(near + 1.0, f64::max)
        .mul_add(1.01, 0.0)
        .max(near + 1.0);
    let max_depth = far.max(1.0);
    let ortho_min = depths.iter().copied().fold(f64::INFINITY, f64::min);
    let ortho_max = depths.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let ortho_span = (ortho_max - ortho_min).max(f64::EPSILON);

    let mut vertices = Vec::with_capacity(batch.triangles.len() * 3 + batch.edges.len() * 2);
    for triangle in &batch.triangles {
        let mut triangle_vertices = Vec::with_capacity(3);
        for (point, color) in triangle.points.into_iter().zip(triangle.colors) {
            if let Some(clip) = world_to_clip(point, view, rect, near, far) {
                triangle_vertices.push(Vertex {
                    clip,
                    color: rgba(color),
                    depth: if perspective {
                        view_depth(point, view).max(0.0) as f32
                    } else {
                        ((ortho_max - view_depth(point, view)) / ortho_span) as f32
                    },
                });
            }
        }
        if triangle_vertices.len() == 3 {
            vertices.extend(triangle_vertices);
        }
    }
    let triangle_vertex_count = vertices.len();
    let mut ordinary_lines = Vec::new();
    let mut selected_lines = Vec::new();
    for edge in &batch.edges {
        let Some(start) = world_to_clip(edge.start, view, rect, near, far) else {
            continue;
        };
        let Some(end) = world_to_clip(edge.end, view, rect, near, far) else {
            continue;
        };
        let edge_depth = |point| {
            if perspective {
                view_depth(point, view).max(0.0) as f32
            } else {
                ((ortho_max - view_depth(point, view)) / ortho_span) as f32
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
        });
        line.push(Vertex {
            clip: end,
            color: rgba(edge.color),
            depth: edge_depth(edge.end),
        });
    }
    let line_vertex_start = triangle_vertex_count as i32;
    let line_vertex_count = ordinary_lines.len() as i32;
    let selected_line_start = line_vertex_start + line_vertex_count;
    let selected_line_count = selected_lines.len() as i32;
    vertices.extend(ordinary_lines);
    vertices.extend(selected_lines);
    let mut packed = Vec::<f32>::with_capacity(vertices.len() * 9);
    for vertex in vertices {
        packed.extend_from_slice(&vertex.clip);
        packed.extend_from_slice(&vertex.color);
        packed.push(vertex.depth);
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
                    max_depth as f32,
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

fn view_depth(point: [f64; 3], view: &ViewState) -> f64 {
    match view.mode {
        ViewMode::Perspective => {
            let forward = viewport::camera_basis(view).2;
            (0..3)
                .map(|axis| (point[axis] - view.position[axis]) * forward[axis])
                .sum()
        }
        ViewMode::Xy => point[2],
        ViewMode::Xz => point[1],
        ViewMode::Yz => point[0],
    }
}

fn world_to_clip(
    point: [f64; 3],
    view: &ViewState,
    rect: Rect,
    near: f64,
    far: f64,
) -> Option<[f32; 4]> {
    if !point.iter().all(|coordinate| coordinate.is_finite())
        || rect.width() <= 0.0
        || rect.height() <= 0.0
    {
        return None;
    }
    match view.mode {
        ViewMode::Perspective => {
            let relative: [f64; 3] = std::array::from_fn(|axis| point[axis] - view.position[axis]);
            let (right, up, forward) = viewport::camera_basis(view);
            let dot = |axis: [f64; 3]| {
                (0..3)
                    .map(|index| relative[index] * axis[index])
                    .sum::<f64>()
            };
            let depth = dot(forward);
            let tangent = (viewport::vertical_fov_radians(view) * 0.5).tan();
            let aspect = rect.width() as f64 / rect.height() as f64;
            if !depth.is_finite() || !tangent.is_finite() || tangent <= 0.0 || aspect <= 0.0 {
                return None;
            }
            let z_scale = (far + near) / (far - near);
            let z_offset = (2.0 * far * near) / (far - near);
            Some([
                (dot(right) / (tangent * aspect)) as f32,
                (dot(up) / tangent) as f32,
                (depth * z_scale - z_offset) as f32,
                depth as f32,
            ])
        }
        mode => {
            let relative = std::array::from_fn::<_, 3, _>(|axis| point[axis] - view.position[axis]);
            let (x, y) = match mode {
                ViewMode::Xy => (relative[0], relative[1]),
                ViewMode::Xz => (relative[0], relative[2]),
                ViewMode::Yz => (relative[1], relative[2]),
                ViewMode::Perspective => unreachable!(),
            };
            let range = view.range.abs().max(1.0e-3);
            let aspect = rect.width() as f64 / rect.height() as f64;
            Some([(x / (range * aspect)) as f32, (y / range) as f32, 0.0, 1.0])
        }
    }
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
        max_depth: f32,
    ) {
        if self.objects.is_none() {
            self.objects = create_objects(gl.clone()).ok();
        }
        let Some(objects) = self.objects.as_ref() else {
            return;
        };
        let bytes = vertices
            .iter()
            .flat_map(|value| value.to_ne_bytes())
            .collect::<Vec<_>>();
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
            if let Some(location) = objects
                .gl
                .get_uniform_location(objects.program, "u_log_far")
            {
                objects
                    .gl
                    .uniform_1_f32(Some(&location), (1.0 + max_depth.max(1.0)).log2());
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
        uniform int u_perspective;\n\
        out vec4 v_color;\n\
        out float v_depth;\n\
        void main() { gl_Position = a_clip; v_color = a_color; v_depth = a_depth; }";
    const FRAGMENT_SHADER: &str = "#version 150\n\
        in vec4 v_color;\n\
        in float v_depth;\n\
        uniform int u_perspective;\n\
        uniform float u_log_far;\n\
        out vec4 out_color;\n\
        void main() {\n\
            out_color = v_color;\n\
            if (u_perspective != 0) {\n\
                gl_FragDepth = clamp(log2(1.0 + max(v_depth, 0.0)) / max(u_log_far, 1.0e-6), 0.0, 1.0);\n\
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
        let stride = 9 * std::mem::size_of::<f32>() as i32;
        gl.enable_vertex_attrib_array(0);
        gl.vertex_attrib_pointer_f32(0, 4, glow::FLOAT, false, stride, 0);
        gl.enable_vertex_attrib_array(1);
        gl.vertex_attrib_pointer_f32(1, 4, glow::FLOAT, false, stride, 4 * 4);
        gl.enable_vertex_attrib_array(2);
        gl.vertex_attrib_pointer_f32(2, 1, glow::FLOAT, false, stride, 8 * 4);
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
