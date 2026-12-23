//! OpenGL 3D viewport drawn inside egui through an `egui_glow` paint callback.
//!
//! One shader draws shaded triangles, wireframe lines and the ground grid, all
//! from the same interleaved vertex format `(position, normal, color)`. The
//! camera is a small Z-up orbit rig; the depth buffer is cleared inside the
//! callback rectangle so overlays stay on top.

use std::sync::Arc;

use egui::mutex::Mutex;
use egui::{Color32, CursorIcon, Pos2, Rect, Response, Sense, Ui, Vec2};
use egui_glow::glow::{self, HasContext};
use glow::{Buffer, Program, UniformLocation, VertexArray};
use scadcraft_core::RenderOutput;

use crate::theme;

const FOV_Y: f32 = 0.70; // ~40 degrees
const VERTEX_FLOATS: usize = 10; // pos3 + normal3 + color4

type M4 = [f32; 16];

#[derive(Clone, Copy)]
struct PaintParams {
    mvp: M4,
    wireframe: bool,
    show_grid: bool,
}

struct PendingUpload {
    version: u64,
    triangles: Vec<f32>,
    wires: Vec<f32>,
    grid: Vec<f32>,
}

struct Uniforms {
    mvp: Option<UniformLocation>,
    unlit: Option<UniformLocation>,
    light: Option<UniformLocation>,
}

struct GlState {
    program: Option<Program>,
    uniforms: Option<Uniforms>,
    mesh_vao: Option<VertexArray>,
    mesh_vbo: Option<Buffer>,
    mesh_count: i32,
    wire_vao: Option<VertexArray>,
    wire_vbo: Option<Buffer>,
    wire_count: i32,
    grid_vao: Option<VertexArray>,
    grid_vbo: Option<Buffer>,
    grid_count: i32,
    uploaded_version: u64,
    pending: Option<PendingUpload>,
    error: Option<String>,
}

impl Default for GlState {
    fn default() -> Self {
        Self {
            program: None,
            uniforms: None,
            mesh_vao: None,
            mesh_vbo: None,
            mesh_count: 0,
            wire_vao: None,
            wire_vbo: None,
            wire_count: 0,
            grid_vao: None,
            grid_vbo: None,
            grid_count: 0,
            uploaded_version: 0,
            pending: None,
            error: None,
        }
    }
}

fn shader_version() -> &'static str {
    if cfg!(target_arch = "wasm32") {
        "#version 300 es\nprecision highp float;\n"
    } else {
        "#version 330 core\n"
    }
}

const VERTEX_SHADER: &str = r#"
layout(location = 0) in vec3 a_pos;
layout(location = 1) in vec3 a_normal;
layout(location = 2) in vec4 a_color;
uniform mat4 u_mvp;
out vec3 v_normal;
out vec4 v_color;
void main() {
    gl_Position = u_mvp * vec4(a_pos, 1.0);
    v_normal = a_normal;
    v_color = a_color;
}
"#;

const FRAGMENT_SHADER: &str = r#"
in vec3 v_normal;
in vec4 v_color;
uniform float u_unlit;
uniform vec3 u_light;
out vec4 out_color;
void main() {
    vec3 n = normalize(v_normal);
    float ndl = abs(dot(n, normalize(u_light)));
    float shade = mix(0.40 + 0.60 * ndl, 1.0, u_unlit);
    out_color = vec4(v_color.rgb * shade, v_color.a);
}
"#;

impl GlState {
    fn init(&mut self, gl: &glow::Context) -> Result<(), String> {
        unsafe {
            let program = gl
                .create_program()
                .map_err(|e| format!("create_program: {e}"))?;
            let prefix = shader_version();
            let mut shaders = Vec::new();
            for (kind, source) in [
                (glow::VERTEX_SHADER, VERTEX_SHADER),
                (glow::FRAGMENT_SHADER, FRAGMENT_SHADER),
            ] {
                let shader = gl
                    .create_shader(kind)
                    .map_err(|e| format!("create_shader: {e}"))?;
                gl.shader_source(shader, &format!("{prefix}{source}"));
                gl.compile_shader(shader);
                if !gl.get_shader_compile_status(shader) {
                    let log = gl.get_shader_info_log(shader);
                    gl.delete_shader(shader);
                    gl.delete_program(program);
                    return Err(format!("shader compile failed: {log}"));
                }
                gl.attach_shader(program, shader);
                shaders.push(shader);
            }
            gl.link_program(program);
            let linked = gl.get_program_link_status(program);
            if !linked {
                let log = gl.get_program_info_log(program);
                for s in shaders {
                    gl.detach_shader(program, s);
                    gl.delete_shader(s);
                }
                gl.delete_program(program);
                return Err(format!("shader link failed: {log}"));
            }
            for s in shaders {
                gl.detach_shader(program, s);
                gl.delete_shader(s);
            }
            self.uniforms = Some(Uniforms {
                mvp: gl.get_uniform_location(program, "u_mvp"),
                unlit: gl.get_uniform_location(program, "u_unlit"),
                light: gl.get_uniform_location(program, "u_light"),
            });
            self.program = Some(program);
            Ok(())
        }
    }

    fn upload_one(
        gl: &glow::Context,
        vao: &mut Option<VertexArray>,
        vbo: &mut Option<Buffer>,
        data: &[f32],
    ) -> Result<i32, String> {
        if data.is_empty() {
            return Ok(0);
        }
        unsafe {
            let vao_id = match *vao {
                Some(v) => v,
                None => {
                    let v = gl
                        .create_vertex_array()
                        .map_err(|e| format!("create_vertex_array: {e}"))?;
                    *vao = Some(v);
                    v
                }
            };
            let vbo_id = match *vbo {
                Some(v) => v,
                None => {
                    let v = gl
                        .create_buffer()
                        .map_err(|e| format!("create_buffer: {e}"))?;
                    *vbo = Some(v);
                    v
                }
            };
            gl.bind_vertex_array(Some(vao_id));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo_id));
            let bytes = std::slice::from_raw_parts(data.as_ptr() as *const u8, data.len() * 4);
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes, glow::STATIC_DRAW);
            let stride = (VERTEX_FLOATS * 4) as i32;
            gl.enable_vertex_attrib_array(0);
            gl.vertex_attrib_pointer_f32(0, 3, glow::FLOAT, false, stride, 0);
            gl.enable_vertex_attrib_array(1);
            gl.vertex_attrib_pointer_f32(1, 3, glow::FLOAT, false, stride, 12);
            gl.enable_vertex_attrib_array(2);
            gl.vertex_attrib_pointer_f32(2, 4, glow::FLOAT, false, stride, 24);
            gl.bind_vertex_array(None);
            gl.bind_buffer(glow::ARRAY_BUFFER, None);
            Ok((data.len() / VERTEX_FLOATS) as i32)
        }
    }

    fn upload_pending(&mut self, gl: &glow::Context) {
        let Some(pending) = self.pending.take() else {
            return;
        };
        if pending.version == self.uploaded_version {
            return;
        }
        match Self::upload_one(
            gl,
            &mut self.mesh_vao,
            &mut self.mesh_vbo,
            &pending.triangles,
        ) {
            Ok(count) => self.mesh_count = count,
            Err(e) => {
                self.error = Some(e);
                return;
            }
        }
        match Self::upload_one(gl, &mut self.wire_vao, &mut self.wire_vbo, &pending.wires) {
            Ok(count) => self.wire_count = count,
            Err(e) => {
                self.error = Some(e);
                return;
            }
        }
        match Self::upload_one(gl, &mut self.grid_vao, &mut self.grid_vbo, &pending.grid) {
            Ok(count) => self.grid_count = count,
            Err(e) => {
                self.error = Some(e);
                return;
            }
        }
        self.uploaded_version = pending.version;
    }

    fn draw_mesh(&self, gl: &glow::Context, params: PaintParams) {
        let (Some(program), Some(u)) = (self.program, self.uniforms.as_ref()) else {
            return;
        };
        unsafe {
            gl.use_program(Some(program));
            gl.uniform_matrix_4_f32_slice(u.mvp.as_ref(), false, &params.mvp);
            gl.uniform_3_f32(u.light.as_ref(), 0.42, 0.58, 0.70);
            gl.disable(glow::CULL_FACE);
            gl.enable(glow::DEPTH_TEST);
            gl.depth_func(glow::LEQUAL);
            gl.depth_mask(true);
            gl.clear_depth_f32(1.0);
            gl.clear(glow::DEPTH_BUFFER_BIT);
            gl.enable(glow::BLEND);
            gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);

            if params.show_grid
                && self.grid_count > 0
                && let Some(vao) = self.grid_vao
            {
                gl.uniform_1_f32(u.unlit.as_ref(), 1.0);
                gl.bind_vertex_array(Some(vao));
                gl.draw_arrays(glow::LINES, 0, self.grid_count);
            }
            if self.mesh_count > 0
                && let Some(vao) = self.mesh_vao
            {
                gl.uniform_1_f32(u.unlit.as_ref(), 0.0);
                gl.bind_vertex_array(Some(vao));
                gl.draw_arrays(glow::TRIANGLES, 0, self.mesh_count);
            }
            if params.wireframe
                && self.wire_count > 0
                && let Some(vao) = self.wire_vao
            {
                // Hidden-line removal: depth-tested against the solid, no depth writes.
                gl.uniform_1_f32(u.unlit.as_ref(), 1.0);
                gl.depth_mask(false);
                gl.bind_vertex_array(Some(vao));
                gl.draw_arrays(glow::LINES, 0, self.wire_count);
                gl.depth_mask(true);
            }

            gl.bind_vertex_array(None);
            gl.use_program(None);
            gl.disable(glow::DEPTH_TEST);
            gl.disable(glow::BLEND);
        }
    }

    fn destroy(&mut self, gl: &glow::Context) {
        unsafe {
            for vao in [
                self.mesh_vao.take(),
                self.wire_vao.take(),
                self.grid_vao.take(),
            ]
            .into_iter()
            .flatten()
            {
                gl.delete_vertex_array(vao);
            }
            for vbo in [
                self.mesh_vbo.take(),
                self.wire_vbo.take(),
                self.grid_vbo.take(),
            ]
            .into_iter()
            .flatten()
            {
                gl.delete_buffer(vbo);
            }
            if let Some(program) = self.program.take() {
                gl.delete_program(program);
            }
        }
        self.uniforms = None;
        self.mesh_count = 0;
        self.wire_count = 0;
        self.grid_count = 0;
    }
}

/// An orbit camera and its GPU resources. The camera state is plain data so it
/// can be copied into each frame's paint callback.
pub struct Viewer3D {
    state: Arc<Mutex<GlState>>,
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
    pub target: [f32; 3],
    pub radius: f32,
    pub wireframe: bool,
    pub show_grid: bool,
    next_version: u64,
    pub is_2d: bool,
}

impl Default for Viewer3D {
    fn default() -> Self {
        Self::new()
    }
}

impl Viewer3D {
    pub fn new() -> Self {
        Self {
            state: Arc::new(Mutex::new(GlState::default())),
            yaw: 0.72,
            pitch: 0.52,
            distance: 100.0,
            target: [0.0; 3],
            radius: 30.0,
            wireframe: false,
            show_grid: true,
            next_version: 1,
            is_2d: false,
        }
    }

    pub fn clear(&mut self) {
        self.next_version += 1;
        let mut st = self.state.lock();
        st.pending = Some(PendingUpload {
            version: self.next_version,
            triangles: Vec::new(),
            wires: Vec::new(),
            grid: Vec::new(),
        });
    }

    /// Upload a newly rendered model and frame it.
    pub fn set_output(&mut self, out: &RenderOutput) {
        let (triangles, wires, grid, center, radius) = build_upload(out);
        self.is_2d = out.is_2d;
        self.target = center;
        self.radius = radius.max(0.5);
        self.next_version += 1;
        self.state.lock().pending = Some(PendingUpload {
            version: self.next_version,
            triangles,
            wires,
            grid,
        });
        self.fit();
    }

    /// Frame the model with a pleasant three-quarter view.
    pub fn fit(&mut self) {
        let r = self.radius.max(0.5);
        self.yaw = 0.72;
        self.pitch = if self.is_2d { 0.85 } else { 0.52 };
        self.distance = (r / (FOV_Y * 0.5).sin()) * 1.12;
    }

    pub fn eye(&self) -> [f32; 3] {
        let cp = self.pitch.cos();
        let dir = [cp * self.yaw.cos(), cp * self.yaw.sin(), self.pitch.sin()];
        [
            self.target[0] + dir[0] * self.distance,
            self.target[1] + dir[1] * self.distance,
            self.target[2] + dir[2] * self.distance,
        ]
    }

    fn mvp(&self, aspect: f32) -> M4 {
        let eye = self.eye();
        let view = look_at(eye, self.target, [0.0, 0.0, 1.0]);
        let near = (self.distance * 0.02).max(0.01);
        let far = self.distance * 12.0 + self.radius * 12.0 + 200.0;
        let proj = perspective(FOV_Y, aspect.max(0.01), near, far);
        mul4(&proj, &view)
    }

    /// Paint the background, handle orbit/pan/zoom input, and enqueue the GL callback.
    pub fn paint(&mut self, ui: &mut Ui, rect: Rect) {
        let response = ui.interact(
            rect,
            ui.scope_id().with("scadcraft_viewport"),
            Sense::click_and_drag(),
        );
        self.handle_input(ui, rect, &response);

        // Background: vertical gradient, a soft blue glow and a vignette.
        let painter = ui.painter_at(rect);
        theme::paint_vertical_gradient(
            &painter,
            rect,
            Color32::from_rgb(15, 23, 36),
            Color32::from_rgb(7, 10, 15),
            28,
        );
        let glow_center = Pos2::new(
            rect.left() + rect.width() * 0.66,
            rect.top() + rect.height() * 0.24,
        );
        for i in (0..18).rev() {
            let t = (i as f32 + 1.0) / 18.0;
            let r = rect.width().max(rect.height()) * 0.55 * t;
            let a = (10.0 * (1.0 - t).powi(2)) as u8 + 1;
            painter.circle_filled(
                glow_center,
                r,
                Color32::from_rgba_unmultiplied(70, 104, 152, a),
            );
        }
        // Bottom-left warm accent glow.
        let warm_center = Pos2::new(rect.left() + rect.width() * 0.12, rect.bottom());
        for i in (0..10).rev() {
            let t = (i as f32 + 1.0) / 10.0;
            let r = rect.width() * 0.38 * t;
            painter.circle_filled(
                warm_center,
                r,
                Color32::from_rgba_unmultiplied(245, 185, 66, 4),
            );
        }

        let aspect = rect.width() / rect.height().max(1.0);
        let params = PaintParams {
            mvp: self.mvp(aspect),
            wireframe: self.wireframe,
            show_grid: self.show_grid,
        };
        let state = Arc::clone(&self.state);
        let callback = egui::PaintCallback {
            rect,
            callback: Arc::new(egui_glow::CallbackFn::new(move |_info, painter| {
                let mut st = state.lock();
                if st.program.is_none()
                    && let Err(e) = st.init(painter.gl())
                {
                    st.error = Some(e);
                    return;
                }
                st.upload_pending(painter.gl());
                st.draw_mesh(painter.gl(), params);
            })),
        };
        painter.add(callback);
        let _ = ui;
    }

    fn handle_input(&mut self, ui: &mut Ui, rect: Rect, response: &Response) {
        if response.hovered() {
            ui.ctx().set_cursor_icon(if response.dragged() {
                CursorIcon::Grabbing
            } else {
                CursorIcon::Grab
            });
        }
        if response.dragged_by(egui::PointerButton::Primary) {
            let d = response.drag_delta();
            self.yaw -= d.x * 0.0085;
            self.pitch = (self.pitch + d.y * 0.0085).clamp(-1.45, 1.45);
        } else if response.dragged_by(egui::PointerButton::Secondary)
            || response.dragged_by(egui::PointerButton::Middle)
        {
            let d = response.drag_delta();
            let eye = self.eye();
            let forward = normalize(sub(self.target, eye));
            let right = normalize(cross(forward, [0.0, 0.0, 1.0]));
            let up = cross(right, forward);
            let scale = self.distance * 2.0 * (FOV_Y * 0.5).tan() / rect.height().max(1.0);
            for i in 0..3 {
                self.target[i] += (-right[i] * d.x + up[i] * d.y) * scale;
            }
        }
        if response.hovered() {
            let scroll = ui.input(|i| i.smooth_scroll_delta.y);
            if scroll.abs() > 0.01 {
                let r = self.radius.max(0.5);
                self.distance =
                    (self.distance * (-scroll * 0.0018).exp()).clamp(r * 0.05, r * 250.0 + 100.0);
            }
        }
        if response.double_clicked() {
            self.fit();
        }
        if response.hovered() {
            ui.input(|i| {
                if i.key_pressed(egui::Key::F) || i.key_pressed(egui::Key::R) {
                    self.fit();
                }
                if i.key_pressed(egui::Key::W) {
                    self.wireframe = !self.wireframe;
                }
                if i.key_pressed(egui::Key::G) {
                    self.show_grid = !self.show_grid;
                }
            });
        }
    }

    pub fn destroy(&mut self, gl: Option<&glow::Context>) {
        if let Some(gl) = gl {
            self.state.lock().destroy(gl);
        }
    }
}

// ---------------------------------------------------------------------------
// Model -> vertex buffers
// ---------------------------------------------------------------------------

fn linear_to_srgb(c: f32) -> f32 {
    let c = c.clamp(0.0, 1.0);
    if c <= 0.0031308 {
        12.92 * c
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

fn push_vertex(out: &mut Vec<f32>, p: [f64; 3], n: [f32; 3], c: [f32; 4]) {
    out.extend_from_slice(&[p[0] as f32, p[1] as f32, p[2] as f32]);
    out.extend_from_slice(&n);
    out.extend_from_slice(&c);
}

fn face_normal(a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> [f32; 3] {
    let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
    let n = [
        u[1] as f64 * v[2] as f64 - u[2] as f64 * v[1] as f64,
        u[2] as f64 * v[0] as f64 - u[0] as f64 * v[2] as f64,
        u[0] as f64 * v[1] as f64 - u[1] as f64 * v[0] as f64,
    ];
    let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    if len > 1e-20 && len.is_finite() {
        [
            (n[0] / len) as f32,
            (n[1] / len) as f32,
            (n[2] / len) as f32,
        ]
    } else {
        [0.0, 0.0, 1.0]
    }
}

fn append_mesh(
    out: &mut Vec<f32>,
    wires: &mut Vec<f32>,
    positions: &[[f64; 3]],
    triangles: &[[u32; 3]],
    color: [f32; 4],
    with_wire: bool,
) {
    let wire_color = [0.015, 0.025, 0.04, 0.62];
    for t in triangles {
        let (Some(a), Some(b), Some(c)) = (
            positions.get(t[0] as usize).copied(),
            positions.get(t[1] as usize).copied(),
            positions.get(t[2] as usize).copied(),
        ) else {
            continue;
        };
        let n = face_normal(a, b, c);
        push_vertex(out, a, n, color);
        push_vertex(out, b, n, color);
        push_vertex(out, c, n, color);
        if with_wire {
            for (p, q) in [(a, b), (b, c), (c, a)] {
                push_vertex(wires, p, [0.0, 0.0, 1.0], wire_color);
                push_vertex(wires, q, [0.0, 0.0, 1.0], wire_color);
            }
        }
    }
}

fn group_color(color: [f32; 4], mode: &str) -> [f32; 4] {
    match mode {
        "background" => [0.58, 0.63, 0.70, 0.26],
        "highlight" => [1.0, 0.28, 0.24, 0.48],
        _ => [
            linear_to_srgb(color[0]),
            linear_to_srgb(color[1]),
            linear_to_srgb(color[2]),
            color[3].clamp(0.25, 1.0),
        ],
    }
}

fn nice_step(raw: f32) -> f32 {
    if !(raw.is_finite() && raw > 0.0) {
        return 10.0;
    }
    let pow = 10f32.powf(raw.log10().floor());
    let m = raw / pow;
    let mult = if m < 1.5 {
        1.0
    } else if m < 3.5 {
        2.0
    } else if m < 7.5 {
        5.0
    } else {
        10.0
    };
    mult * pow
}

fn build_upload(out: &RenderOutput) -> (Vec<f32>, Vec<f32>, Vec<f32>, [f32; 3], f32) {
    let mut triangles = Vec::new();
    let mut wires = Vec::new();

    // Keep wireframe buffers bounded on very dense meshes.
    let total_tris: usize = if out.colored && !out.groups.is_empty() {
        out.groups.iter().map(|g| g.mesh.triangles.len()).sum()
    } else {
        out.mesh.triangles.len()
    };
    let with_wire = total_tris <= 400_000;

    if out.colored && !out.groups.is_empty() {
        for g in &out.groups {
            let c = group_color(g.color, g.mode);
            append_mesh(
                &mut triangles,
                &mut wires,
                &g.mesh.positions,
                &g.mesh.triangles,
                c,
                with_wire,
            );
        }
    } else {
        append_mesh(
            &mut triangles,
            &mut wires,
            &out.mesh.positions,
            &out.mesh.triangles,
            [0.96, 0.67, 0.24, 1.0],
            with_wire,
        );
    }

    // Bounds from the fused mesh (the single source of truth for exports too).
    let (center, radius, extent) = if let Some((lo, hi)) = out.stats.bbox {
        let center = [
            ((lo[0] + hi[0]) * 0.5) as f32,
            ((lo[1] + hi[1]) * 0.5) as f32,
            ((lo[2] + hi[2]) * 0.5) as f32,
        ];
        let mut radius_sq = 0.0f32;
        for p in &out.mesh.positions {
            let dx = p[0] as f32 - center[0];
            let dy = p[1] as f32 - center[1];
            let dz = p[2] as f32 - center[2];
            radius_sq = radius_sq.max(dx * dx + dy * dy + dz * dz);
        }
        let extent = (hi[0] - lo[0]).max(hi[1] - lo[1]).max(hi[2] - lo[2]) as f32;
        (center, radius_sq.sqrt(), extent)
    } else {
        ([0.0; 3], 30.0, 60.0)
    };

    // Ground grid on Z=0, sized to the model.
    let step = nice_step(extent.max(10.0) / 8.0);
    let half = step * 10.0;
    let mut grid = Vec::new();
    let minor = [0.23, 0.29, 0.38, 0.85];
    let major = [0.32, 0.40, 0.52, 0.95];
    let x_axis = [0.86, 0.33, 0.33, 1.0];
    let y_axis = [0.30, 0.80, 0.48, 1.0];
    for i in -10..=10 {
        let v = i as f32 * step;
        // Lines parallel to X (color red at y = 0, otherwise grid color).
        let cx = if i == 0 {
            x_axis
        } else if i % 5 == 0 {
            major
        } else {
            minor
        };
        push_vertex(
            &mut grid,
            [-half as f64, v as f64, 0.0],
            [0.0, 0.0, 1.0],
            cx,
        );
        push_vertex(&mut grid, [half as f64, v as f64, 0.0], [0.0, 0.0, 1.0], cx);
        // Lines parallel to Y (green at x = 0).
        let cy = if i == 0 {
            y_axis
        } else if i % 5 == 0 {
            major
        } else {
            minor
        };
        push_vertex(
            &mut grid,
            [v as f64, -half as f64, 0.0],
            [0.0, 0.0, 1.0],
            cy,
        );
        push_vertex(&mut grid, [v as f64, half as f64, 0.0], [0.0, 0.0, 1.0], cy);
    }

    (triangles, wires, grid, center, radius)
}

// ---------------------------------------------------------------------------
// Small column-major matrix helpers (OpenGL convention)
// ---------------------------------------------------------------------------

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn normalize(v: [f32; 3]) -> [f32; 3] {
    let l = dot(v, v).sqrt();
    if l > 1e-12 {
        [v[0] / l, v[1] / l, v[2] / l]
    } else {
        [0.0, 0.0, 1.0]
    }
}

fn perspective(fovy: f32, aspect: f32, near: f32, far: f32) -> M4 {
    let f = 1.0 / (fovy * 0.5).tan();
    [
        f / aspect,
        0.0,
        0.0,
        0.0,
        0.0,
        f,
        0.0,
        0.0,
        0.0,
        0.0,
        (far + near) / (near - far),
        -1.0,
        0.0,
        0.0,
        (2.0 * far * near) / (near - far),
        0.0,
    ]
}

fn look_at(eye: [f32; 3], target: [f32; 3], up: [f32; 3]) -> M4 {
    let f = normalize(sub(target, eye));
    let s = normalize(cross(f, up));
    let u = cross(s, f);
    [
        s[0],
        u[0],
        -f[0],
        0.0,
        s[1],
        u[1],
        -f[1],
        0.0,
        s[2],
        u[2],
        -f[2],
        0.0,
        -dot(s, eye),
        -dot(u, eye),
        dot(f, eye),
        1.0,
    ]
}

fn mul4(a: &M4, b: &M4) -> M4 {
    let mut out = [0.0f32; 16];
    for col in 0..4 {
        for row in 0..4 {
            let mut sum = 0.0;
            for k in 0..4 {
                sum += a[k * 4 + row] * b[col * 4 + k];
            }
            out[col * 4 + row] = sum;
        }
    }
    out
}

/// Project a world point to screen coordinates inside `rect` using the camera's
/// current matrices. Useful for labels or picking.
pub fn project(viewer: &Viewer3D, p: [f32; 3], rect: Rect) -> Option<Pos2> {
    let aspect = rect.width() / rect.height().max(1.0);
    let m = viewer.mvp(aspect);
    let x = m[0] * p[0] + m[4] * p[1] + m[8] * p[2] + m[12];
    let y = m[1] * p[0] + m[5] * p[1] + m[9] * p[2] + m[13];
    let w = m[3] * p[0] + m[7] * p[1] + m[11] * p[2] + m[15];
    if w.abs() < 1e-6 {
        return None;
    }
    let ndc_x = x / w;
    let ndc_y = y / w;
    Some(Pos2::new(
        rect.left() + (ndc_x * 0.5 + 0.5) * rect.width(),
        rect.top() + (0.5 - ndc_y * 0.5) * rect.height(),
    ))
}

/// Convert a size in pixels to points using egui's current scale.
pub fn pixels(points: f32) -> Vec2 {
    Vec2::splat(points)
}
