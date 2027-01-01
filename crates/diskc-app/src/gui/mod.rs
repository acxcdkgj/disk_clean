//! The desktop window (eframe/egui): the same screens as the WPF build.

mod app;
mod shots;
mod theme;

use eframe::egui;

/// Opens the window. `--demo` shows sample data, `--shots <dir>` (with optional `--live`) walks
/// through the UI and saves screenshots. Returns the process exit code.
pub fn run(args: Vec<String>) -> i32 {
    let flag = |name: &str| args.iter().any(|a| a.eq_ignore_ascii_case(name));
    let shots_index = args.iter().position(|a| a.eq_ignore_ascii_case("--shots"));
    let live = flag("--live");
    let shots_dir = shots_index.and_then(|i| args.get(i + 1)).map(std::path::PathBuf::from);
    let demo = flag("--demo") || (shots_index.is_some() && !live);

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("DiskClean 磁盘清理")
            .with_inner_size([1040.0, 760.0])
            .with_min_inner_size([880.0, 640.0])
            .with_app_id("DiskClean"),
        renderer: eframe::Renderer::Glow,
        centered: true,
        ..Default::default()
    };

    let result = eframe::run_native(
        "DiskClean 磁盘清理",
        options,
        Box::new(move |cc| Ok(Box::new(app::DiskcApp::new(cc, demo, shots_dir, live)))),
    );
    match result {
        Ok(()) => 0,
        Err(e) => {
            diskc_core::crash::write(&format!("无法打开窗口：{e}"), None);
            1
        }
    }
}
