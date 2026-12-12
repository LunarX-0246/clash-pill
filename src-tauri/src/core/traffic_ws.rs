//! Mihomo 实时网速 WebSocket (/traffic) 与内核配置轻轮询后台任务
//! 特性：
//! - 同时支持 Named Pipe 与 TCP HTTP 通道上的 WebSocket /traffic 订阅；
//! - 内置指数退避断线重连（适配 Clash Verge Rev 重启、切换内核或系统休眠唤醒）；
//! - 周期轻量校对 /configs 以同步用户在 Clash Verge Rev 主界面切换的模式或 TUN 状态。

use futures_util::StreamExt;
use serde::Deserialize;
use std::sync::Arc;
use std::time::Duration;
use tauri::{AppHandle, Emitter};
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::HeaderValue;
use tokio_tungstenite::tungstenite::Message;

use crate::core::mihomo_client::MihomoEndpoint;
use crate::core::SharedState;

#[derive(Debug, Deserialize)]
struct TrafficFrame {
    #[serde(default)]
    up: u64,
    #[serde(default)]
    down: u64,
}

/// 启动后台连接维护、实时网速流与配置状态同步协程
pub fn spawn_background_sync(app: AppHandle, state: Arc<SharedState>) {
    // 任务 1：连接探测 + /traffic 实时网速 WebSocket 订阅（自动断线重连）
    let app_ws = app.clone();
    let state_ws = state.clone();
    tauri::async_runtime::spawn(async move {
        let mut backoff_secs = 1u64;
        loop {
            let settings = state_ws
                .settings
                .read()
                .map(|s| s.clone())
                .unwrap_or_default();
            let verge = state_ws.reload_verge_snapshot();

            // 探测并锁定最佳通信通道
            let Some((endpoint, cfg)) = state_ws.mihomo.probe_endpoint(&settings, &verge).await
            else {
                mark_disconnected(&app_ws, &state_ws);
                tokio::time::sleep(Duration::from_secs(backoff_secs)).await;
                backoff_secs = (backoff_secs * 2).min(6);
                continue;
            };

            // 连通成功，重置退避时间并立即推送初始运行态
            backoff_secs = 1;
            apply_configs_to_state(&app_ws, &state_ws, &endpoint, &cfg.mode, cfg.tun.as_ref().map(|t| t.enable).unwrap_or(false));

            // 进入 /traffic 实时网速流循环，直到内核断开或重启
            if let Err(err) = stream_traffic_loop(&app_ws, &state_ws, &endpoint).await {
                tracing::debug!("实时网速流已断开，准备自动重连: {err}");
            }

            state_ws.mihomo.clear_endpoint();
            mark_disconnected(&app_ws, &state_ws);
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
    });

    // 任务 2：每 2 秒轻量校对 /configs，同步在 Clash Verge Rev 主界面切换的 mode 与 TUN 状态
    let app_poll = app;
    let state_poll = state;
    tauri::async_runtime::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(2));
        loop {
            interval.tick().await;
            let Some(ep) = state_poll.mihomo.current_endpoint() else {
                continue;
            };
            if let Ok(cfg) = state_poll.mihomo.get_configs().await {
                let mode_norm = normalize_mode(&cfg.mode);
                let tun_now = cfg.tun.as_ref().map(|t| t.enable).unwrap_or(false);
                let mode_locked = state_poll.is_mode_locked();
                let tun_locked = state_poll.is_tun_locked();
                let changed = if let Ok(mut st) = state_poll.status.write() {
                    let mut diff = !st.connected;
                    st.connected = true;
                    st.channel = ep.channel_name().to_string();
                    st.endpoint_label = ep.display_label();
                    if !mode_locked && st.mode != mode_norm {
                        st.mode = mode_norm;
                        diff = true;
                    }
                    if !tun_locked && st.tun_enabled != tun_now {
                        st.tun_enabled = tun_now;
                        diff = true;
                    }
                    diff
                } else {
                    false
                };
                if changed {
                    emit_status(&app_poll, &state_poll);
                }
            }
        }
    });
}

async fn stream_traffic_loop(
    app: &AppHandle,
    state: &Arc<SharedState>,
    endpoint: &MihomoEndpoint,
) -> Result<(), String> {
    match endpoint {
        #[cfg(windows)]
        MihomoEndpoint::NamedPipe { pipe_path } => {
            let pipe =
                crate::core::mihomo_client::open_named_pipe_with_retry(pipe_path).await?;
            let req = "ws://localhost/traffic"
                .into_client_request()
                .map_err(|e| format!("构造管道 WS 请求失败: {e}"))?;
            let (mut ws, _) = tokio_tungstenite::client_async(req, pipe)
                .await
                .map_err(|e| format!("管道 WS 握手失败: {e}"))?;

            while let Some(msg) = ws.next().await {
                match msg {
                    Ok(Message::Text(txt)) => handle_traffic_text(app, state, &txt),
                    Ok(Message::Close(_)) => break,
                    Err(e) => return Err(format!("管道 WS 读取异常: {e}")),
                    _ => {}
                }
            }
            Ok(())
        }
        #[cfg(not(windows))]
        MihomoEndpoint::NamedPipe { .. } => Err("非 Windows 平台不支持 Named Pipe".to_string()),

        MihomoEndpoint::Http { base_url, secret } => {
            // 将 http://host:port 转为 ws://host:port/traffic 并建立 TCP 流
            let stripped = base_url
                .trim_start_matches("http://")
                .trim_start_matches("https://");
            let host_port = stripped.split('/').next().unwrap_or("127.0.0.1:9097");
            let tcp = TcpStream::connect(host_port)
                .await
                .map_err(|e| format!("TCP 连接 {host_port} 失败: {e}"))?;

            let ws_url = format!("ws://{host_port}/traffic");
            let mut req = ws_url
                .into_client_request()
                .map_err(|e| format!("构造 HTTP WS 请求失败: {e}"))?;
            if !secret.is_empty() {
                if let Ok(val) = HeaderValue::from_str(&format!("Bearer {secret}")) {
                    req.headers_mut().insert("Authorization", val);
                }
            }

            let (mut ws, _) = tokio_tungstenite::client_async(req, tcp)
                .await
                .map_err(|e| format!("HTTP WS 握手失败: {e}"))?;

            while let Some(msg) = ws.next().await {
                match msg {
                    Ok(Message::Text(txt)) => handle_traffic_text(app, state, &txt),
                    Ok(Message::Close(_)) => break,
                    Err(e) => return Err(format!("HTTP WS 读取异常: {e}")),
                    _ => {}
                }
            }
            Ok(())
        }
    }
}

fn handle_traffic_text(app: &AppHandle, state: &Arc<SharedState>, text: &str) {
    if let Ok(frame) = serde_json::from_str::<TrafficFrame>(text) {
        if let Ok(mut st) = state.status.write() {
            st.up_speed = frame.up;
            st.down_speed = frame.down;
        }
        emit_status(app, state);
    }
}

fn apply_configs_to_state(
    app: &AppHandle,
    state: &Arc<SharedState>,
    endpoint: &MihomoEndpoint,
    mode: &str,
    tun_enabled: bool,
) {
    if let Ok(mut st) = state.status.write() {
        st.connected = true;
        st.channel = endpoint.channel_name().to_string();
        st.endpoint_label = endpoint.display_label();
        st.mode = normalize_mode(mode);
        st.tun_enabled = tun_enabled;
    }
    emit_status(app, state);
}

fn mark_disconnected(app: &AppHandle, state: &Arc<SharedState>) {
    if let Ok(mut st) = state.status.write() {
        st.connected = false;
        st.channel = "disconnected".to_string();
        st.endpoint_label = "未检测到 Clash Verge Rev 内核".to_string();
        st.up_speed = 0;
        st.down_speed = 0;
    }
    emit_status(app, state);
}

pub fn normalize_mode(raw: &str) -> String {
    match raw.trim().to_ascii_lowercase().as_str() {
        "global" => "global".to_string(),
        "direct" => "direct".to_string(),
        _ => "rule".to_string(),
    }
}

/// 将最新运行态快照广播到前端窗口
pub fn emit_status(app: &AppHandle, state: &Arc<SharedState>) {
    if let Ok(st) = state.status.read() {
        let _ = app.emit("runtime-status", st.clone());
    }
}
