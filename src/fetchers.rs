//! 两个网络数据源：OpenCode Go 用量 + DeepSeek 余额

use std::time::Duration;

use serde::Deserialize;

const GO_USAGE_URL: &str = "https://opencode.ai/inference/go/v1/usage";
const DS_BALANCE_URL: &str = "https://api.deepseek.com/user/balance";

pub fn client() -> reqwest::blocking::Client {
    reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(15))
        .user_agent("fuelgauge/0.1")
        .build()
        .expect("创建 HTTP 客户端失败")
}

// ---------- OpenCode Go ----------

#[derive(Clone, Debug, Deserialize)]
pub struct GoUsage {
    pub usage: GoWindows,
}

#[derive(Clone, Debug, Deserialize)]
pub struct GoWindows {
    pub rolling: GoWindow,
    pub weekly: GoWindow,
    pub monthly: GoWindow,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GoWindow {
    pub status: String,
    #[serde(default)]
    pub percent: f64,
    pub resets_at: Option<String>,
}

// ---------- DeepSeek ----------

/// UI 直接消费的余额视图（已按币种挑好）
#[derive(Clone, Debug)]
pub struct DsView {
    pub total: f64,
    pub granted: f64,
    pub topped_up: f64,
    pub is_available: bool,
}

#[derive(Deserialize)]
struct DsBalance {
    #[serde(default)]
    is_available: bool,
    #[serde(default)]
    balance_infos: Vec<DsInfo>,
}

#[derive(Deserialize)]
struct DsInfo {
    #[serde(default)]
    currency: String,
    #[serde(default)]
    total_balance: String,
    #[serde(default)]
    granted_balance: String,
    #[serde(default)]
    topped_up_balance: String,
}

fn http_error(status: reqwest::StatusCode, body: &str) -> String {
    match status.as_u16() {
        401 => "401：API key 无效或已过期，请检查 config.toml".to_string(),
        403 => "403：key 无 Go 订阅权限（EntitlementError）".to_string(),
        _ => {
            let snippet: String = body.chars().take(160).collect();
            format!("HTTP {}: {}", status.as_u16(), snippet)
        }
    }
}

/// GET https://opencode.ai/inference/go/v1/usage
pub fn fetch_go(client: &reqwest::blocking::Client, key: &str) -> Result<GoUsage, String> {
    let resp = client
        .get(GO_USAGE_URL)
        .bearer_auth(key)
        .send()
        .map_err(|e| format!("网络错误: {e}"))?;
    let status = resp.status();
    let body = resp.text().map_err(|e| format!("读取响应失败: {e}"))?;
    if !status.is_success() {
        return Err(http_error(status, &body));
    }
    serde_json::from_str::<GoUsage>(&body).map_err(|e| format!("解析 Go 用量失败: {e}"))
}

/// GET https://api.deepseek.com/user/balance
pub fn fetch_ds(
    client: &reqwest::blocking::Client,
    key: &str,
    currency: &str,
) -> Result<DsView, String> {
    let resp = client
        .get(DS_BALANCE_URL)
        .bearer_auth(key)
        .send()
        .map_err(|e| format!("网络错误: {e}"))?;
    let status = resp.status();
    let body = resp.text().map_err(|e| format!("读取响应失败: {e}"))?;
    if !status.is_success() {
        return Err(http_error(status, &body));
    }
    let parsed: DsBalance =
        serde_json::from_str(&body).map_err(|e| format!("解析 DeepSeek 余额失败: {e}"))?;

    let info = parsed
        .balance_infos
        .iter()
        .find(|i| i.currency.eq_ignore_ascii_case(currency))
        .or_else(|| parsed.balance_infos.first())
        .ok_or_else(|| "响应中没有余额条目".to_string())?;

    let parse = |s: &str| s.trim().parse::<f64>().unwrap_or(0.0);
    Ok(DsView {
        total: parse(&info.total_balance),
        granted: parse(&info.granted_balance),
        topped_up: parse(&info.topped_up_balance),
        is_available: parsed.is_available,
    })
}
