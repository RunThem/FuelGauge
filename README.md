# ⛽ FuelGauge

macOS 桌面悬浮窗，实时显示 **OpenCode Go 套餐用量** 与 **DeepSeek 账户余额**。纯 Rust（egui/eframe），数据全部走官方网络接口，中文字体内嵌，单二进制即可运行。

![screenshot](docs/screenshot.png)

```
┌────────────────────────────────┐
│ OpenCode   5h 94%  周 37%  月 18% │
│ DeepSeek                ¥22.15 │
└────────────────────────────────┘
```

## 功能

- **OpenCode**：一行显示 5 小时 / 周 / 月三个用量窗口的百分比（左名称右数据），悬停看各窗口的重置倒计时
- **DeepSeek**：显示总余额，悬停看充值/赠送明细与可用状态
- 告警变色（默认：任一窗口用量 ≥ 80% 或被限流、余额 < ¥10 时对应数字变红）
- 置顶半透明小窗：**拖动任意位置移动**，位置自动记忆；**右键菜单**：立即刷新 / 退出
- 自动轮询（Go 默认 120 秒、DeepSeek 默认 300 秒），悬停可见"上次更新"
- 数据源出错时保留上次成功值并在悬停中显示错误详情
- 内嵌 [Maple Mono CN](https://github.com/subframe7536/maple-font)（OFL）中文字体，无需安装字体

## 平台支持

- **macOS**：主要开发与实测平台，置顶 / 半透明 / 圆角均正常
- **Windows / Linux**：代码层面无平台专属逻辑（egui + reqwest 均跨平台，配置路径自动跟随系统惯例），理论上可编译运行，但未实测，观感细节（圆角、阴影）取决于系统

## 构建 & 运行

```bash
cargo run --release
```

需要 Rust 工具链。首次运行会自动生成配置模板。

## 配置

配置文件位于（各平台跟随系统惯例目录）：

- macOS：`~/Library/Application Support/fuelgauge/config.toml`
- Windows：`%APPDATA%\fuelgauge\config.toml`
- Linux：`~/.config/fuelgauge/config.toml`

```toml
[opencode]
# OpenCode Go 的 API key：在 https://opencode.ai/console/account#api-keys 创建
api_key = ""

[deepseek]
# DeepSeek 平台的 API key：https://platform.deepseek.com -> "API keys"
api_key = ""
currency = "CNY"

[ui]
opacity = 0.92          # 窗口不透明度
go_refresh_secs = 120   # Go 用量轮询间隔（秒）
ds_refresh_secs = 300   # DeepSeek 余额轮询间隔（秒）
go_warn_percent = 80.0  # Go 用量变红阈值（百分比）
ds_warn_balance = 10.0  # DeepSeek 余额变红阈值
```

两个 key 都需要**自己填**。填好后重启 FuelGauge。

窗口位置记录在同目录的 `window.json`，可删除以重置。

## 数据源（均为官方接口）

| 数据 | 接口 | 认证 |
|------|------|------|
| OpenCode Go 用量 | `GET https://opencode.ai/inference/go/v1/usage` | `Authorization: Bearer <key>` |
| DeepSeek 余额 | `GET https://api.deepseek.com/user/balance` | `Authorization: Bearer <key>` |

Go 用量返回 `usage.{rolling, weekly, monthly}` 三个窗口的 `{status, percent, resetsAt}`；DeepSeek 返回 `balance_infos[]`（CNY/USD，字符串金额）。

## 已知限制 / 后续可做

- 悬浮窗仍会出现在 Dock / 任务栏和应用切换器中
- 无开机自启；需要的话可配置 launchd（macOS）或计划任务（Windows）
- 未做系统级告警通知，仅窗口内变红提示

## License

本项目以 [MIT](LICENSE) 协议开源。

内嵌字体 [Maple Mono](https://github.com/subframe7536/maple-font) 基于 SIL Open Font License 1.1 授权。
