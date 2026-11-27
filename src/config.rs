//! 配置加载 / 首次生成模板 / 窗口位置持久化

use std::fs;
use std::path::PathBuf;

use eframe::egui;
use serde::{Deserialize, Serialize};

const TEMPLATE: &str = r#"# FuelGauge 配置文件
# OpenCode Go 的 API key：在 https://opencode.ai/console/account#api-keys 创建
[opencode]
api_key = ""

# DeepSeek 平台的 API key：https://platform.deepseek.com -> "API keys"
[deepseek]
api_key = ""
# 余额按哪种货币显示（接口可能同时返回 CNY / USD）
currency = "CNY"

[ui]
# 窗口不透明度 0.0 ~ 1.0
opacity = 0.92
# Go 用量轮询间隔（秒）
go_refresh_secs = 120
# DeepSeek 余额轮询间隔（秒）
ds_refresh_secs = 300
# Go 月度用量达到该百分比后整行变红
go_warn_percent = 80.0
# DeepSeek 余额低于该值后整行变红
ds_warn_balance = 10.0
"#;

#[derive(Clone, Debug, Deserialize, Default)]
#[serde(default)]
pub struct Config {
    pub opencode: OpencodeCfg,
    pub deepseek: DeepseekCfg,
    pub ui: UiCfg,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default)]
pub struct OpencodeCfg {
    pub api_key: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default)]
pub struct DeepseekCfg {
    pub api_key: String,
    pub currency: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default)]
pub struct UiCfg {
    pub opacity: f32,
    pub go_refresh_secs: u64,
    pub ds_refresh_secs: u64,
    pub go_warn_percent: f64,
    pub ds_warn_balance: f64,
}

impl Default for OpencodeCfg {
    fn default() -> Self {
        Self {
            api_key: String::new(),
        }
    }
}

impl Default for DeepseekCfg {
    fn default() -> Self {
        Self {
            api_key: String::new(),
            currency: "CNY".into(),
        }
    }
}

impl Default for UiCfg {
    fn default() -> Self {
        Self {
            opacity: 0.92,
            go_refresh_secs: 120,
            ds_refresh_secs: 300,
            go_warn_percent: 80.0,
            ds_warn_balance: 10.0,
        }
    }
}

pub fn config_dir() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("fuelgauge")
}

pub fn config_path() -> PathBuf {
    config_dir().join("config.toml")
}

/// 加载配置。文件不存在时生成模板并返回默认配置 + 提示语；解析失败时回退默认值并提示。
pub fn load_or_create() -> (Config, Option<String>) {
    let path = config_path();
    if !path.exists() {
        let _ = fs::create_dir_all(config_dir());
        let _ = fs::write(&path, TEMPLATE);
        return (
            Config::default(),
            Some(format!("首次运行：已生成配置模板 {}", path.display())),
        );
    }
    match fs::read_to_string(&path) {
        Ok(s) => match toml::from_str(&s) {
            Ok(c) => (c, None),
            Err(e) => (
                Config::default(),
                Some(format!("config.toml 解析失败（{e}），已使用默认值")),
            ),
        },
        Err(e) => (
            Config::default(),
            Some(format!("读取 config.toml 失败（{e}），已使用默认值")),
        ),
    }
}

// ---------- 窗口位置持久化 ----------

#[derive(Serialize, Deserialize, Copy, Clone)]
struct WindowState {
    x: f32,
    y: f32,
}

fn window_file() -> PathBuf {
    config_dir().join("window.json")
}

pub fn load_window_pos() -> Option<egui::Pos2> {
    let s = fs::read_to_string(window_file()).ok()?;
    let st: WindowState = serde_json::from_str(&s).ok()?;
    Some(egui::pos2(st.x, st.y))
}

pub fn save_window_pos(p: Option<egui::Pos2>) {
    let Some(p) = p else { return };
    let st = WindowState { x: p.x, y: p.y };
    let _ = fs::create_dir_all(config_dir());
    if let Ok(s) = serde_json::to_string(&st) {
        let _ = fs::write(window_file(), s);
    }
}
