//! SCADCraft in the browser.
//!
//! This crate is only the eframe web runner: it mounts the same
//! [`scadcraft_ui::ScadcraftApp`] used by the desktop application on a canvas
//! through `eframe::WebRunner` with the glow (WebGL2) backend.

#[cfg(target_arch = "wasm32")]
mod web {
    use eframe::egui;
    use scadcraft_ui::ScadcraftApp;
    use wasm_bindgen::JsCast;
    use wasm_bindgen::prelude::*;

    struct WebApp(ScadcraftApp);

    impl eframe::App for WebApp {
        fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
            self.0.show(ui);
        }

        fn as_any_mut(&mut self) -> Option<&mut dyn std::any::Any> {
            Some(&mut *self)
        }
    }

    const CANVAS_ID: &str = "scadcraft_canvas";

    #[wasm_bindgen(start)]
    pub fn start() {
        console_error_panic_hook::set_once();
        eframe::WebLogger::init(log::LevelFilter::Info).ok();

        wasm_bindgen_futures::spawn_local(async {
            let Some(window) = web_sys::window() else {
                return;
            };
            let Some(document) = window.document() else {
                return;
            };
            let Some(canvas) = document
                .get_element_by_id(CANVAS_ID)
                .and_then(|e| e.dyn_into::<web_sys::HtmlCanvasElement>().ok())
            else {
                log::error!("SCADCraft: missing <canvas id=\"{CANVAS_ID}\">");
                return;
            };

            let mut options = eframe::WebOptions::default();
            options.renderer = eframe::Renderer::Glow;
            options.depth_buffer = 24;

            let creator: eframe::AppCreator<'static> = Box::new(|cc| {
                scadcraft_ui::apply_theme(&cc.egui_ctx);
                Ok(Box::new(WebApp(ScadcraftApp::new())))
            });

            if let Err(err) = eframe::WebRunner::new()
                .start(canvas, options, creator)
                .await
            {
                log::error!("SCADCraft: failed to start: {err:?}");
            }
        });
    }
}
