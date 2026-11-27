//! 后台轮询线程：每个数据源一个，支持手动刷新提前唤醒

use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::Duration;

use eframe::egui;

use crate::fetchers::{self, DsView, GoUsage};

#[derive(Debug)]
pub enum Update {
    Go(Result<GoUsage, String>),
    Ds(Result<DsView, String>),
}

/// 通用轮询：启动立即取一次，之后每隔 interval 取一次；收到 trigger 信号则立即再取。
/// 每次发出数据后 request_repaint() 唤醒 UI 立即重绘。
pub fn spawn_poller<T, F>(
    fetch: F,
    to_update: fn(Result<T, String>) -> Update,
    interval: Duration,
    trigger: Receiver<()>,
    tx: Sender<Update>,
    egui_ctx: egui::Context,
) where
    F: Fn(&reqwest::blocking::Client) -> Result<T, String> + Send + 'static,
    T: Send + 'static,
{
    std::thread::Builder::new()
        .spawn(move || {
            let client = fetchers::client();
            loop {
                let res = fetch(&client);
                if tx.send(to_update(res)).is_err() {
                    return; // UI 已退出
                }
                egui_ctx.request_repaint();
                match trigger.recv_timeout(interval) {
                    Ok(()) => continue, // 手动刷新
                    Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            }
        })
        .expect("启动轮询线程失败");
}
