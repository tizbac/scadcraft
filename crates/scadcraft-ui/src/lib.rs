//! SCADCraft's shared egui front end.
//!
//! Native desktop (`apps/scadcraft`) and web (`apps/scadcraft-web`) both wrap
//! [`ScadcraftApp`] in `eframe`, so they share the same window chrome, editor
//! with OpenSCAD syntax highlighting, customizer, console, 3D viewport and
//! export workflow — exactly one UI, two runners.
//!
//! The crate is deliberately free of any `eframe` dependency; the runners only
//! forward `eframe::App::ui` to [`ScadcraftApp::show`] and `on_exit` to
//! [`ScadcraftApp::destroy`].

pub mod app;
pub mod examples;
pub mod glview;
pub mod highlight;
pub mod io_bridge;
pub mod theme;
#[cfg(target_arch = "wasm32")]
pub mod web_bridge;

pub use app::ScadcraftApp;

/// Install the SCADCraft palette and text styles on an egui context.
pub fn apply_theme(ctx: &egui::Context) {
    theme::apply(ctx);
}

/// Human-readable application identity for titles and About boxes.
pub const APP_NAME: &str = "SCADCraft";
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const REPOSITORY_URL: &str = "https://github.com/tizbac/scadcraft";
