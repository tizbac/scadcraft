//! SCADCraft desktop runner. The entire interface lives in `scadcraft-ui`,
//! shared byte-for-byte with the browser build.

use eframe::egui;
use scadcraft_ui::ScadcraftApp;

struct DesktopApp(ScadcraftApp);

impl eframe::App for DesktopApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.0.show(ui);
    }

    fn on_exit(&mut self, gl: Option<&glow::Context>) {
        self.0.destroy(gl);
    }
}

fn main() -> eframe::Result {
    // Optional positional argument: a .scad file to open.
    let initial = std::env::args()
        .skip(1)
        .find(|a| !a.starts_with('-'))
        .and_then(|path| {
            let source = std::fs::read_to_string(&path).ok()?;
            let name = std::path::Path::new(&path)
                .file_name()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| "model.scad".into());
            Some((name, source))
        });

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("SCADCraft")
            .with_inner_size([1320.0, 840.0])
            .with_min_inner_size([920.0, 600.0]),
        renderer: eframe::Renderer::Glow,
        depth_buffer: 24,
        multisampling: 4,
        centered: true,
        ..Default::default()
    };

    eframe::run_native(
        "SCADCraft",
        options,
        Box::new(move |cc| {
            scadcraft_ui::apply_theme(&cc.egui_ctx);
            let app = match initial {
                Some((name, source)) => ScadcraftApp::with_document(name, source),
                None => ScadcraftApp::new(),
            };
            Ok(Box::new(DesktopApp(app)))
        }),
    )
}
