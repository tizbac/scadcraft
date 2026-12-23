//! The shared SCADCraft application: top bar, editor with syntax highlighting,
//! customizer, console and 3D viewport. Native and web runners both wrap this
//! same `ScadcraftApp` in `eframe`.

use std::collections::BTreeMap;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::Arc;
use std::time::Duration;

use egui::text::LayoutJob;
use egui::{
    Align, Align2, Color32, CornerRadius, FontId, Frame, Id, Key, Layout, Margin, Order, Rect,
    Response, RichText, ScrollArea, Sense, Stroke, StrokeKind, TextBuffer, TextEdit, TextStyle, Ui,
    UiBuilder, pos2, vec2,
};
use scadcraft_core::export::ExportFormat;
use scadcraft_core::{
    MapResolver, RenderContext, RenderMode, RenderOptions, RenderOutput, ScadError,
};
use serde::Deserialize;
use serde_json::Value;

use crate::examples::EXAMPLES;
use crate::glview::Viewer3D;
use crate::{highlight, io_bridge, theme};

#[derive(Clone)]
struct ExtraFile {
    name: String,
    bytes: Vec<u8>,
}

#[derive(Clone, Default)]
struct OverrideState {
    raw: String,
    default_raw: String,
}

#[derive(Clone, Deserialize)]
struct Schema {
    #[serde(default)]
    params: Vec<ParamDef>,
}

#[derive(Clone, Deserialize)]
struct ParamDef {
    name: String,
    #[serde(default)]
    description: Option<String>,
    #[serde(rename = "type")]
    #[allow(dead_code)]
    ty: String,
    value: Value,
    control: ControlDef,
}

#[derive(Clone, Deserialize)]
struct ControlDef {
    kind: String,
    #[serde(default)]
    min: Option<f64>,
    #[serde(default)]
    max: Option<f64>,
    #[serde(default)]
    step: Option<f64>,
    #[serde(default, rename = "maxLength")]
    #[allow(dead_code)]
    max_length: Option<u32>,
    #[serde(default)]
    length: Option<usize>,
    #[serde(default)]
    options: Option<Vec<DropdownOption>>,
}

#[derive(Clone, Deserialize)]
struct DropdownOption {
    value: Value,
    label: String,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum LogKind {
    Echo,
    Warn,
    Error,
    Geometry,
    Ok,
}

struct LogLine {
    kind: LogKind,
    text: String,
}

struct Toast {
    text: String,
    until: f64,
    error: bool,
}

#[derive(Clone, Copy)]
enum StatsTab {
    Triangles,
    Volume,
    Area,
}

/// The whole application state. `show` paints one frame.
pub struct ScadcraftApp {
    render_ctx: RenderContext,
    source: String,
    file_name: String,
    extras: Vec<ExtraFile>,
    selected_example: Option<usize>,
    auto_render: bool,
    last_seen_source: String,
    last_edit_time: f64,
    last_rendered_sig: Option<u64>,
    render_requested: bool,
    pending_export: Option<ExportFormat>,
    overrides: BTreeMap<String, OverrideState>,
    schema: Vec<ParamDef>,
    schema_for: String,
    schema_dirty: bool,
    customizer_open: bool,
    rendered: Option<RenderOutput>,
    error: Option<ScadError>,
    error_span: Option<std::ops::Range<usize>>,
    console: Vec<LogLine>,
    viewer: Viewer3D,
    toast: Option<Toast>,
    last_render_ms: f32,
    stat_tab: StatsTab,
    hosted: bool,
    host_save_requested: bool,
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    host_saved_source: String,
    #[cfg(target_arch = "wasm32")]
    web_bridge: Option<crate::web_bridge::WebBridge>,
}

impl ScadcraftApp {
    /// Start on the first built-in example and render it once.
    pub fn new() -> Self {
        let ex = &EXAMPLES[0];
        let mut app = Self::empty(ex.file.to_string(), ex.source.to_string(), Some(0));
        app.schema_refresh(true);
        app.do_render(0.0);
        #[cfg(target_arch = "wasm32")]
        if let Some(bridge) = crate::web_bridge::WebBridge::connect("scadcraft", "scadcraft_canvas") {
            app.hosted = true;
            app.web_bridge = Some(bridge);
        }
        app
    }

    /// Start on a document supplied by the host (native CLI argument).
    pub fn with_document(name: impl Into<String>, source: impl Into<String>) -> Self {
        let mut app = Self::empty(name.into(), source.into(), None);
        app.schema_refresh(true);
        app.do_render(0.0);
        app
    }

    fn empty(file_name: String, source: String, example: Option<usize>) -> Self {
        let last_seen_source = source.clone();
        let schema_for = source.clone();
        let source_for_host_saved = source.clone();
        Self {
            render_ctx: RenderContext::new(),
            source,
            file_name,
            extras: Vec::new(),
            selected_example: example,
            auto_render: true,
            last_seen_source,
            last_edit_time: 0.0,
            last_rendered_sig: None,
            render_requested: false,
            pending_export: None,
            overrides: BTreeMap::new(),
            schema: Vec::new(),
            schema_for,
            schema_dirty: true,
            customizer_open: true,
            rendered: None,
            error: None,
            error_span: None,
            console: Vec::new(),
            viewer: Viewer3D::new(),
            toast: None,
            last_render_ms: 0.0,
            stat_tab: StatsTab::Volume,
            hosted: false,
            host_save_requested: false,
            host_saved_source: source_for_host_saved,
            #[cfg(target_arch = "wasm32")]
            web_bridge: None,
        }
    }

    /// Unsaved changes relative to what the hosting page last opened or saved.
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    fn host_dirty(&self) -> bool {
        self.hosted && self.source != self.host_saved_source
    }

    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    fn open_host_document(&mut self, name: Option<&str>, bytes: &[u8], now: f64) {
        let mut name = name.unwrap_or("model.scad").trim().to_string();
        if name.is_empty() {
            name = "model.scad".to_string();
        }
        if !name.to_ascii_lowercase().ends_with(".scad") {
            name.push_str(".scad");
        }
        self.source = String::from_utf8_lossy(bytes).into_owned();
        self.file_name = name;
        self.extras.clear();
        self.selected_example = None;
        self.last_seen_source = self.source.clone();
        self.schema_for.clear();
        self.schema_dirty = true;
        self.refresh_schema_if_needed();
        self.last_edit_time = now;
        self.render_requested = true;
        self.host_saved_source = self.source.clone();
        self.host_save_requested = false;
    }

    pub fn destroy(&mut self, gl: Option<&glow::Context>) {
        self.viewer.destroy(gl);
    }

    // -----------------------------------------------------------------
    // Rendering pipeline
    // -----------------------------------------------------------------

    fn schema_refresh(&mut self, clear_overrides: bool) {
        let parsed: Schema =
            serde_json::from_str(&scadcraft_core::parameter_schema_json(&self.source))
                .unwrap_or(Schema { params: Vec::new() });
        let old = std::mem::take(&mut self.overrides);
        let mut new = BTreeMap::new();
        for p in &parsed.params {
            let default_raw = literal_from_json(&p.value);
            let raw = if clear_overrides {
                default_raw.clone()
            } else if let Some(prev) = old.get(&p.name) {
                if prev.raw == prev.default_raw && prev.default_raw != default_raw {
                    default_raw.clone()
                } else {
                    prev.raw.clone()
                }
            } else {
                default_raw.clone()
            };
            new.insert(p.name.clone(), OverrideState { raw, default_raw });
        }
        self.overrides = new;
        self.schema = parsed.params;
    }

    fn render_overrides(&self) -> Vec<(String, scadcraft_core::Value)> {
        self.overrides
            .iter()
            .filter_map(|(name, state)| {
                scadcraft_core::parse_value_expr(&state.raw).map(|v| (name.clone(), v))
            })
            .collect()
    }

    fn signature(&self) -> u64 {
        let mut h = DefaultHasher::new();
        self.source.hash(&mut h);
        for (k, v) in &self.overrides {
            k.hash(&mut h);
            v.raw.hash(&mut h);
        }
        for e in &self.extras {
            e.name.hash(&mut h);
            e.bytes.hash(&mut h);
        }
        h.finish()
    }

    fn is_dirty(&self) -> bool {
        self.last_rendered_sig != Some(self.signature())
    }

    fn resolver(&self) -> MapResolver {
        let mut r = MapResolver::new();
        for e in &self.extras {
            r.insert_bytes(e.name.clone(), e.bytes.clone());
            if let Ok(s) = std::str::from_utf8(&e.bytes) {
                r.insert_file(e.name.clone(), s.to_string());
            }
        }
        r
    }

    fn do_render(&mut self, now: f64) {
        self.refresh_schema_if_needed();
        let sig = self.signature();
        let resolver = self.resolver();
        let overrides = self.render_overrides();
        let options = RenderOptions {
            mode: RenderMode::Exact,
            include_groups: true,
        };
        let started = web_time::Instant::now();
        let result = self
            .render_ctx
            .render(&self.source, &resolver, ".", &overrides, &options);
        self.last_render_ms = started.elapsed().as_secs_f32() * 1000.0;
        self.last_rendered_sig = Some(sig);
        self.last_edit_time = now;
        let mut lines = Vec::new();
        match result {
            Ok(out) => {
                for line in &out.echo {
                    lines.push(LogLine {
                        kind: LogKind::Echo,
                        text: line.clone(),
                    });
                }
                for w in &out.warnings {
                    lines.push(LogLine {
                        kind: LogKind::Warn,
                        text: format!("WARNING: {w}"),
                    });
                }
                for g in &out.geom_errors {
                    lines.push(LogLine {
                        kind: LogKind::Geometry,
                        text: format!("GEOMETRY: {g}"),
                    });
                }
                lines.push(LogLine {
                    kind: LogKind::Ok,
                    text: format!(
                        "Rendered {} triangles in {:.1} ms",
                        out.stats.triangles, self.last_render_ms
                    ),
                });
                self.viewer.set_output(&out);
                self.error = None;
                self.error_span = None;
                self.rendered = Some(out);
            }
            Err(e) => {
                for line in &e.echo {
                    lines.push(LogLine {
                        kind: LogKind::Echo,
                        text: line.clone(),
                    });
                }
                for w in &e.warnings {
                    lines.push(LogLine {
                        kind: LogKind::Warn,
                        text: format!("WARNING: {w}"),
                    });
                }
                let (message, span) = annotate_error(&e, &self.source);
                lines.push(LogLine {
                    kind: LogKind::Error,
                    text: message.clone(),
                });
                self.error_span = span;
                self.error = Some(ScadError { message, ..e });
            }
        }
        self.console = lines;
    }

    fn refresh_schema_if_needed(&mut self) {
        if self.schema_dirty || self.schema_for != self.source {
            self.schema_refresh(false);
            self.schema_for = self.source.clone();
            self.schema_dirty = false;
        }
    }

    fn load_example(&mut self, index: usize, now: f64) {
        let Some(ex) = EXAMPLES.get(index) else {
            return;
        };
        self.source = ex.source.to_string();
        self.file_name = ex.file.to_string();
        self.extras.clear();
        self.selected_example = Some(index);
        self.last_seen_source = self.source.clone();
        self.schema_for = self.source.clone();
        self.schema_refresh(true);
        self.schema_dirty = false;
        self.last_edit_time = now;
        self.render_requested = true;
    }

    fn accept_files(&mut self, files: Vec<(String, Vec<u8>)>, now: f64) {
        if files.is_empty() {
            return;
        }
        let mut new_main: Option<(String, Vec<u8>)> = None;
        for (name, bytes) in files {
            if name.to_ascii_lowercase().ends_with(".scad") && new_main.is_none() {
                new_main = Some((name, bytes));
            } else {
                self.extras.retain(|e| e.name != name);
                self.extras.push(ExtraFile { name, bytes });
            }
        }
        if let Some((name, bytes)) = new_main {
            self.source = String::from_utf8_lossy(&bytes).into_owned();
            self.file_name = name;
            self.selected_example = None;
            self.last_seen_source = self.source.clone();
            self.schema_for.clear();
            self.schema_dirty = true;
            self.last_edit_time = now;
            self.render_requested = true;
        } else {
            // Only assets changed (e.g. an imported STL): re-render with them.
            self.last_edit_time = now;
            self.render_requested = true;
        }
    }

    fn set_toast(&mut self, now: f64, text: impl Into<String>, error: bool) {
        self.toast = Some(Toast {
            text: text.into(),
            until: now + 4.0,
            error,
        });
    }

    fn export_now(&mut self, fmt: ExportFormat, now: f64) {
        self.refresh_schema_if_needed();
        if self.rendered.is_none() || self.is_dirty() {
            self.do_render(now);
        }
        if self.error.is_some() || self.rendered.is_none() {
            let msg = self
                .error
                .as_ref()
                .map(|e| e.message.clone())
                .unwrap_or_else(|| "nothing rendered".into());
            self.set_toast(now, format!("Export failed: {msg}"), true);
            return;
        }
        let out = self.rendered.as_ref().expect("checked above");
        let stem = file_stem(&self.file_name);
        let (ext, filter, mime, label) = export_meta(fmt);
        let default_name = format!("{stem}.{ext}");
        match scadcraft_core::export::export(out, fmt, &stem) {
            Ok(bytes) => match io_bridge::save_export(&default_name, filter, ext, mime, &bytes) {
                Ok(path) => {
                    self.console.push(LogLine {
                        kind: LogKind::Ok,
                        text: format!("Exported {default_name} → {path}"),
                    });
                    self.set_toast(now, format!("Exported {default_name}"), false);
                }
                Err(e) if e.is_empty() => {} // dialog cancelled
                Err(e) => {
                    self.console.push(LogLine {
                        kind: LogKind::Error,
                        text: e.clone(),
                    });
                    self.set_toast(now, e, true);
                }
            },
            Err(e) => {
                self.console.push(LogLine {
                    kind: LogKind::Error,
                    text: e.message.clone(),
                });
                self.set_toast(now, e.message, true);
            }
        }
        let _ = label;
    }

    // -----------------------------------------------------------------
    // Frame
    // -----------------------------------------------------------------

    /// Paint and handle one frame. The host (native or web runner) owns the
    /// window, GL context and event loop.
    pub fn show(&mut self, root: &mut Ui) {
        let ctx = root.ctx().clone();
        let now = ctx.input(|i| i.time);

        #[cfg(target_arch = "wasm32")]
        if let Some(bridge) = self.web_bridge.as_mut() {
            bridge.set_ctx(&ctx);
            let events = bridge.take_events();
            for event in events {
                match event {
                    crate::web_bridge::Event::Open { name, bytes } => {
                        self.open_host_document(name.as_deref(), &bytes, now);
                    }
                }
            }
        }

        if self.hosted
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, Key::S))
        {
            self.host_save_requested = true;
        }

        // Drag-and-drop and asynchronously loaded browser files.
        let dropped = ctx.input(|i| i.raw.dropped_files.clone());
        let hovering_files = ctx.input(|i| !i.raw.hovered_files.is_empty());
        let mut loaded = io_bridge::take_async_files();
        let mut sync_loaded = Vec::new();
        io_bridge::read_dropped(dropped, &ctx, &mut sync_loaded);
        loaded.append(&mut sync_loaded);
        if !loaded.is_empty() {
            self.accept_files(loaded, now);
        }

        // Detect typing and refresh the customizer schema.
        if self.source != self.last_seen_source {
            self.last_seen_source = self.source.clone();
            self.last_edit_time = now;
            self.schema_dirty = true;
            self.refresh_schema_if_needed();
        }
        if self.schema_dirty {
            self.refresh_schema_if_needed();
        }
        if ctx.input(|i| i.modifiers.command && i.key_pressed(Key::Enter)) {
            self.render_requested = true;
        }
        if let Some(t) = &self.toast
            && now > t.until
        {
            self.toast = None;
        }

        self.topbar(root, now);
        self.editor_panel(root, now);
        self.viewer_panel(root, now);
        self.toast_overlay(&ctx);
        if hovering_files {
            self.drop_overlay(&ctx);
        }

        // Deferred actions that need `&mut self` outside UI closures.
        if let Some(fmt) = self.pending_export.take() {
            self.export_now(fmt, now);
            ctx.request_repaint();
        }
        if self.auto_render && self.is_dirty() {
            if now - self.last_edit_time > 0.38 {
                self.render_requested = true;
            } else {
                ctx.request_repaint_after(Duration::from_millis(120));
            }
        }
        if self.render_requested {
            self.render_requested = false;
            self.do_render(now);
            ctx.request_repaint();
        }

        #[cfg(target_arch = "wasm32")]
        {
            let bridge_save = self
                .web_bridge
                .as_ref()
                .map(|b| b.take_save_request())
                .unwrap_or(false);
            let want_save = self.host_save_requested || bridge_save;
            if want_save && self.hosted {
                self.host_save_requested = false;
                let name = self.file_name.clone();
                let bytes = self.source.as_bytes().to_vec();
                let mut error = None;
                if let Some(bridge) = self.web_bridge.as_ref() {
                    match bridge.post_save(&name, &bytes, false) {
                        Ok(()) => {
                            self.host_saved_source = self.source.clone();
                        }
                        Err(err) => error = Some(err),
                    }
                }
                if let Some(err) = error {
                    self.set_toast(now, format!("Save failed: {err}"), true);
                }
            }
            let dirty = self.host_dirty();
            if let Some(bridge) = self.web_bridge.as_mut() {
                bridge.post_dirty(dirty);
            }
        }
    }

    // -----------------------------------------------------------------
    // Top bar
    // -----------------------------------------------------------------

    fn topbar(&mut self, root: &mut Ui, now: f64) {
        let frame = Frame::new()
            .fill(Color32::from_rgb(12, 17, 24))
            .inner_margin(Margin::symmetric(16, 0));
        egui::Panel::top("scadcraft_topbar")
            .exact_size(58.0)
            .frame(frame)
            .show(root, |ui| {
                ui.horizontal_centered(|ui| {
                    // Brand mark.
                    let (logo_rect, _) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::hover());
                    paint_logo(ui, logo_rect);
                    ui.add_space(2.0);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 0.0;
                            ui.label(RichText::new("SCAD").size(18.0).strong().color(theme::TEXT));
                            ui.label(
                                RichText::new("Craft")
                                    .size(18.0)
                                    .strong()
                                    .color(theme::ACCENT),
                            );
                        });
                        ui.label(
                            RichText::new("OpenSCAD syntax · pure-Rust geometry · WebAssembly")
                                .size(10.5)
                                .color(theme::MUTED),
                        );
                    });

                    // Center controls: example picker, Render, Live.
                    let reserved = 230.0;
                    let center_width = 400.0;
                    let gap =
                        ((ui.available_width() - reserved - center_width) * 0.5).clamp(10.0, 140.0);
                    ui.add_space(gap);
                    let selected_text = self
                        .selected_example
                        .and_then(|i| EXAMPLES.get(i))
                        .map(|e| e.name)
                        .unwrap_or("Custom model");
                    let mut chosen: Option<usize> = None;
                    egui::ComboBox::from_id_salt("example_picker")
                        .selected_text(selected_text)
                        .width(185.0)
                        .show_ui(ui, |ui| {
                            for (i, ex) in EXAMPLES.iter().enumerate() {
                                if ui
                                    .selectable_label(self.selected_example == Some(i), ex.name)
                                    .clicked()
                                {
                                    chosen = Some(i);
                                    ui.close();
                                }
                            }
                        });
                    if let Some(i) = chosen {
                        self.load_example(i, now);
                    }

                    let render_clicked = ui
                        .add(theme::primary_button("Render"))
                        .on_hover_text("Render now (Ctrl/Cmd + Enter)")
                        .clicked();
                    if render_clicked {
                        self.render_requested = true;
                        ctx_request_repaint(ui);
                    }
                    ui.checkbox(&mut self.auto_render, "Live").on_hover_text(
                        "Re-render automatically while typing and adjusting parameters",
                    );

                    // Right-side actions.
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.hyperlink_to(
                            RichText::new("GitHub").color(theme::MUTED),
                            "https://github.com/tizbac/scadcraft",
                        );
                        if self.hosted
                            && ui
                                .add(theme::primary_button("Save"))
                                .on_hover_text("Save to the document in Files (Ctrl/Cmd + S)")
                                .clicked()
                        {
                            self.host_save_requested = true;
                        }
                        let export_text =
                            RichText::new("Export").color(Color32::from_rgb(207, 216, 228));
                        ui.menu_button(export_text, |ui| {
                            ui.set_min_width(210.0);
                            for (fmt, title, sub) in EXPORT_ITEMS {
                                let resp = ui.add(
                                    egui::Button::new(
                                        RichText::new(format!("{title}  ·  {sub}"))
                                            .size(12.5)
                                            .color(theme::TEXT),
                                    )
                                    .frame(false),
                                );
                                if resp.clicked() {
                                    self.pending_export = Some(*fmt);
                                    ui.close();
                                }
                            }
                        });
                    });
                });
            });
    }

    // -----------------------------------------------------------------
    // Left: editor, customizer, console
    // -----------------------------------------------------------------

    fn editor_panel(&mut self, root: &mut Ui, now: f64) {
        let panel_frame = Frame::new()
            .fill(theme::PANEL)
            .inner_margin(Margin::same(0));
        egui::Panel::left("scadcraft_editor_panel")
            .resizable(true)
            .default_size(560.0)
            .size_range(380.0..=900.0)
            .frame(panel_frame)
            .show(root, |ui| {
                self.editor_toolbar(ui, now);
                // Bottom panels first so the editor gets what is left.
                self.console_panel(ui);
                self.customizer_panel(ui, now);
                self.editor_canvas(ui);
            });
    }

    fn editor_toolbar(&mut self, ui: &mut Ui, now: f64) {
        let mut open_clicked = false;
        let mut add_clicked = false;
        let mut remove_extra: Option<usize> = None;
        let mut clear_extras = false;
        Frame::new()
            .fill(Color32::from_rgb(13, 19, 27))
            .inner_margin(Margin::symmetric(10, 6))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    // Active file tab.
                    Frame::new()
                        .fill(theme::PANEL)
                        .stroke(Stroke::new(1.0, theme::BORDER_SOFT))
                        .corner_radius(CornerRadius::same(7))
                        .inner_margin(Margin::symmetric(9, 4))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                let (dot, _) =
                                    ui.allocate_exact_size(vec2(7.0, 7.0), Sense::hover());
                                ui.painter().circle_filled(dot.center(), 3.2, theme::ACCENT);
                                ui.label(
                                    RichText::new(&self.file_name)
                                        .size(12.5)
                                        .strong()
                                        .color(theme::TEXT),
                                );
                            });
                        });

                    // Companion files.
                    let mut removed = None;
                    for (i, extra) in self.extras.iter().enumerate() {
                        Frame::new()
                            .fill(theme::PANEL_2)
                            .corner_radius(CornerRadius::same(6))
                            .inner_margin(Margin::symmetric(3, 2))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 3.0;
                                    ui.label(
                                        RichText::new(&extra.name)
                                            .font(theme::mono())
                                            .size(11.0)
                                            .color(theme::MUTED),
                                    );
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new("×").color(theme::FAINT),
                                            )
                                            .frame(false),
                                        )
                                        .clicked()
                                    {
                                        removed = Some(i);
                                    }
                                });
                            });
                    }
                    if let Some(i) = removed {
                        remove_extra = Some(i);
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if add_clicked_placeholder(ui) {
                            add_clicked = true;
                        }
                        if self.extras.len() > 1 || (!self.extras.is_empty() && !clear_extras) {
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("Clear assets")
                                            .size(11.0)
                                            .color(theme::FAINT),
                                    )
                                    .frame(false),
                                )
                                .on_hover_text("Remove all companion files")
                                .clicked()
                            {
                                clear_extras = true;
                            }
                        }
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Open…").size(12.0).color(theme::MUTED),
                                )
                                .frame(false),
                            )
                            .on_hover_text("Open .scad or asset files (or drop them on the window)")
                            .clicked()
                        {
                            open_clicked = true;
                        }
                    });
                });
            });

        if let Some(i) = remove_extra {
            self.extras.remove(i);
            self.last_edit_time = now;
            self.render_requested = self.auto_render;
        }
        if clear_extras {
            self.extras.clear();
            self.last_edit_time = now;
            self.render_requested = self.auto_render;
        }
        if open_clicked || add_clicked {
            let files = io_bridge::pick_files(ui.ctx());
            if !files.is_empty() {
                self.accept_files(files, now);
            }
        }
    }

    fn editor_canvas(&mut self, ui: &mut Ui) {
        let avail = ui.available_size();
        // The text widget is at least as tall as the visible editor area, so
        // clicking anywhere in the empty space below a short file still focuses
        // the editor; the enclosing scroll area handles longer files.
        let editor_min_height = (avail.y - 22.0).max(120.0);
        Frame::new()
            .fill(theme::EDITOR_BG)
            .inner_margin(Margin::symmetric(10, 8))
            .show(ui, |ui| {
                ui.set_min_size(vec2(avail.x - 20.0, avail.y - 16.0));
                ScrollArea::vertical()
                    .id_salt("scadcraft_editor_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let wrap_width = ui.available_width();
                        ui.set_min_width(wrap_width);
                        let mut layouter =
                            |ui: &Ui, text: &dyn TextBuffer, wrap: f32| -> Arc<egui::Galley> {
                                let job: LayoutJob = highlight::highlight(text.as_str(), wrap);
                                ui.ctx().fonts_mut(|f| f.layout_job(job))
                            };
                        ui.add(
                            TextEdit::multiline(&mut self.source)
                                .id_salt("scadcraft_editor")
                                .font(TextStyle::Monospace)
                                .code_editor()
                                .frame(egui::Frame::NONE)
                                .margin(Margin::same(0))
                                .desired_width(f32::INFINITY)
                                .min_size(vec2(wrap_width, editor_min_height))
                                .lock_focus(true)
                                .layouter(&mut layouter),
                        );
                    });
            });
    }

    fn console_panel(&mut self, ui: &mut Ui) {
        let mut clear = false;
        let frame = Frame::new()
            .fill(Color32::from_rgb(12, 17, 24))
            .inner_margin(Margin::symmetric(10, 4));
        egui::Panel::bottom("scadcraft_console")
            .resizable(true)
            .default_size(128.0)
            .size_range(64.0..=300.0)
            .frame(frame)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("CONSOLE")
                            .size(10.5)
                            .strong()
                            .color(theme::MUTED),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Clear").size(11.0).color(theme::FAINT),
                                )
                                .frame(false),
                            )
                            .clicked()
                        {
                            clear = true;
                        }
                    });
                });
                ScrollArea::vertical()
                    .id_salt("scadcraft_console_scroll")
                    .auto_shrink([false, false])
                    .stick_to_bottom(true)
                    .show(ui, |ui| {
                        for line in &self.console {
                            let (color, prefix) = match line.kind {
                                LogKind::Echo => (Color32::from_rgb(214, 226, 240), ""),
                                LogKind::Ok => (theme::MUTED, ""),
                                LogKind::Warn => (theme::WARN, "WARN  "),
                                LogKind::Error => (Color32::from_rgb(255, 144, 144), "ERROR "),
                                LogKind::Geometry => (Color32::from_rgb(255, 179, 138), "GEOM  "),
                            };
                            ui.add(
                                egui::Label::new(
                                    RichText::new(format!("{prefix}{}", line.text))
                                        .font(theme::mono())
                                        .size(12.0)
                                        .color(color),
                                )
                                .wrap(),
                            );
                        }
                    });
            });
        if clear {
            self.console.clear();
        }
    }

    fn customizer_panel(&mut self, ui: &mut Ui, now: f64) {
        if self.schema.is_empty() {
            return;
        }
        let open = self.customizer_open;
        let count = self.schema.len();
        let frame = Frame::new()
            .fill(Color32::from_rgb(14, 20, 28))
            .inner_margin(Margin::symmetric(10, 4));
        egui::Panel::bottom("scadcraft_customizer")
            .resizable(false)
            .exact_size(if open { 212.0 } else { 32.0 })
            .frame(frame)
            .show(ui, |ui| {
                let mut toggle = false;
                ui.horizontal(|ui| {
                    let arrow = if open { "-" } else { "+" };
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(format!("{arrow}  CUSTOMIZER"))
                                    .size(10.5)
                                    .strong()
                                    .color(theme::MUTED),
                            )
                            .frame(false),
                        )
                        .clicked()
                    {
                        toggle = true;
                    }
                    Frame::new()
                        .fill(theme::PANEL_3)
                        .corner_radius(CornerRadius::same(99))
                        .inner_margin(Margin::symmetric(7, 1))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(count.to_string())
                                    .size(10.0)
                                    .color(theme::MUTED),
                            );
                        });
                });
                if toggle {
                    self.customizer_open = !open;
                }
                if !open {
                    return;
                }
                let params = self.schema.clone();
                let mut changed_param: Option<(String, String)> = None;
                ScrollArea::vertical()
                    .id_salt("scadcraft_customizer_scroll")
                    .auto_shrink([false, true])
                    .max_height(166.0)
                    .show(ui, |ui| {
                        egui::Grid::new("scadcraft_customizer_grid")
                            .num_columns(2)
                            .spacing([16.0, 8.0])
                            .show(ui, |ui| {
                                for p in &params {
                                    let current = self
                                        .overrides
                                        .get(&p.name)
                                        .map(|s| s.raw.clone())
                                        .unwrap_or_else(|| literal_from_json(&p.value));
                                    ui.allocate_ui_with_layout(
                                        vec2(150.0, 38.0),
                                        Layout::top_down(Align::Min),
                                        |ui| {
                                            ui.spacing_mut().item_spacing.y = 1.0;
                                            ui.set_max_width(150.0);
                                            ui.label(
                                                RichText::new(&p.name)
                                                    .size(12.0)
                                                    .strong()
                                                    .color(Color32::from_rgb(198, 210, 226)),
                                            );
                                            if let Some(desc) = &p.description {
                                                ui.add(
                                                    egui::Label::new(
                                                        RichText::new(desc)
                                                            .size(10.5)
                                                            .color(theme::FAINT),
                                                    )
                                                    .truncate(),
                                                )
                                                .on_hover_text(desc);
                                            }
                                        },
                                    );
                                    ui.allocate_ui_with_layout(
                                        vec2(ui.available_width(), 38.0),
                                        Layout::left_to_right(Align::Center),
                                        |ui| {
                                            ui.spacing_mut().slider_width =
                                                (ui.available_width() - 62.0).clamp(120.0, 240.0);
                                            if let Some(new_raw) = param_control(ui, p, &current) {
                                                changed_param = Some((p.name.clone(), new_raw));
                                            }
                                        },
                                    );
                                    ui.end_row();
                                }
                            });
                    });
                if let Some((name, raw)) = changed_param {
                    if let Some(state) = self.overrides.get_mut(&name) {
                        state.raw = raw;
                    }
                    self.last_edit_time = now;
                    ui.ctx().request_repaint_after(Duration::from_millis(380));
                }
            });
    }

    // -----------------------------------------------------------------
    // Right: 3D viewer with overlays
    // -----------------------------------------------------------------

    fn viewer_panel(&mut self, root: &mut Ui, now: f64) {
        let frame = Frame::new().fill(theme::BG).inner_margin(Margin::same(10));
        egui::CentralPanel::default().frame(frame).show(root, |ui| {
            let avail = ui.available_size();
            let (rect, _) = ui.allocate_exact_size(avail, Sense::hover());
            ui.painter()
                .rect_filled(rect, CornerRadius::same(12), Color32::from_rgb(8, 11, 16));
            let inner = rect.shrink(1.0);
            self.viewer.paint(ui, inner);
            // Subtle border drawn after the callback so it frames the 3D scene.
            ui.painter().rect_stroke(
                rect,
                CornerRadius::same(12),
                Stroke::new(1.0, theme::BORDER_SOFT),
                StrokeKind::Inside,
            );

            self.viewer_stats_overlay(ui, inner, now);
            self.viewer_badges(ui, inner);
            self.viewer_toolbar(ui, inner, now);
            self.viewer_empty_or_error(ui, inner);

            // Bottom-right hint.
            ui.painter().text(
                pos2(inner.right() - 12.0, inner.bottom() - 16.0),
                Align2::RIGHT_BOTTOM,
                "Drag to orbit · Right-drag to pan · Scroll to zoom",
                FontId::proportional(11.0),
                theme::FAINT,
            );
        });
    }

    fn viewer_stats_overlay(&mut self, ui: &mut Ui, rect: Rect, _now: f64) {
        let overlay = Rect::from_min_size(
            rect.min + vec2(12.0, 12.0),
            vec2((rect.width() - 24.0).max(10.0), 48.0),
        );
        ui.scope_builder(
            UiBuilder::new()
                .max_rect(overlay)
                .layout(Layout::left_to_right(Align::Min)),
            |ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 0.0);
                let Some(out) = &self.rendered else {
                    stat_card(ui, "Triangles", "—");
                    stat_card(ui, "Volume", "—");
                    stat_card(ui, "Bounding box", "—");
                    stat_card(ui, "Render", "—");
                    return;
                };
                let s = &out.stats;
                // Triangles / volume / area are clickable to switch the primary metric.
                let tri_resp = stat_card(ui, "Triangles", &s.triangles.to_string());
                if tri_resp.clicked() {
                    self.stat_tab = StatsTab::Triangles;
                }
                let vol_resp = stat_card(ui, "Volume", &format!("{} mm³", fmt_num(s.volume, 2)));
                if vol_resp.clicked() {
                    self.stat_tab = StatsTab::Volume;
                }
                let area_resp = stat_card(ui, "Area", &format!("{} mm²", fmt_num(s.area, 2)));
                if area_resp.clicked() {
                    self.stat_tab = StatsTab::Area;
                }
                let bbox_text = match s.bbox {
                    Some((lo, hi)) => format!(
                        "{} × {} × {}",
                        fmt_num(hi[0] - lo[0], 2),
                        fmt_num(hi[1] - lo[1], 2),
                        fmt_num(hi[2] - lo[2], 2)
                    ),
                    None => "—".into(),
                };
                stat_card(ui, "Bounding box", &bbox_text);
                stat_card(ui, "Render", &format!("{:.1} ms", self.last_render_ms));
                let _ = self.stat_tab;
            },
        );
    }

    fn viewer_badges(&mut self, ui: &mut Ui, rect: Rect) {
        let Some(out) = &self.rendered else { return };
        let mut badges: Vec<(String, Color32, Color32)> = Vec::new();
        if out.is_2d {
            badges.push((
                "2D PROFILE".into(),
                theme::TEAL,
                Color32::from_rgba_unmultiplied(79, 209, 197, 28),
            ));
        }
        if out.colored {
            badges.push((
                "COLORED".into(),
                theme::BLUE,
                Color32::from_rgba_unmultiplied(124, 183, 255, 28),
            ));
        }
        if !out.geom_errors.is_empty() {
            badges.push((
                "APPROXIMATE".into(),
                theme::WARN,
                Color32::from_rgba_unmultiplied(255, 210, 122, 28),
            ));
        }
        if badges.is_empty() {
            return;
        }
        let overlay = Rect::from_min_size(
            pos2(rect.right() - 162.0, rect.top() + 12.0),
            vec2(150.0, 26.0 * badges.len() as f32 + 4.0),
        );
        ui.scope_builder(
            UiBuilder::new()
                .max_rect(overlay)
                .layout(Layout::top_down(Align::Max)),
            |ui| {
                ui.spacing_mut().item_spacing.y = 5.0;
                for (text, fg, bg) in badges {
                    Frame::new()
                        .fill(bg)
                        .stroke(Stroke::new(1.0, fg.gamma_multiply(0.55)))
                        .corner_radius(CornerRadius::same(99))
                        .inner_margin(Margin::symmetric(9, 4))
                        .show(ui, |ui| {
                            ui.label(RichText::new(text).size(10.0).strong().color(fg));
                        });
                }
            },
        );
    }

    fn viewer_toolbar(&mut self, ui: &mut Ui, rect: Rect, _now: f64) {
        let overlay = Rect::from_min_size(
            pos2(rect.left() + 12.0, rect.bottom() - 46.0),
            vec2(300.0, 34.0),
        );
        ui.scope_builder(
            UiBuilder::new()
                .max_rect(overlay)
                .layout(Layout::left_to_right(Align::Center)),
            |ui| {
                Frame::new()
                    .fill(Color32::from_rgba_unmultiplied(12, 17, 24, 190))
                    .stroke(Stroke::new(
                        1.0,
                        Color32::from_rgba_unmultiplied(52, 68, 90, 150),
                    ))
                    .corner_radius(CornerRadius::same(9))
                    .inner_margin(Margin::symmetric(5, 4))
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.x = 3.0;
                        if tool_button(ui, "Fit", false) || tool_button(ui, "Reset", false) {
                            self.viewer.fit();
                        }
                        if tool_button(ui, "Wireframe", self.viewer.wireframe) {
                            self.viewer.wireframe = !self.viewer.wireframe;
                        }
                        if tool_button(ui, "Grid", self.viewer.show_grid) {
                            self.viewer.show_grid = !self.viewer.show_grid;
                        }
                    });
            },
        );
    }

    fn viewer_empty_or_error(&mut self, ui: &mut Ui, rect: Rect) {
        if let Some(err) = &self.error {
            let banner = Rect::from_center_size(
                rect.center(),
                vec2((rect.width() - 48.0).clamp(240.0, 600.0), 150.0),
            );
            ui.scope_builder(UiBuilder::new().max_rect(banner), |ui| {
                Frame::new()
                    .fill(Color32::from_rgba_unmultiplied(34, 15, 18, 242))
                    .stroke(Stroke::new(
                        1.0,
                        Color32::from_rgba_unmultiplied(255, 107, 107, 120),
                    ))
                    .corner_radius(CornerRadius::same(12))
                    .inner_margin(Margin::symmetric(16, 12))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new("Render failed")
                                .size(13.0)
                                .strong()
                                .color(Color32::from_rgb(255, 155, 155)),
                        );
                        ui.add_space(3.0);
                        ScrollArea::vertical()
                            .id_salt("error_scroll")
                            .max_height(96.0)
                            .show(ui, |ui| {
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(&err.message)
                                            .font(FontId::monospace(12.0))
                                            .color(Color32::from_rgb(255, 213, 213)),
                                    )
                                    .wrap(),
                                );
                            });
                    });
            });
            return;
        }
        let empty = self
            .rendered
            .as_ref()
            .map(|r| r.stats.triangles == 0)
            .unwrap_or(true);
        if empty {
            let painter = ui.painter_at(rect);
            let c = rect.center();
            // A wireframe isometric cube marks the empty viewport (drawn, not a
            // font glyph, so it never depends on the bundled font's coverage).
            let top = c + vec2(0.0, -36.0);
            let s = 17.0;
            let stroke = Stroke::new(2.0, Color32::from_rgb(58, 76, 100));
            let ring: Vec<egui::Pos2> = (0..6)
                .map(|i| {
                    let a = std::f32::consts::FRAC_PI_6 + i as f32 * std::f32::consts::FRAC_PI_3;
                    top + vec2(s * a.cos(), s * a.sin())
                })
                .collect();
            let center = top + vec2(0.0, 2.0);
            for i in 0..6 {
                painter.line_segment([ring[i], ring[(i + 1) % 6]], stroke);
                if i % 2 == 0 {
                    painter.line_segment([center, ring[i]], stroke);
                }
            }
            painter.text(
                c + vec2(0.0, 6.0),
                Align2::CENTER_CENTER,
                "Nothing to display yet",
                FontId::proportional(14.0),
                Color32::from_rgb(184, 198, 216),
            );
            painter.text(
                c + vec2(0.0, 26.0),
                Align2::CENTER_CENTER,
                "Edit the model and press Render, or choose an example.",
                FontId::proportional(12.0),
                theme::MUTED,
            );
        }
    }

    fn toast_overlay(&mut self, ctx: &egui::Context) {
        let Some(t) = &self.toast else { return };
        let (fill, stroke, color) = if t.error {
            (
                Color32::from_rgb(46, 22, 25),
                Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 107, 107, 150)),
                Color32::from_rgb(255, 192, 192),
            )
        } else {
            (
                Color32::from_rgb(27, 38, 53),
                Stroke::new(1.0, Color32::from_rgb(54, 72, 95)),
                theme::TEXT,
            )
        };
        egui::Area::new(Id::unique("scadcraft_toast"))
            .order(Order::Tooltip)
            .anchor(Align2::CENTER_BOTTOM, [0.0, -24.0])
            .interactable(false)
            .show(ctx, |ui| {
                Frame::new()
                    .fill(fill)
                    .stroke(stroke)
                    .corner_radius(CornerRadius::same(99))
                    .inner_margin(Margin::symmetric(16, 8))
                    .show(ui, |ui| {
                        ui.label(RichText::new(&t.text).size(13.0).color(color));
                    });
            });
    }

    fn drop_overlay(&self, ctx: &egui::Context) {
        egui::Area::new(Id::unique("scadcraft_drop"))
            .order(Order::Foreground)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .interactable(false)
            .show(ctx, |ui| {
                Frame::new()
                    .fill(Color32::from_rgba_unmultiplied(15, 22, 32, 242))
                    .stroke(Stroke::new(1.5, theme::ACCENT))
                    .corner_radius(CornerRadius::same(14))
                    .inner_margin(Margin::symmetric(28, 20))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new("Drop files to open")
                                .size(16.0)
                                .strong()
                                .color(theme::ACCENT),
                        );
                        ui.label(
                            RichText::new(
                                "A .scad becomes the active model; other files join its assets.",
                            )
                            .size(12.0)
                            .color(theme::MUTED),
                        );
                    });
            });
    }
}

impl Default for ScadcraftApp {
    fn default() -> Self {
        Self::new()
    }
}

// ---------------------------------------------------------------------------
// Widgets and helpers
// ---------------------------------------------------------------------------

fn add_clicked_placeholder(ui: &mut Ui) -> bool {
    ui.add(egui::Button::new(RichText::new("+ Files").size(12.0).color(theme::MUTED)).frame(false))
        .on_hover_text("Add companion files for include / use / import")
        .clicked()
}

fn ctx_request_repaint(ui: &Ui) {
    ui.ctx().request_repaint();
}

fn paint_logo(ui: &mut Ui, rect: Rect) {
    let c = rect.center();
    let r = 13.0f32;
    let pts: Vec<egui::Pos2> = (0..6)
        .map(|i| {
            let a = std::f32::consts::FRAC_PI_6 + i as f32 * std::f32::consts::FRAC_PI_3;
            pos2(c.x + r * a.cos(), c.y + r * a.sin())
        })
        .collect();
    let painter = ui.painter();
    painter.add(egui::Shape::convex_polygon(
        pts.clone(),
        theme::ACCENT,
        Stroke::NONE,
    ));
    let dark = Color32::from_rgb(13, 17, 23);
    let stroke = Stroke::new(1.5, dark);
    // Hexagon "cube" edges: centre to alternating vertices plus the top/bottom chords.
    for i in [0usize, 2, 4] {
        painter.line_segment([c, pts[i]], stroke);
    }
    painter.line_segment([pts[1], pts[3]], stroke);
    painter.line_segment([pts[3], pts[5]], stroke);
    painter.line_segment([pts[5], pts[1]], stroke);
}

fn stat_card(ui: &mut Ui, label: &str, value: &str) -> Response {
    theme::card_frame()
        .show(ui, |ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing = vec2(0.0, 1.0);
                ui.label(
                    RichText::new(label.to_uppercase())
                        .size(9.0)
                        .strong()
                        .color(theme::FAINT),
                );
                ui.label(
                    RichText::new(value)
                        .font(FontId::monospace(12.5))
                        .strong()
                        .color(Color32::from_rgb(237, 243, 250)),
                );
            });
        })
        .response
}

fn tool_button(ui: &mut Ui, label: &str, active: bool) -> bool {
    let color = if active { theme::ACCENT } else { theme::MUTED };
    let fill = if active {
        Color32::from_rgba_unmultiplied(245, 185, 66, 40)
    } else {
        Color32::TRANSPARENT
    };
    ui.add(
        egui::Button::new(RichText::new(label).size(11.5).strong().color(color))
            .fill(fill)
            .stroke(Stroke::NONE)
            .corner_radius(CornerRadius::same(6))
            .min_size(vec2(0.0, 24.0)),
    )
    .clicked()
}

fn literal_from_json(v: &Value) -> String {
    match v {
        Value::String(s) => serde_json::to_string(s).unwrap_or_else(|_| "\"\"".into()),
        Value::Number(n) => n.to_string(),
        Value::Bool(b) => b.to_string(),
        Value::Array(items) => {
            let nums: Vec<String> = items
                .iter()
                .filter_map(|x| x.as_f64().map(|n| n.to_string()))
                .collect();
            format!("[{}]", nums.join(","))
        }
        _ => "0".into(),
    }
}

fn normalize_literal(raw: &str) -> String {
    match scadcraft_core::parse_value_expr(raw) {
        Some(scadcraft_core::Value::Number(n)) => format_num(n, 0.000001),
        Some(scadcraft_core::Value::Bool(b)) => b.to_string(),
        Some(scadcraft_core::Value::Str(s)) => serde_json::to_string(&s).unwrap_or_default(),
        Some(other) => format!("{other:?}"),
        None => raw.trim().to_string(),
    }
}

fn format_num(v: f64, step: f64) -> String {
    if !v.is_finite() {
        return "0".into();
    }
    let decimals = if step >= 1.0 {
        0
    } else {
        (-step.log10().floor()).clamp(0.0, 6.0) as usize
    };
    let mut s = format!("{v:.decimals$}");
    if s.contains('.') {
        while s.ends_with('0') {
            s.pop();
        }
        if s.ends_with('.') {
            s.pop();
        }
    }
    if s == "-0" { "0".into() } else { s }
}

fn fmt_num(v: f64, max_decimals: usize) -> String {
    if !v.is_finite() {
        return "—".into();
    }
    let mut s = format!("{v:.max_decimals$}");
    if s.contains('.') {
        while s.ends_with('0') {
            s.pop();
        }
        if s.ends_with('.') {
            s.pop();
        }
    }
    if s == "-0" { "0".into() } else { s }
}

/// Draw the editor control for one customizer parameter. Returns `Some(new_literal)`
/// when the user changed it.
fn param_control(ui: &mut Ui, p: &ParamDef, current_raw: &str) -> Option<String> {
    let kind = p.control.kind.as_str();
    match kind {
        "slider" => {
            let min = p.control.min.unwrap_or(0.0);
            let max = p.control.max.unwrap_or(100.0);
            let step = p
                .control
                .step
                .unwrap_or_else(|| ((max - min).abs() / 100.0).max(0.01));
            let raw_v = current_raw
                .parse::<f64>()
                .unwrap_or(0.0)
                .clamp(min.min(max), max.max(min));
            let mut v = raw_v;
            let mut changed = false;
            let mut shown = raw_v;
            ui.horizontal(|ui| {
                // No `.step_by()`: egui snaps the model value to the step grid as
                // soon as the slider is shown, which would display (and later
                // render) 48.1 for a literal `depth = 48`. Snap only on change.
                if ui
                    .add(egui::Slider::new(&mut v, min..=max).show_value(false))
                    .changed()
                {
                    let snapped = if step > 0.0 {
                        min + ((v - min) / step).round() * step
                    } else {
                        v
                    };
                    shown = snapped.clamp(min.min(max), max.max(min));
                    changed = true;
                }
                ui.label(
                    RichText::new(format_num(shown, step))
                        .font(theme::mono())
                        .size(12.0)
                        .color(theme::ACCENT),
                );
            });
            changed.then(|| format_num(shown, step))
        }
        "number" => {
            let mut v = current_raw.parse::<f64>().unwrap_or(0.0);
            let resp = ui.add(egui::DragValue::new(&mut v).speed(0.25).max_decimals(6));
            resp.changed().then(|| format_num(v, 0.000001))
        }
        "checkbox" => {
            let mut b = current_raw.trim() == "true";
            let resp = ui.checkbox(&mut b, "");
            resp.changed().then(|| b.to_string())
        }
        "text" => {
            let mut s: String = serde_json::from_str::<String>(current_raw)
                .unwrap_or_else(|_| current_raw.trim_matches('"').to_string());
            let resp = ui.add(egui::TextEdit::singleline(&mut s).desired_width(f32::INFINITY));
            resp.changed()
                .then(|| serde_json::to_string(&s).unwrap_or_else(|_| "\"\"".into()))
        }
        "dropdown" => {
            let options = p.control.options.as_deref().unwrap_or(&[]);
            let current_norm = normalize_literal(current_raw);
            let selected = options
                .iter()
                .find(|o| normalize_literal(&literal_from_json(&o.value)) == current_norm)
                .map(|o| o.label.clone())
                .unwrap_or_else(|| current_raw.to_string());
            let mut chosen: Option<String> = None;
            egui::ComboBox::from_id_salt(("scadcraft_dd", &p.name))
                .selected_text(selected)
                .width(170.0)
                .show_ui(ui, |ui| {
                    for opt in options {
                        let lit = literal_from_json(&opt.value);
                        let is_sel = normalize_literal(&lit) == current_norm;
                        if ui.selectable_label(is_sel, &opt.label).clicked() {
                            chosen = Some(lit);
                            ui.close();
                        }
                    }
                });
            chosen
        }
        "vector" => {
            let mut values: Vec<f64> =
                serde_json::from_str::<Vec<f64>>(current_raw).unwrap_or_default();
            let want = p.control.length.unwrap_or(values.len().max(1));
            while values.len() < want {
                values.push(0.0);
            }
            values.truncate(want);
            let mut changed = false;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                for v in &mut values {
                    if ui
                        .add(egui::DragValue::new(v).speed(0.2).max_decimals(4))
                        .changed()
                    {
                        changed = true;
                    }
                }
            });
            changed.then(|| {
                format!(
                    "[{}]",
                    values
                        .iter()
                        .map(|v| format_num(*v, 0.0001))
                        .collect::<Vec<_>>()
                        .join(",")
                )
            })
        }
        _ => {
            let mut s = current_raw.to_string();
            let resp = ui.add(egui::TextEdit::singleline(&mut s).desired_width(f32::INFINITY));
            resp.changed().then_some(s)
        }
    }
}

fn file_stem(name: &str) -> String {
    let base = name.rsplit(['/', '\\']).next().unwrap_or(name);
    base.strip_suffix(".scad")
        .or_else(|| base.rsplit_once('.').map(|(s, _)| s))
        .unwrap_or(base)
        .to_string()
}

const EXPORT_ITEMS: &[(ExportFormat, &str, &str)] = &[
    (ExportFormat::StlBinary, "STL", "binary · 3D print"),
    (ExportFormat::StlAscii, "STL (ASCII)", "text STL"),
    (ExportFormat::Obj, "OBJ", "Wavefront mesh"),
    (ExportFormat::ThreeMf, "3MF", "3D Manufacturing Format"),
    (ExportFormat::Off, "OFF", "object file format"),
    (ExportFormat::Wrl, "WRL", "VRML 2.0 scene"),
    (ExportFormat::Amf, "AMF", "additive manufacturing"),
    (ExportFormat::Svg, "SVG", "2D profile"),
    (ExportFormat::Dxf, "DXF", "2D CAD profile"),
    (ExportFormat::Pdf, "PDF", "2D vector"),
    (ExportFormat::Csg, "CSG", "OpenSCAD CSG tree"),
    (ExportFormat::Echo, "Echo", "console output"),
];

fn export_meta(fmt: ExportFormat) -> (&'static str, &'static str, &'static str, &'static str) {
    match fmt {
        ExportFormat::StlBinary => ("stl", "STL model", "model/stl", "STL"),
        ExportFormat::StlAscii => ("stl", "STL model (ASCII)", "model/stl", "STL (ASCII)"),
        ExportFormat::Off => ("off", "OFF model", "text/plain", "OFF"),
        ExportFormat::Obj => ("obj", "OBJ model", "text/plain", "OBJ"),
        ExportFormat::ThreeMf => ("3mf", "3MF model", "model/3mf", "3MF"),
        ExportFormat::Amf => ("amf", "AMF model", "application/x-amf", "AMF"),
        ExportFormat::Wrl => ("wrl", "VRML scene", "model/vrml", "WRL"),
        ExportFormat::Svg => ("svg", "SVG image", "image/svg+xml", "SVG"),
        ExportFormat::Dxf => ("dxf", "DXF drawing", "image/vnd.dxf", "DXF"),
        ExportFormat::Pdf => ("pdf", "PDF document", "application/pdf", "PDF"),
        ExportFormat::Csg => ("csg", "OpenSCAD CSG tree", "text/plain", "CSG"),
        ExportFormat::Echo => ("echo.txt", "Echo output", "text/plain", "Echo"),
    }
}

/// Prefix an error message with `line L, col C` when its diagnostic carries a span.
fn annotate_error(err: &ScadError, source: &str) -> (String, Option<std::ops::Range<usize>>) {
    let diags: Vec<Value> = serde_json::from_str(&err.diagnostics).unwrap_or_default();
    let error = diags
        .iter()
        .find(|d| d.get("severity").and_then(Value::as_str) == Some("error"));
    let Some(d) = error else {
        return (err.message.clone(), None);
    };
    let start = d.get("start").and_then(Value::as_i64).unwrap_or(-1);
    let end = d.get("end").and_then(Value::as_i64).unwrap_or(-1);
    if start < 0 {
        return (err.message.clone(), None);
    }
    let start = (start as usize).min(source.len());
    let end = if end > start as i64 {
        (end as usize).min(source.len())
    } else {
        start
    };
    let (line, col) = line_col(source, start);
    let message = if err.message.contains("line ") {
        err.message.clone()
    } else {
        format!("{} (line {line}, col {col})", err.message)
    };
    (message, Some(start..end))
}

fn line_col(source: &str, byte_offset: usize) -> (usize, usize) {
    let mut line = 1usize;
    let mut col = 1usize;
    for (i, ch) in source.char_indices() {
        if i >= byte_offset {
            break;
        }
        if ch == '\n' {
            line += 1;
            col = 1;
        } else {
            col += 1;
        }
    }
    (line, col)
}
