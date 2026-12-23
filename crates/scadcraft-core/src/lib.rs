//! # scadcraft-core
//!
//! SCADCraft turns OpenSCAD `.scad` source into solid geometry entirely in
//! Rust. The pipeline is:
//!
//! 1. **Parse** — `openrscad-syntax`, an MIT/Apache clean-room lexer and parser
//!    for the OpenSCAD language (Apache-2.0 OR MIT).
//! 2. **Evaluate** — `openrscad-eval` produces a CSG tree and console output.
//! 3. **Render** — SCADCraft's vendored `scadcraft-geom` crate (OpenRSCAD's
//!    renderer with the native C++ backend removed) evaluates the tree on the
//!    pure-Rust Manifold kernel (`RustManifoldKernel`), on desktop and wasm
//!    alike.
//! 4. **Measure / export** — SCADCraft wraps the mesh in its own API, writes
//!    STL through Storytold's `craft-mesh`, and writes vector and auxiliary
//!    formats through the geometry layer.
//!
//! The public entry point is [`render`] (or [`RenderContext::render`] when
//! keeping a warm geometry cache), followed by [`export::export`].

pub mod export;
pub mod mesh;
pub mod resolver;

#[cfg(not(target_arch = "wasm32"))]
use std::sync::Once;

pub use mesh::Mesh;
pub use openrscad_eval::{FileResolver, RenderMode, Value};
pub use openrscad_ir::Node;
pub use resolver::{DiskResolver, MapResolver};

use scadcraft_geom::{GeomCache, RustManifoldKernel};
use serde::{Deserialize, Serialize};

/// Default preview color for uncolored geometry (warm amber).
pub const DEFAULT_COLOR: [f32; 4] = [0.961, 0.647, 0.137, 1.0];

/// A fatal pipeline error with any structured diagnostics and console output
/// produced before the failure.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScadError {
    pub message: String,
    /// JSON array of `{severity,message,start,end}` diagnostics.
    pub diagnostics: String,
    pub echo: Vec<String>,
    pub warnings: Vec<String>,
}

impl ScadError {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            diagnostics: "[]".to_string(),
            echo: Vec::new(),
            warnings: Vec::new(),
        }
    }

    pub fn export(message: impl Into<String>) -> Self {
        Self::new(message)
    }
}

impl std::fmt::Display for ScadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for ScadError {}

/// Geometry measurements for a rendered model.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Stats {
    pub triangles: usize,
    pub vertices: usize,
    pub volume: f64,
    pub area: f64,
    pub bbox: Option<([f64; 3], [f64; 3])>,
    pub centroid: Option<[f64; 3]>,
}

/// One color/display group of the preview geometry.
#[derive(Debug, Clone)]
pub struct RenderGroup {
    pub mesh: Mesh,
    pub color: [f32; 4],
    /// `solid`, `highlight` (`#`) or `background` (`%`).
    pub mode: &'static str,
}

/// The result of parsing, evaluating and rendering a `.scad` program.
#[derive(Debug, Clone)]
pub struct RenderOutput {
    /// Fused solid (or flattened 2D geometry).
    pub mesh: Mesh,
    /// Color groups, populated when rendering with groups enabled and the model
    /// uses `color()`/`#`/`%`.
    pub groups: Vec<RenderGroup>,
    /// True when `groups` carries color information.
    pub colored: bool,
    pub stats: Stats,
    pub is_2d: bool,
    /// `ECHO:` lines from the script.
    pub echo: Vec<String>,
    pub warnings: Vec<String>,
    /// Recoverable CSG failures where an approximate fallback mesh was used.
    pub geom_errors: Vec<String>,
    /// JSON diagnostics for editor squiggles.
    pub diagnostics: String,
    /// The evaluated CSG tree (used for `.csg`, 2D exports and provenance).
    pub node: Node,
    pub viewport: Option<openrscad_eval::Viewport>,
}

impl RenderOutput {
    pub fn echo_text(&self) -> String {
        if self.echo.is_empty() {
            String::new()
        } else {
            format!("{}\n", self.echo.join("\n"))
        }
    }

    /// Flatten geometry and color ranges for a WebGL viewer. Returns
    /// `(positions, normals, groups_json)`. When the model uses display
    /// attributes the groups carry their colors; otherwise the fused mesh is
    /// returned as one default-colored group.
    pub fn preview_channel(&self) -> (Vec<f32>, Vec<f32>, String) {
        if self.colored && !self.groups.is_empty() {
            let mut positions = Vec::new();
            let mut normals = Vec::new();
            let mut groups = String::from("[");
            for (i, g) in self.groups.iter().enumerate() {
                let (p, n) = g.mesh.to_triangle_soup_f32();
                let start = positions.len() / 3;
                let count = p.len() / 3;
                positions.extend_from_slice(&p);
                normals.extend_from_slice(&n);
                if i > 0 {
                    groups.push(',');
                }
                groups.push_str(&format!(
                    "{{\"start\":{start},\"count\":{count},\"color\":[{},{},{},{}],\"mode\":\"{}\"}}",
                    g.color[0], g.color[1], g.color[2], g.color[3], g.mode
                ));
            }
            groups.push(']');
            return (positions, normals, groups);
        }
        let (positions, normals) = self.mesh.to_triangle_soup_f32();
        let count = positions.len() / 3;
        let groups = format!(
            "[{{\"start\":0,\"count\":{count},\"color\":[{},{},{},{}],\"mode\":\"solid\"}}]",
            DEFAULT_COLOR[0], DEFAULT_COLOR[1], DEFAULT_COLOR[2], DEFAULT_COLOR[3]
        );
        (positions, normals, groups)
    }
}

/// Rendering options for [`RenderContext::render`].
#[derive(Debug, Clone)]
pub struct RenderOptions {
    /// `Exact` is F6/export behavior (`$preview == false`); `Preview` is F5 /
    /// echo / CSG behavior (`$preview == true`) and may use faster non-export
    /// rendering where supported.
    pub mode: RenderMode,
    /// Compute color/display groups for preview.
    pub include_groups: bool,
}

impl Default for RenderOptions {
    fn default() -> Self {
        Self {
            mode: RenderMode::Exact,
            include_groups: true,
        }
    }
}

/// A reusable render context holding a warm geometry cache. Re-rendering after
/// a small edit reuses unchanged CSG subtrees.
#[derive(Default)]
pub struct RenderContext {
    cache: GeomCache,
}

impl RenderContext {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn clear_cache(&mut self) {
        self.cache.clear();
    }

    pub fn cache_len(&self) -> usize {
        self.cache.len()
    }

    /// Parse, evaluate and render `source`.
    pub fn render(
        &mut self,
        source: &str,
        resolver: &dyn FileResolver,
        base_dir: &str,
        overrides: &[(String, Value)],
        options: &RenderOptions,
    ) -> Result<RenderOutput, ScadError> {
        register_fonts_for(source);

        // 1. Parse.
        let program = openrscad_syntax::parse(source).map_err(|e| {
            let msg = format!("parse error: {}", e.message);
            let diag = openrscad_eval::parse_error_diagnostic(msg.clone(), e.span);
            let mut err = ScadError::new(msg);
            err.diagnostics = openrscad_eval::diagnostics_json(Some(&diag), &[]);
            err
        })?;

        // 2. Evaluate.
        let eval = openrscad_eval::eval_program_with_mode(
            &program,
            resolver,
            base_dir,
            overrides,
            options.mode,
        )
        .map_err(|e| {
            let msg = format!("evaluation error: {}", e.message);
            let diag = openrscad_eval::eval_error_diagnostic(&e);
            let mut err = ScadError::new(msg);
            err.diagnostics = openrscad_eval::diagnostics_json(Some(&diag), &[]);
            err
        })?;

        let echo: Vec<String> = eval.echoes.clone();
        let warnings: Vec<String> = eval.warnings.iter().map(|w| w.message.clone()).collect();
        let diagnostics = openrscad_eval::diagnostics_json(None, &eval.warnings);

        // 3. Render with the pure-Rust Manifold kernel on every target.
        let kernel = RustManifoldKernel::new();
        let (geom_mesh, diag) =
            scadcraft_geom::render_cached_diag(&eval.node, &kernel, &mut self.cache).map_err(
                |e| {
                    let msg = format!("geometry error: {e}");
                    let ge = openrscad_eval::EvalError::new(msg.clone());
                    let d = openrscad_eval::eval_error_diagnostic(&ge);
                    let mut err = ScadError::new(msg);
                    err.diagnostics = openrscad_eval::diagnostics_json(Some(&d), &eval.warnings);
                    err.echo = echo.clone();
                    err.warnings = warnings.clone();
                    err
                },
            )?;

        let mut all_warnings = warnings.clone();
        all_warnings.extend(diag.warnings.iter().cloned());
        let geom_errors = diag.errors.clone();

        // 4. Optional color/display groups for previews.
        let colored = scadcraft_geom::has_display_attrs(&eval.node);
        let mut groups = Vec::new();
        if options.include_groups && colored {
            if let Ok(colored_groups) =
                scadcraft_geom::render_groups_cached(&eval.node, &kernel, &mut self.cache)
            {
                groups = colored_groups
                    .into_iter()
                    .map(|g| RenderGroup {
                        mesh: Mesh::from_geom(&g.mesh),
                        color: g.color,
                        mode: match g.mode {
                            scadcraft_geom::DisplayMode::Solid => "solid",
                            scadcraft_geom::DisplayMode::Highlight => "highlight",
                            scadcraft_geom::DisplayMode::Background => "background",
                        },
                    })
                    .collect();
            }
        }

        let mesh = Mesh::from_geom(&geom_mesh);
        let stats = Stats {
            triangles: mesh.triangles.len(),
            vertices: mesh.positions.len(),
            volume: mesh.volume(),
            area: mesh.surface_area(),
            bbox: mesh.bbox(),
            centroid: mesh.centroid(),
        };
        let is_2d = scadcraft_geom::is_2d(&eval.node);

        Ok(RenderOutput {
            mesh,
            groups,
            colored,
            stats,
            is_2d,
            echo,
            warnings: all_warnings,
            geom_errors,
            diagnostics,
            node: eval.node,
            viewport: Some(eval.viewport),
        })
    }
}

/// One-shot render with a fresh cache.
pub fn render(
    source: &str,
    resolver: &dyn FileResolver,
    base_dir: &str,
    overrides: &[(String, Value)],
) -> Result<RenderOutput, ScadError> {
    let mut ctx = RenderContext::new();
    ctx.render(
        source,
        resolver,
        base_dir,
        overrides,
        &RenderOptions::default(),
    )
}

/// Render with simple in-memory defaults and no parameter overrides.
pub fn render_str(source: &str) -> Result<RenderOutput, ScadError> {
    render(source, &MapResolver::new(), ".", &[])
}

#[cfg(not(target_arch = "wasm32"))]
static SYSTEM_FONTS: Once = Once::new();

/// Make OS fonts available to `text(font=...)` on native builds. Only scans
/// when the source actually mentions `text`.
pub fn register_fonts_for(source: &str) {
    #[cfg(not(target_arch = "wasm32"))]
    if source.contains("text") {
        SYSTEM_FONTS.call_once(|| openrscad_eval::register_system_fonts());
    }
    #[cfg(target_arch = "wasm32")]
    let _ = source;
}

/// Register raw font bytes (TTF/OTF/TTC) for `text(font=...)`. Browser hosts
/// pass fonts uploaded by the user through this.
pub fn register_font_data(bytes: Vec<u8>) -> usize {
    openrscad_eval::register_font_data(bytes)
}

/// Parse an OpenSCAD literal/expression for a `-D name=value` override.
pub fn parse_value_expr(raw: &str) -> Option<Value> {
    let raw = raw.trim();
    if let Ok(v) = openrscad_eval::eval_const_expr(raw) {
        return Some(v);
    }
    let pv = openrscad_syntax::customizer::parse_value(raw)?;
    Some(openrscad_eval::value_from_param(&pv))
}

/// Parse a `NAME=VALUE` parameter override such as `-D width=20`.
pub fn parse_assignment(spec: &str) -> Result<(String, Value), String> {
    let (name, raw) = spec
        .split_once('=')
        .ok_or_else(|| format!("parameter override must be NAME=VALUE, got '{spec}'"))?;
    let name = name.trim();
    if name.is_empty() {
        return Err(format!("parameter override has an empty name: '{spec}'"));
    }
    let value = parse_value_expr(raw)
        .ok_or_else(|| format!("invalid parameter value '{}' for '{name}'", raw.trim()))?;
    Ok((name.to_string(), value))
}

/// Resolve one named set from an OpenSCAD customizer `.json` file into
/// evaluator overrides, using the schema extracted from `source`.
pub fn parameter_set_overrides(
    source: &str,
    json: &str,
    set_name: &str,
) -> Result<Vec<(String, Value)>, String> {
    let schema = openrscad_syntax::customizer::extract(source);
    let raw = openrscad_syntax::customizer::parameter_set_overrides(json, set_name, &schema)?;
    Ok(raw
        .into_iter()
        .map(|(n, pv)| (n, openrscad_eval::value_from_param(&pv)))
        .collect())
}

/// Convenience for tests and tools: convert an override literal into a Value.
pub fn literal_override(raw: &str) -> Option<Value> {
    let pv = openrscad_syntax::customizer::parse_value(raw.trim())?;
    Some(openrscad_eval::value_from_param(&pv))
}

/// JSON schema of the customizer parameters found in `source`
/// (`{"params":[...]}`), for building a parameter panel.
pub fn parameter_schema_json(source: &str) -> String {
    openrscad_syntax::customizer::extract(source).to_json()
}
