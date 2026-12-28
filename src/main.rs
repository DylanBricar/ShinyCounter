#![cfg_attr(
    all(not(debug_assertions), target_os = "windows"),
    windows_subsystem = "windows"
)]

mod app;
mod icon;
mod theme;

use eframe::egui;
use shiny_counter::i18n;
use shiny_counter::storage::{self, InstanceLock};

fn main() -> eframe::Result<()> {
    // Held until the process ends.
    let instance_lock = storage::lock_instance();
    if matches!(instance_lock, InstanceLock::AlreadyRunning) {
        app::show_error_dialog(i18n::strings(storage::saved_language()).already_running);
        return Ok(());
    }
    let loaded = storage::load();

    let icon_size = icon::size();
    let icon_data = egui::IconData {
        rgba: icon::rgba(),
        width: icon_size,
        height: icon_size,
    };

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1180.0, 820.0])
            .with_min_inner_size([900.0, 580.0])
            .with_title("Shiny Counter")
            .with_icon(icon_data),
        ..Default::default()
    };

    eframe::run_native(
        "Shiny Counter",
        options,
        Box::new(|_cc| Ok(Box::new(app::ShinyApp::new(loaded)))),
    )
}
