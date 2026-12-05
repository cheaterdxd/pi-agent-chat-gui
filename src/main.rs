#![cfg_attr(all(not(debug_assertions), not(test)), windows_subsystem = "windows")]

mod app;
mod demo;
mod file_search;
mod image_paste;
mod pi;
mod session_discovery;
mod single_instance;
mod theme;
mod workspace;

fn main() -> eframe::Result {
    // Keep this guard until eframe (and the owned PI state) has shut down.
    // Secondary launches return before constructing a window or backend.
    let instance = single_instance::acquire().map_err(|error| {
        single_instance::show_startup_error(&error);
        eframe::Error::AppCreation(Box::new(error))
    })?;
    let Some(instance) = instance else {
        return Ok(());
    };
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("PI GUI — PI RPC")
            .with_inner_size([1440.0, 940.0])
            .with_min_inner_size([960.0, 680.0]),
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    eframe::run_native(
        "PI GUI",
        options,
        Box::new(|cc| {
            let registration = instance.register_window(cc)?;
            theme::load_font(&cc.egui_ctx);
            let app = if std::env::args().any(|arg| arg == "--demo") {
                app::HarnessApp::new(&cc.egui_ctx)
            } else {
                app::HarnessApp::live(&cc.egui_ctx).with_workspace_directory(
                    &cc.egui_ctx,
                    workspace::data_directory(&std::env::args().collect::<Vec<_>>()),
                )
            };
            Ok(Box::new(app.with_window_registration(registration)))
        }),
    )
}
