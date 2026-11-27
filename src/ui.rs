//! 悬浮窗 UI：置顶、半透明、可拖动、右键菜单、纯文字两行 + 阈值变红

use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::Instant;

use eframe::egui;
use egui::{Color32, Pos2, RichText, ViewportCommand};

use crate::config::{self, Config};
use crate::fetchers::{self, DsView, GoUsage};
use crate::poller::{self, Update};

const GREEN: Color32 = Color32::from_rgb(90, 200, 130);
const RED: Color32 = Color32::from_rgb(235, 90, 90);
// 半透明暗色文字（premultiplied 白 × alpha≈0.59）
const TEXT_DIM: Color32 = Color32::from_rgba_premultiplied(150, 150, 150, 150);

/// 嵌入 Maple Mono CN 中文字体并设为默认（含英文，缺失字形回退 egui 默认字体）
fn configure_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "maple_sc".into(),
        egui::FontData::from_static(include_bytes!("../assets/MapleMonoCN-Regular.ttf")),
    );
    for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
        fonts
            .families
            .entry(family)
            .or_default()
            .insert(0, "maple_sc".into());
    }
    ctx.set_fonts(fonts);
}

pub struct FuelApp {
    cfg: Config,
    cfg_note: Option<String>,
    rx: Receiver<Update>,
    go_trigger: Sender<()>,
    ds_trigger: Sender<()>,
    // 数据状态
    go: Option<GoUsage>,
    ds: Option<DsView>,
    go_err: Option<String>,
    ds_err: Option<String>,
    go_updated: Option<Instant>,
    ds_updated: Option<Instant>,
    // 右键菜单
    menu_open: bool,
    menu_opened_at: Instant,
    menu_pos: Option<Pos2>,
    // 窗口位置记忆
    last_window_pos: Option<Pos2>,
    last_saved_pos: Option<Pos2>,
}

impl FuelApp {
    pub fn new(
        cfg: Config,
        cfg_note: Option<String>,
        saved_pos: Option<Pos2>,
        ctx: &egui::Context,
    ) -> Self {
        configure_fonts(ctx);
        let (tx, rx) = channel();
        let (go_t, go_r) = channel();
        let (ds_t, ds_r) = channel();

        // key 未填时不启动轮询线程，窗口会显示配置提示
        let go_key = cfg.opencode.api_key.clone();
        if !go_key.is_empty() {
            poller::spawn_poller(
                move |c| fetchers::fetch_go(c, &go_key),
                Update::Go,
                std::time::Duration::from_secs(cfg.ui.go_refresh_secs.max(10)),
                go_r,
                tx.clone(),
                ctx.clone(),
            );
        }
        let ds_key = cfg.deepseek.api_key.clone();
        let ds_currency = cfg.deepseek.currency.clone();
        if !ds_key.is_empty() {
            poller::spawn_poller(
                move |c| fetchers::fetch_ds(c, &ds_key, &ds_currency),
                Update::Ds,
                std::time::Duration::from_secs(cfg.ui.ds_refresh_secs.max(10)),
                ds_r,
                tx.clone(),
                ctx.clone(),
            );
        }

        if let Some(p) = saved_pos {
            ctx.send_viewport_cmd(ViewportCommand::OuterPosition(p));
        }

        Self {
            cfg,
            cfg_note,
            rx,
            go_trigger: go_t,
            ds_trigger: ds_t,
            go: None,
            ds: None,
            go_err: None,
            ds_err: None,
            go_updated: None,
            ds_updated: None,
            menu_open: false,
            menu_opened_at: Instant::now(),
            menu_pos: None,
            last_window_pos: saved_pos,
            last_saved_pos: saved_pos,
        }
    }

    fn drain_updates(&mut self, ctx: &egui::Context) {
        let mut got = false;
        while let Ok(u) = self.rx.try_recv() {
            got = true;
            match u {
                Update::Go(Ok(v)) => {
                    self.go = Some(v);
                    self.go_err = None;
                    self.go_updated = Some(Instant::now());
                }
                Update::Go(Err(e)) => {
                    self.go_err = Some(e);
                    self.go_updated = Some(Instant::now());
                }
                Update::Ds(Ok(v)) => {
                    self.ds = Some(v);
                    self.ds_err = None;
                    self.ds_updated = Some(Instant::now());
                }
                Update::Ds(Err(e)) => {
                    self.ds_err = Some(e);
                    self.ds_updated = Some(Instant::now());
                }
            }
        }
        if got {
            ctx.request_repaint();
        }
    }

    fn paint_go_row(&mut self, ui: &mut egui::Ui) {
        let warn_pct = self.cfg.ui.go_warn_percent;
        let Some(go) = &self.go else {
            let err = self.go_err.as_deref().unwrap_or("尚未获取到数据…");
            ui.label(
                RichText::new(format!("OpenCode  — ({err})"))
                    .size(12.0)
                    .color(RED),
            );
            return;
        };
        let w = &go.usage;
        // 每个窗口各自判警：超阈值或被限流 → 该窗口的条与数字变红
        let hit = |win: &crate::fetchers::GoWindow| {
            win.percent >= warn_pct || win.status == "rate-limited"
        };
        let c_roll = if hit(&w.rolling) {
            RED
        } else {
            Color32::from_rgb(230, 150, 70)
        };
        let c_week = if hit(&w.weekly) {
            RED
        } else {
            Color32::from_rgb(90, 160, 230)
        };
        let c_mon = if hit(&w.monthly) { RED } else { GREEN };
        let any_limited = [&w.rolling, &w.weekly, &w.monthly]
            .iter()
            .any(|x| x.status == "rate-limited");

        let row = ui.horizontal(|ui| {
            ui.label(
                RichText::new(if any_limited {
                    "OpenCode ⚠"
                } else {
                    "OpenCode"
                })
                .size(12.0)
                .color(Color32::WHITE),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    RichText::new(format!("月 {:.0}%", w.monthly.percent))
                        .size(12.0)
                        .strong()
                        .color(c_mon),
                );
                ui.label(
                    RichText::new(format!("周 {:.0}%", w.weekly.percent))
                        .size(12.0)
                        .strong()
                        .color(c_week),
                );
                ui.label(
                    RichText::new(format!("5h {:.0}%", w.rolling.percent))
                        .size(12.0)
                        .strong()
                        .color(c_roll),
                );
            });
        });
        let go_err = self.go_err.clone();
        let updated = self.go_updated;
        row.response.on_hover_text(go_tooltip(go, go_err, updated));
    }

    fn paint_ds_row(&mut self, ui: &mut egui::Ui) {
        let warn_balance = self.cfg.ui.ds_warn_balance;
        let Some(ds) = &self.ds else {
            let err = self.ds_err.as_deref().unwrap_or("尚未获取到数据…");
            ui.label(
                RichText::new(format!("DeepSeek — ({err})"))
                    .size(12.0)
                    .color(RED),
            );
            return;
        };
        let warn = !ds.is_available || ds.total < warn_balance;
        let color = if warn { RED } else { GREEN };

        let row = ui.horizontal(|ui| {
            ui.label(RichText::new("DeepSeek").size(12.0).color(Color32::WHITE));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    RichText::new(format!("¥{:.2}", ds.total))
                        .size(12.0)
                        .color(color)
                        .strong(),
                );
            });
        });
        let ds_err = self.ds_err.clone();
        let updated = self.ds_updated;
        row.response.on_hover_text(ds_tooltip(ds, ds_err, updated));
    }
}

fn ago_text(updated: Option<Instant>) -> String {
    match updated {
        Some(t) => {
            let s = t.elapsed().as_secs();
            match s {
                0..=59 => format!("上次更新：{s} 秒前"),
                _ => format!("上次更新：{} 分钟前", s / 60),
            }
        }
        None => "上次更新：—".to_string(),
    }
}

fn go_tooltip(go: &GoUsage, err: Option<String>, updated: Option<Instant>) -> String {
    let w = &go.usage;
    let mut lines = vec![
        format!(
            "5小时窗口  {:.0}%  {}",
            w.rolling.percent,
            reset_text(&w.rolling.resets_at)
        ),
        format!(
            "本周窗口  {:.0}%  {}",
            w.weekly.percent,
            reset_text(&w.weekly.resets_at)
        ),
        format!(
            "本月窗口  {:.0}%  {}",
            w.monthly.percent,
            reset_text(&w.monthly.resets_at)
        ),
        ago_text(updated),
    ];
    if let Some(e) = err {
        lines.push(format!("最近错误：{e}"));
    }
    lines.join("\n")
}

fn ds_tooltip(ds: &DsView, err: Option<String>, updated: Option<Instant>) -> String {
    let mut lines = vec![
        format!(
            "总余额 ¥{:.2}（充值 ¥{:.2} + 赠送 ¥{:.2}）",
            ds.total, ds.topped_up, ds.granted
        ),
        if ds.is_available {
            "余额可用 ✓".to_string()
        } else {
            "⚠ 余额不足以调用 API".to_string()
        },
        ago_text(updated),
    ];
    if let Some(e) = err {
        lines.push(format!("最近错误：{e}"));
    }
    lines.join("\n")
}

fn reset_text(resets_at: &Option<String>) -> String {
    let Some(ts) = resets_at else {
        return "—".to_string();
    };
    match chrono::DateTime::parse_from_rfc3339(ts) {
        Ok(t) => {
            let mins = (t.with_timezone(&chrono::Local) - chrono::Local::now()).num_minutes();
            if mins >= 60 {
                format!("{}小时{}分后重置", mins / 60, mins % 60)
            } else if mins > 0 {
                format!("{mins}分后重置")
            } else {
                "即将重置".to_string()
            }
        }
        Err(_) => format!("重置于 {ts}"),
    }
}

impl eframe::App for FuelApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        // GL 清屏全透明：否则圆角外圈被实色底盖住，看起来是直角
        [0.0, 0.0, 0.0, 0.0]
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.drain_updates(ctx);

        // 持续记录窗口位置（拖动结束后落盘）
        if let Some(r) = ctx.input(|i| i.viewport().inner_rect) {
            self.last_window_pos = Some(r.min);
            let moved = match self.last_saved_pos {
                Some(p) => (p - r.min).length() > 8.0,
                None => true,
            };
            if moved {
                config::save_window_pos(self.last_window_pos);
                self.last_saved_pos = self.last_window_pos;
            }
        }
        // 有倒计时文案需要刷新，低频重绘足够
        ctx.request_repaint_after(std::time::Duration::from_secs(30));

        let alpha = (self.cfg.ui.opacity.clamp(0.2, 1.0) * 255.0) as u8;
        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(Color32::from_rgba_unmultiplied(22, 22, 28, alpha))
                    .rounding(12.0)
                    .stroke(egui::Stroke::new(
                        1.0_f32,
                        Color32::from_rgba_unmultiplied(255, 255, 255, 45),
                    ))
                    .inner_margin(egui::Margin::symmetric(14.0, 10.0)),
            )
            .show(ctx, |ui| {
                // 整个面板可作为拖动区 / 右键呼出菜单
                let resp = ui.interact(
                    ui.max_rect(),
                    egui::Id::new("fuel_window"),
                    egui::Sense::click_and_drag(),
                );
                if resp.dragged() {
                    ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                }
                if resp.secondary_clicked() {
                    self.menu_open = true;
                    self.menu_opened_at = Instant::now();
                    self.menu_pos = ctx.input(|i| i.pointer.interact_pos());
                }

                let keys_missing =
                    self.cfg.opencode.api_key.is_empty() && self.cfg.deepseek.api_key.is_empty();
                if keys_missing {
                    ui.label(
                        RichText::new("尚未配置 API key")
                            .size(12.0)
                            .color(Color32::from_rgb(230, 170, 70)),
                    );
                    ui.label(
                        RichText::new(format!(
                            "编辑 {} 填入 key 后重启",
                            config::config_path().display()
                        ))
                        .size(11.0)
                        .color(TEXT_DIM),
                    );
                } else {
                    // 加高窗口后手动补上边距，使两行在垂直方向居中（内容约 38px / 可用约 60px）
                    ui.add_space(11.0);
                    self.paint_go_row(ui);
                    ui.add_space(4.0);
                    self.paint_ds_row(ui);
                }

                if let Some(note) = &self.cfg_note {
                    ui.add_space(4.0);
                    ui.label(RichText::new(note).size(10.0).color(TEXT_DIM));
                }
            });

        // 右键菜单
        if self.menu_open {
            // 延迟一点再响应“点击其他区域关闭”，避免右键当帧立即自关
            if self.menu_opened_at.elapsed() > std::time::Duration::from_millis(150)
                && ctx.input(|i| i.pointer.any_click())
            {
                self.menu_open = false;
            }
            let pos = self.menu_pos.unwrap_or_else(|| egui::pos2(80.0, 80.0));
            egui::Area::new(egui::Id::new("fuel_ctx_menu"))
                .fixed_pos(pos)
                .order(egui::Order::Foreground)
                .show(ctx, |ui| {
                    egui::Frame::none()
                        .fill(Color32::from_rgba_unmultiplied(45, 45, 54, 245))
                        .rounding(8.0)
                        .stroke(egui::Stroke::new(
                            1.0_f32,
                            Color32::from_rgba_unmultiplied(255, 255, 255, 60),
                        ))
                        .inner_margin(egui::Margin::symmetric(6.0, 4.0))
                        .show(ui, |ui| {
                            ui.set_min_width(104.0);
                            if ui
                                .add(
                                    egui::Button::new(RichText::new("立即刷新").size(12.0))
                                        .fill(Color32::TRANSPARENT),
                                )
                                .clicked()
                            {
                                let _ = self.go_trigger.send(());
                                let _ = self.ds_trigger.send(());
                                self.menu_open = false;
                            }
                            if ui
                                .add(
                                    egui::Button::new(RichText::new("退出").size(12.0))
                                        .fill(Color32::TRANSPARENT),
                                )
                                .clicked()
                            {
                                self.menu_open = false;
                                ctx.send_viewport_cmd(ViewportCommand::Close);
                            }
                        });
                });
        }
    }
}
