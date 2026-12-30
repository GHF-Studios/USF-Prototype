use super::prepare::{DepthEncoding, PreparedGroup};
use eframe::{egui, glow};
use egui::Painter;
use glow::HasContext as _;
use std::sync::{Arc, Mutex};

pub(super) fn renderer_for(painter: &Painter) -> Arc<Mutex<GlRenderer>> {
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

#[derive(Default)]
pub(super) struct GlRenderer {
    objects: Option<GlObjects>,
}

pub(super) fn pack_group(
    group: PreparedGroup,
    packed: &mut Vec<f32>,
    background: [f32; 4],
) -> PackedGroup {
    let vertices_start = (packed.len() / 9) as i32;
    packed.extend_from_slice(&group.vertices);

    let aperture_start = (packed.len() / 9) as i32;
    let aperture_count = (group.aperture.len() / 9) as i32;
    packed.extend_from_slice(&group.aperture);

    let aperture_fill_start = (packed.len() / 9) as i32;
    for vertex in group.aperture.chunks_exact(9) {
        packed.extend_from_slice(&vertex[..4]);
        packed.extend_from_slice(&background);
        packed.push(1.0);
    }

    let aperture_far_start = (packed.len() / 9) as i32;
    for vertex in group.aperture.chunks_exact(9) {
        packed.extend_from_slice(&vertex[..8]);
        packed.push(1.0);
    }

    let children = group
        .children
        .into_iter()
        .map(|child| pack_group(child, packed, background))
        .collect();
    PackedGroup {
        vertices_start,
        triangle_count: group.triangle_count,
        line_start: group.line_start,
        line_count: group.line_count,
        selected_line_start: group.selected_line_start,
        selected_line_count: group.selected_line_count,
        depth: group.depth,
        aperture_start,
        aperture_count,
        aperture_fill_start,
        aperture_far_start,
        children,
    }
}

pub(super) struct PackedGroup {
    vertices_start: i32,
    triangle_count: i32,
    line_start: i32,
    line_count: i32,
    selected_line_start: i32,
    selected_line_count: i32,
    depth: DepthEncoding,
    aperture_start: i32,
    aperture_count: i32,
    aperture_fill_start: i32,
    aperture_far_start: i32,
    children: Vec<PackedGroup>,
}

struct GlObjects {
    gl: Arc<glow::Context>,
    program: glow::Program,
    vertex_array: glow::VertexArray,
    buffer: glow::Buffer,
    buffer_capacity: std::cell::Cell<usize>,
    perspective_uniform: Option<glow::UniformLocation>,
    log_depth_scale_uniform: Option<glow::UniformLocation>,
    log_far_depth_uniform: Option<glow::UniformLocation>,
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
    pub(super) fn paint(
        &mut self,
        gl: &Arc<glow::Context>,
        info: egui::PaintCallbackInfo,
        groups: &[PackedGroup],
        vertices: &[f32],
    ) {
        if self.objects.is_none() {
            self.objects = create_objects(gl.clone()).ok();
        }
        let Some(objects) = self.objects.as_ref() else {
            return;
        };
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

        upload_vertices(objects, vertices);
        unsafe {
            objects.gl.enable(glow::SCISSOR_TEST);
            objects.gl.scissor(left, bottom, right - left, top - bottom);
            objects.gl.enable(glow::STENCIL_TEST);
            objects.gl.stencil_mask(0xff);
            objects.gl.clear_stencil(0);
            objects.gl.clear(glow::STENCIL_BUFFER_BIT);
            objects.gl.depth_mask(true);
            objects.gl.clear_depth_f32(1.0);
            objects.gl.clear(glow::DEPTH_BUFFER_BIT);
            objects.gl.enable(glow::DEPTH_TEST);
            objects.gl.disable(glow::CULL_FACE);
            objects.gl.bind_vertex_array(Some(objects.vertex_array));
            objects.gl.use_program(Some(objects.program));
            for group in groups {
                // Root groups without a relation live in independent charts;
                // their depth values cannot be compared with the prior root.
                objects.gl.depth_mask(true);
                objects.gl.clear_depth_f32(1.0);
                objects.gl.clear(glow::DEPTH_BUFFER_BIT);
                draw_group(objects, group, 0);
            }
            objects.gl.disable(glow::STENCIL_TEST);
            objects.gl.disable(glow::DEPTH_TEST);
            objects.gl.disable(glow::SCISSOR_TEST);
            objects.gl.enable(glow::BLEND);
            objects
                .gl
                .blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
            objects.gl.depth_func(glow::LESS);
            objects.gl.stencil_mask(0xff);
            objects.gl.color_mask(true, true, true, true);
            objects.gl.depth_mask(true);
            objects.gl.use_program(None);
            objects.gl.bind_vertex_array(None);
        }
    }
}

fn set_depth_encoding(objects: &GlObjects, depth: &DepthEncoding) {
    unsafe {
        objects.gl.uniform_1_i32(
            objects.perspective_uniform.as_ref(),
            i32::from(depth.perspective),
        );
        objects.gl.uniform_1_f32(
            objects.log_depth_scale_uniform.as_ref(),
            depth.log_depth_scale,
        );
        objects
            .gl
            .uniform_1_f32(objects.log_far_depth_uniform.as_ref(), depth.log_far_depth);
    }
}

fn draw_group(objects: &GlObjects, group: &PackedGroup, stencil_ref: u8) {
    let gl = &objects.gl;
    unsafe {
        gl.stencil_func(glow::EQUAL, i32::from(stencil_ref), 0xff);
        gl.stencil_op(glow::KEEP, glow::KEEP, glow::KEEP);
        draw_geometry(objects, group);
        if stencil_ref >= 254 {
            return;
        }
        let child_ref = stencil_ref + 1;
        for child in &group.children {
            if child.aperture_count == 0 {
                continue;
            }
            gl.enable(glow::DEPTH_TEST);
            gl.depth_mask(false);
            gl.depth_func(glow::LEQUAL);
            gl.color_mask(false, false, false, false);
            gl.stencil_mask(0xff);
            gl.stencil_func(glow::EQUAL, i32::from(stencil_ref), 0xff);
            gl.stencil_op(glow::KEEP, glow::KEEP, glow::INCR);
            set_depth_encoding(objects, &group.depth);
            gl.draw_arrays(glow::TRIANGLES, child.aperture_start, child.aperture_count);

            gl.color_mask(true, true, true, true);
            gl.stencil_func(glow::EQUAL, i32::from(child_ref), 0xff);
            gl.stencil_op(glow::KEEP, glow::KEEP, glow::KEEP);
            gl.disable(glow::BLEND);
            gl.depth_mask(true);
            gl.depth_func(glow::ALWAYS);
            gl.uniform_1_i32(objects.perspective_uniform.as_ref(), 0);
            gl.draw_arrays(
                glow::TRIANGLES,
                child.aperture_fill_start,
                child.aperture_count,
            );
            gl.enable(glow::DEPTH_TEST);
            draw_group(objects, child, child_ref);
            restore_parent_depth(objects, group, child, child_ref);

            // Stencil IDs are depth-scoped, so siblings can share the next
            // value. Restore this aperture to its parent after its subtree is
            // finished; color remains composited while stencil state is freed.
            gl.disable(glow::DEPTH_TEST);
            gl.depth_mask(false);
            gl.color_mask(false, false, false, false);
            gl.stencil_mask(0xff);
            gl.stencil_func(glow::ALWAYS, i32::from(stencil_ref), 0xff);
            gl.stencil_op(glow::REPLACE, glow::REPLACE, glow::REPLACE);
            gl.draw_arrays(glow::TRIANGLES, child.aperture_start, child.aperture_count);
            gl.stencil_op(glow::KEEP, glow::KEEP, glow::KEEP);
            gl.color_mask(true, true, true, true);
        }
    }
}

fn restore_parent_depth(
    objects: &GlObjects,
    parent: &PackedGroup,
    child: &PackedGroup,
    child_ref: u8,
) {
    let gl = &objects.gl;
    if child.aperture_count == 0 {
        return;
    }
    unsafe {
        gl.enable(glow::DEPTH_TEST);
        gl.disable(glow::BLEND);
        gl.color_mask(false, false, false, false);
        gl.depth_mask(true);
        gl.depth_func(glow::ALWAYS);
        gl.stencil_func(glow::EQUAL, i32::from(child_ref), 0xff);
        gl.stencil_op(glow::KEEP, glow::KEEP, glow::KEEP);

        // Reset just this aperture's depth to far, then replay parent faces.
        // The stencil confines both draws to the aperture, so unrelated parent
        // pixels and neighboring sibling charts keep their own depth values.
        gl.uniform_1_i32(objects.perspective_uniform.as_ref(), 0);
        gl.draw_arrays(
            glow::TRIANGLES,
            child.aperture_far_start,
            child.aperture_count,
        );

        // A synthesized ancestor may have aperture children but no mesh of its
        // own. Its depth must still be removed before the next sibling chart
        // uses the shared depth attachment; only the parent replay is optional.
        if parent.triangle_count > 0 {
            set_depth_encoding(objects, &parent.depth);
            gl.depth_func(glow::LESS);
            gl.draw_arrays(
                glow::TRIANGLES,
                parent.vertices_start,
                parent.triangle_count,
            );
        }
        gl.color_mask(true, true, true, true);
        gl.enable(glow::BLEND);
        gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
        gl.depth_mask(false);
        gl.depth_func(glow::LEQUAL);
    }
}

fn draw_geometry(objects: &GlObjects, group: &PackedGroup) {
    let gl = &objects.gl;
    unsafe {
        if group.triangle_count == 0 && group.line_count == 0 && group.selected_line_count == 0 {
            return;
        }
        set_depth_encoding(objects, &group.depth);
        if group.triangle_count > 0 {
            gl.disable(glow::BLEND);
            gl.color_mask(false, false, false, false);
            gl.depth_mask(true);
            gl.depth_func(glow::LESS);
            gl.draw_arrays(glow::TRIANGLES, group.vertices_start, group.triangle_count);
            gl.color_mask(true, true, true, true);
            gl.enable(glow::BLEND);
            gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
            gl.depth_mask(false);
            gl.depth_func(glow::EQUAL);
            gl.draw_arrays(glow::TRIANGLES, group.vertices_start, group.triangle_count);
        }
        gl.enable(glow::BLEND);
        gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
        gl.depth_mask(false);
        gl.depth_func(glow::LEQUAL);
        if group.line_count > 0 {
            gl.line_width(1.0);
            gl.draw_arrays(
                glow::LINES,
                group.vertices_start + group.line_start,
                group.line_count,
            );
        }
        if group.selected_line_count > 0 {
            gl.line_width(2.0);
            gl.draw_arrays(
                glow::LINES,
                group.vertices_start + group.selected_line_start,
                group.selected_line_count,
            );
        }
    }
}

fn upload_vertices(objects: &GlObjects, vertices: &[f32]) {
    let bytes = bytemuck::cast_slice(vertices);
    unsafe {
        objects
            .gl
            .bind_buffer(glow::ARRAY_BUFFER, Some(objects.buffer));
        if bytes.len() > objects.buffer_capacity.get() {
            let capacity = bytes.len().next_power_of_two().max(4096);
            objects
                .gl
                .buffer_data_size(glow::ARRAY_BUFFER, capacity as i32, glow::DYNAMIC_DRAW);
            objects.buffer_capacity.set(capacity);
        }
        objects
            .gl
            .buffer_sub_data_u8_slice(glow::ARRAY_BUFFER, 0, bytes);
    }
}

fn create_objects(gl: Arc<glow::Context>) -> Result<GlObjects, String> {
    const VERTEX_SHADER: &str = "#version 150\n\
        in vec4 a_clip;\n\
        in vec4 a_color;\n\
        in float a_depth;\n\
        out vec4 v_color;\n\
        out float v_depth;\n\
        void main() { gl_Position = a_clip; v_color = a_color; v_depth = a_depth; }";
    const FRAGMENT_SHADER: &str = "#version 150\n\
        in vec4 v_color;\n\
        in float v_depth;\n\
        uniform int u_perspective;\n\
        uniform float u_log_depth_scale;\n\
        uniform float u_log_far;\n\
        out vec4 out_color;\n\
        void main() {\n\
            out_color = v_color;\n\
            if (u_perspective != 0) {\n\
                float depth_log = log2(max(v_depth, 1.0e-38)) + u_log_depth_scale;\n\
                float log_one_plus_depth = depth_log >= 0.0\n\
                    ? depth_log + log2(1.0 + exp2(-depth_log))\n\
                    : log2(1.0 + exp2(depth_log));\n\
                gl_FragDepth = clamp(log_one_plus_depth / max(u_log_far, 1.0e-6), 0.0, 1.0);\n\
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
        gl.buffer_data_size(glow::ARRAY_BUFFER, 4096, glow::DYNAMIC_DRAW);
        let stride = 9 * std::mem::size_of::<f32>() as i32;
        gl.enable_vertex_attrib_array(0);
        gl.vertex_attrib_pointer_f32(0, 4, glow::FLOAT, false, stride, 0);
        gl.enable_vertex_attrib_array(1);
        gl.vertex_attrib_pointer_f32(1, 4, glow::FLOAT, false, stride, 4 * 4);
        gl.enable_vertex_attrib_array(2);
        gl.vertex_attrib_pointer_f32(2, 1, glow::FLOAT, false, stride, 8 * 4);
        gl.bind_vertex_array(None);
        let perspective_uniform = gl.get_uniform_location(program, "u_perspective");
        let log_depth_scale_uniform = gl.get_uniform_location(program, "u_log_depth_scale");
        let log_far_depth_uniform = gl.get_uniform_location(program, "u_log_far");
        Ok(GlObjects {
            gl,
            program,
            vertex_array,
            buffer,
            buffer_capacity: std::cell::Cell::new(4096),
            perspective_uniform,
            log_depth_scale_uniform,
            log_far_depth_uniform,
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
