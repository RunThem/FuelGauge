//! FuelGauge —— 桌面悬浮窗：OpenCode Go 用量 + DeepSeek 余额
// Windows release 构建下隐藏控制台窗口
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod config;
mod fetchers;
mod poller;
mod ui;

use eframe::egui;

fn main() -> eframe::Result<()> {
    let (cfg, cfg_note) = config::load_or_create();
    let saved_pos = config::load_window_pos();

    let native = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("FuelGauge")
            .with_decorations(false)
            .with_transparent(true)
            .with_resizable(false)
            .with_window_level(egui::WindowLevel::AlwaysOnTop)
            .with_inner_size(egui::vec2(252.0, 80.0)),
        ..Default::default()
    };

    eframe::run_native(
        "FuelGauge",
        native,
        Box::new(move |cc| {
            Ok(Box::new(ui::FuelApp::new(
                cfg,
                cfg_note,
                saved_pos,
                &cc.egui_ctx,
            )))
        }),
    )
}
