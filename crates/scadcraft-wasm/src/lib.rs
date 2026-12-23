//! WebAssembly surface for SCADCraft.
//!
//! `render_with_files` runs the full parse -> evaluate -> pure-Rust Manifold
//! geometry pipeline and hands JavaScript a triangle soup (flat normals), a
//! colored preview channel, statistics, echo/warnings and JSON diagnostics.

use std::cell::RefCell;

use scadcraft_core::export::ExportFormat;
use scadcraft_core::{
    MapResolver, RenderContext, RenderMode, RenderOptions, RenderOutput, ScadError, Value,
};
use wasm_bindgen::prelude::*;

thread_local! {
    static CONTEXT: RefCell<RenderContext> = RefCell::new(RenderContext::new());
}

/// Bound on cached CSG subtrees; past this the cache is reset to cap memory.
const CACHE_CAP: usize = 8192;

#[wasm_bindgen(start)]
pub fn start() {
    console_error_panic_hook::set_once();
}

/// Drop the persistent geometry cache.
#[wasm_bindgen]
pub fn clear_cache() {
    CONTEXT.with(|c| c.borrow_mut().clear_cache());
}

/// Crate version.
#[wasm_bindgen]
pub fn version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

/// Engine description for the About panel / `--info`-style displays.
#[wasm_bindgen]
pub fn info() -> String {
    format!(
        "SCADCraft {} — OpenSCAD-compatible pure-Rust engine; geometry kernel: Manifold (Rust), target: wasm32",
        env!("CARGO_PKG_VERSION")
    )
}

/// Render outcome handed to JavaScript.
#[wasm_bindgen]
pub struct RenderResult {
    positions: Vec<f32>,
    normals: Vec<f32>,
    preview_positions: Vec<f32>,
    preview_normals: Vec<f32>,
    groups: String,
    echo: String,
    warnings: String,
    geom_errors: String,
    error: Option<String>,
    diagnostics: String,
    triangle_count: u32,
    vertex_count: u32,
    volume: f64,
    area: f64,
    is_2d: bool,
    colored: bool,
}

#[wasm_bindgen]
impl RenderResult {
    /// Fused triangle soup positions (9 f32 per triangle).
    #[wasm_bindgen(getter)]
    pub fn positions(&self) -> Vec<f32> {
        self.positions.clone()
    }

    /// Per-face normals matching `positions`.
    #[wasm_bindgen(getter)]
    pub fn normals(&self) -> Vec<f32> {
        self.normals.clone()
    }

    /// Colored preview soup (empty unless the model uses `color`/`#`/`%`).
    #[wasm_bindgen(getter)]
    pub fn preview_positions(&self) -> Vec<f32> {
        self.preview_positions.clone()
    }

    #[wasm_bindgen(getter)]
    pub fn preview_normals(&self) -> Vec<f32> {
        self.preview_normals.clone()
    }

    /// JSON array of `{start,count,color:[r,g,b,a],mode}` vertex ranges.
    #[wasm_bindgen(getter)]
    pub fn groups(&self) -> String {
        self.groups.clone()
    }

    #[wasm_bindgen(getter)]
    pub fn echo(&self) -> String {
        self.echo.clone()
    }

    #[wasm_bindgen(getter)]
    pub fn warnings(&self) -> String {
        self.warnings.clone()
    }

    #[wasm_bindgen(getter)]
    pub fn geom_errors(&self) -> String {
        self.geom_errors.clone()
    }

    #[wasm_bindgen(getter)]
    pub fn error(&self) -> Option<String> {
        self.error.clone()
    }

    /// JSON array of `{severity,message,start,end}` for editor squiggles.
    #[wasm_bindgen(getter)]
    pub fn diagnostics(&self) -> String {
        self.diagnostics.clone()
    }

    #[wasm_bindgen(getter)]
    pub fn triangle_count(&self) -> u32 {
        self.triangle_count
    }

    #[wasm_bindgen(getter)]
    pub fn vertex_count(&self) -> u32 {
        self.vertex_count
    }

    #[wasm_bindgen(getter)]
    pub fn volume(&self) -> f64 {
        self.volume
    }

    #[wasm_bindgen(getter)]
    pub fn area(&self) -> f64 {
        self.area
    }

    #[wasm_bindgen(getter)]
    pub fn is_2d(&self) -> bool {
        self.is_2d
    }

    #[wasm_bindgen(getter)]
    pub fn colored(&self) -> bool {
        self.colored
    }
}

impl RenderResult {
    fn from_output(out: RenderOutput) -> Self {
        let (positions, normals) = out.mesh.to_triangle_soup_f32();
        let (preview_positions, preview_normals, preview_groups) = out.preview_channel();
        let colored = out.colored;
        let groups = if colored {
            preview_groups
        } else {
            String::new()
        };
        let (preview_positions, preview_normals) = if colored {
            (preview_positions, preview_normals)
        } else {
            (Vec::new(), Vec::new())
        };
        RenderResult {
            positions,
            normals,
            preview_positions,
            preview_normals,
            groups,
            echo: out.echo.join("\n"),
            warnings: out.warnings.join("\n"),
            geom_errors: out.geom_errors.join("\n"),
            error: None,
            diagnostics: out.diagnostics,
            triangle_count: out.stats.triangles as u32,
            vertex_count: out.stats.vertices as u32,
            volume: out.stats.volume,
            area: out.stats.area,
            is_2d: out.is_2d,
            colored,
        }
    }

    fn from_error(e: ScadError) -> Self {
        RenderResult {
            positions: Vec::new(),
            normals: Vec::new(),
            preview_positions: Vec::new(),
            preview_normals: Vec::new(),
            groups: String::new(),
            echo: e.echo.join("\n"),
            warnings: e.warnings.join("\n"),
            geom_errors: String::new(),
            error: Some(e.message),
            diagnostics: e.diagnostics,
            triangle_count: 0,
            vertex_count: 0,
            volume: 0.0,
            area: 0.0,
            is_2d: false,
            colored: false,
        }
    }
}

fn build_resolver(file_names: Vec<String>, file_contents: Vec<String>) -> MapResolver {
    MapResolver::with_files(file_names.into_iter().zip(file_contents))
}

fn build_overrides(names: &[String], values: &[String]) -> Vec<(String, Value)> {
    let mut out = Vec::new();
    for (name, raw) in names.iter().zip(values.iter()) {
        if let Some(v) = scadcraft_core::literal_override(raw) {
            out.push((name.clone(), v));
        }
    }
    out
}

fn register_font_blobs(font_blobs: &[String]) {
    for b64 in font_blobs {
        if let Some(bytes) = base64_decode(b64) {
            scadcraft_core::register_font_data(bytes);
        }
    }
}

fn render_inner(
    source: &str,
    names: Vec<String>,
    values: Vec<String>,
    file_names: Vec<String>,
    file_contents: Vec<String>,
    font_blobs: Vec<String>,
) -> RenderResult {
    register_font_blobs(&font_blobs);
    let resolver = build_resolver(file_names, file_contents);
    let overrides = build_overrides(&names, &values);
    let options = RenderOptions {
        mode: RenderMode::Exact,
        include_groups: true,
    };
    let result = CONTEXT.with(|ctx| {
        let mut ctx = ctx.borrow_mut();
        if ctx.cache_len() > CACHE_CAP {
            ctx.clear_cache();
        }
        ctx.render(source, &resolver, ".", &overrides, &options)
    });
    match result {
        Ok(out) => RenderResult::from_output(out),
        Err(e) => RenderResult::from_error(e),
    }
}

/// Render `source` with optional customizer overrides and in-memory companion
/// files (for `include`/`use`/`import`). `names[i] = values[i]` are parameter
/// overrides; `file_names[i] = file_contents[i]` are extra source files;
/// `font_blobs` are base64-encoded TTF/OTF/TTC files for `text(font=...)`.
#[wasm_bindgen]
pub fn render(
    source: &str,
    names: Vec<String>,
    values: Vec<String>,
    file_names: Vec<String>,
    file_contents: Vec<String>,
    font_blobs: Vec<String>,
) -> RenderResult {
    render_inner(source, names, values, file_names, file_contents, font_blobs)
}

/// Convenience entry point without overrides or companion files.
#[wasm_bindgen]
pub fn render_simple(source: &str) -> RenderResult {
    render_inner(
        source,
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
    )
}

/// Export a rendered model to bytes. `format` accepts the same names as the CLI
/// (`stl`/`binstl`, `asciistl`, `off`, `obj`, `3mf`, `amf`, `wrl`, `svg`, `dxf`,
/// `pdf`, `csg`, `echo`).
#[wasm_bindgen]
pub fn export_bytes(
    source: &str,
    names: Vec<String>,
    values: Vec<String>,
    file_names: Vec<String>,
    file_contents: Vec<String>,
    format: &str,
) -> Result<Vec<u8>, JsValue> {
    let fmt = ExportFormat::parse(format)
        .ok_or_else(|| JsValue::from_str(&format!("unknown export format '{format}'")))?;
    let resolver = build_resolver(file_names, file_contents);
    let overrides = build_overrides(&names, &values);
    let mode = match fmt {
        ExportFormat::Csg | ExportFormat::Echo => RenderMode::Preview,
        _ => RenderMode::Exact,
    };
    let options = RenderOptions {
        mode,
        include_groups: false,
    };
    let out = CONTEXT
        .with(|ctx| {
            ctx.borrow_mut()
                .render(source, &resolver, ".", &overrides, &options)
        })
        .map_err(|e| JsValue::from_str(&e.message))?;
    scadcraft_core::export::export(&out, fmt, "model").map_err(|e| JsValue::from_str(&e.message))
}

/// Customizer parameter schema for `source` as JSON (`{"params":[...]}`).
#[wasm_bindgen]
pub fn parameters(source: &str) -> String {
    scadcraft_core::parameter_schema_json(source)
}

fn base64_decode(s: &str) -> Option<Vec<u8>> {
    fn val(c: u8) -> Option<u8> {
        match c {
            b'A'..=b'Z' => Some(c - b'A'),
            b'a'..=b'z' => Some(c - b'a' + 26),
            b'0'..=b'9' => Some(c - b'0' + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    }
    let mut out = Vec::with_capacity(s.len() / 4 * 3);
    let mut quad = [0u8; 4];
    let mut n = 0;
    let mut pad = 0;
    for &c in s.as_bytes() {
        if c.is_ascii_whitespace() {
            continue;
        }
        if c == b'=' {
            quad[n] = 0;
            pad += 1;
            n += 1;
        } else {
            if pad > 0 {
                return None;
            }
            quad[n] = val(c)?;
            n += 1;
        }
        if n == 4 {
            if pad > 2 {
                return None;
            }
            out.push((quad[0] << 2) | (quad[1] >> 4));
            if pad < 2 {
                out.push((quad[1] << 4) | (quad[2] >> 2));
            }
            if pad < 1 {
                out.push((quad[2] << 6) | quad[3]);
            }
            n = 0;
            if pad > 0 {
                break;
            }
        }
    }
    if n != 0 {
        return None;
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headless_wasm_api_renders_a_cube() {
        let r = render_simple("cube([2, 3, 4]);");
        assert_eq!(r.error(), None);
        assert_eq!(r.triangle_count(), 12);
        assert!((r.volume() - 24.0).abs() < 1e-6);
        assert_eq!(r.positions().len(), 12 * 9);
        assert_eq!(r.normals().len(), 12 * 9);
    }

    #[test]
    fn headless_wasm_api_reports_customizer_schema_and_errors() {
        let schema = parameters("// Width\nwidth = 10; // [5:50]\ncube(width);\n");
        assert!(schema.contains("\"name\":\"width\""));
        let bad = render_simple("cube(");
        assert!(bad.error().unwrap_or_default().contains("parse error"));
        assert!(bad.diagnostics().contains("\"severity\":\"error\""));
    }
}
