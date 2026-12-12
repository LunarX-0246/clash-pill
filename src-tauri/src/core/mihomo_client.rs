//! Mihomo 内核双通道客户端（Windows Named Pipe 优先 + HTTP External Controller 回退）
//! 支持：
//! - 零配置自动探测可用通道（优先直连 Clash Verge Rev 的 Named Pipe，无需用户开放端口或填 Secret）
//! - GET /configs 读取出站模式、TUN 真实状态与端口
//! - PATCH /configs 热切换出站模式（rule / global / direct）与 TUN 虚拟网卡开关

use bytes::Bytes;
use http::{Method, Request};
use http_body_util::{BodyExt, Full};
use hyper_util::rt::TokioIo;
use serde::Deserialize;
use std::sync::RwLock;
use std::time::Duration;

use crate::config::app_settings::AppSettings;
use crate::core::discovery::{
    discover_candidate_pipes, normalize_http_base, VergeSnapshot,
};

/// 当前已锁定的 Mihomo 通信终端
#[derive(Debug, Clone)]
pub enum MihomoEndpoint {
    /// Windows 命名管道（例如 \\.\pipe\verge-mihomo）
    NamedPipe { pipe_path: String },
    /// 标准 HTTP 外部控制接口（例如 http://127.0.0.1:9097）
    Http { base_url: String, secret: String },
}

impl MihomoEndpoint {
    pub fn channel_name(&self) -> &'static str {
        match self {
            MihomoEndpoint::NamedPipe { .. } => "named-pipe",
            MihomoEndpoint::Http { .. } => "http",
        }
    }

    pub fn display_label(&self) -> String {
        match self {
            MihomoEndpoint::NamedPipe { pipe_path } => pipe_path.clone(),
            MihomoEndpoint::Http { base_url, .. } => base_url.clone(),
        }
    }
}

/// Mihomo GET /configs 响应中关心的核心字段
#[derive(Debug, Clone, Deserialize)]
pub struct MihomoConfigs {
    #[serde(default = "default_mode")]
    pub mode: String,
    #[serde(default, rename = "mixed-port")]
    pub mixed_port: u16,
    #[serde(default)]
    pub tun: Option<MihomoTunConfig>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct MihomoTunConfig {
    #[serde(default)]
    pub enable: bool,
}

fn default_mode() -> String {
    "rule".to_string()
}

/// 线程安全的双通道 Mihomo API 客户端
pub struct MihomoClient {
    endpoint: RwLock<Option<MihomoEndpoint>>,
    http_client: reqwest::Client,
}

impl MihomoClient {
    pub fn new() -> Self {
        // 明确禁用代理：访问本地 127.0.0.1 的 Mihomo 控制口绝不能再绕回系统代理形成死循环
        let http_client = reqwest::Client::builder()
            .no_proxy()
            .timeout(Duration::from_secs(3))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());

        Self {
            endpoint: RwLock::new(None),
            http_client,
        }
    }

    pub fn current_endpoint(&self) -> Option<MihomoEndpoint> {
        self.endpoint.read().ok().and_then(|g| g.clone())
    }

    pub fn clear_endpoint(&self) {
        if let Ok(mut g) = self.endpoint.write() {
            *g = None;
        }
    }

    /// 按优先级自动探测可用通道并锁定最佳终端：
    /// 1. 若用户手动配置了 customControllerUrl，优先探测手动 HTTP；
    /// 2. 依次探测 Clash Verge Rev 的 Named Pipe（\\.\pipe\verge-mihomo 等）；
    /// 3. 回退探测 clash-verge.yaml 里的 external-controller 及常见本地端口（9097 / 9090）。
    pub async fn probe_endpoint(
        &self,
        settings: &AppSettings,
        verge: &VergeSnapshot,
    ) -> Option<(MihomoEndpoint, MihomoConfigs)> {
        let mut candidates: Vec<MihomoEndpoint> = Vec::new();

        // 1. 用户手动指定的外部控制接口优先
        if let Some(custom_url) = normalize_http_base(&settings.custom_controller_url) {
            let secret = if !settings.custom_secret.trim().is_empty() {
                settings.custom_secret.trim().to_string()
            } else {
                verge.secret.clone().unwrap_or_default()
            };
            candidates.push(MihomoEndpoint::Http {
                base_url: custom_url,
                secret,
            });
        }

        // 2. 自动发现的 Windows Named Pipe（开箱零配置直连 Clash Verge Rev）
        for pipe_path in discover_candidate_pipes(verge) {
            candidates.push(MihomoEndpoint::NamedPipe { pipe_path });
        }

        // 3. 从 Clash Verge Rev 配置文件读取的外部控制 HTTP 接口
        if let Some(raw_ctrl) = &verge.external_controller {
            if let Some(base_url) = normalize_http_base(raw_ctrl) {
                let secret = if !settings.custom_secret.trim().is_empty() {
                    settings.custom_secret.trim().to_string()
                } else {
                    verge.secret.clone().unwrap_or_default()
                };
                candidates.push(MihomoEndpoint::Http { base_url, secret });
            }
        }

        // 4. 常见默认本地端口兜底
        for port in [9097u16, 9090u16] {
            let base_url = format!("http://127.0.0.1:{port}");
            let already = candidates.iter().any(|c| match c {
                MihomoEndpoint::Http { base_url: b, .. } => b == &base_url,
                _ => false,
            });
            if !already {
                candidates.push(MihomoEndpoint::Http {
                    base_url,
                    secret: verge.secret.clone().unwrap_or_default(),
                });
            }
        }

        for ep in candidates {
            if let Ok(cfg) = self.fetch_configs_on(&ep).await {
                if let Ok(mut g) = self.endpoint.write() {
                    *g = Some(ep.clone());
                }
                return Some((ep, cfg));
            }
        }

        self.clear_endpoint();
        None
    }

    /// 读取当前 Mihomo 配置（模式与 TUN 真实状态）
    pub async fn get_configs(&self) -> Result<MihomoConfigs, String> {
        let ep = self
            .current_endpoint()
            .ok_or_else(|| "尚未连接到 Mihomo 内核".to_string())?;
        self.fetch_configs_on(&ep).await
    }

    /// 热切换出站模式（"rule" | "global" | "direct"）
    pub async fn patch_mode(&self, mode: &str) -> Result<(), String> {
        let normalized = match mode.to_ascii_lowercase().as_str() {
            "rule" => "rule",
            "global" => "global",
            "direct" => "direct",
            other => return Err(format!("不支持的出站模式: {other}")),
        };
        let payload = serde_json::json!({ "mode": normalized }).to_string();
        self.patch_configs(&payload).await
    }

    /// 热切换 TUN 虚拟网卡开关
    pub async fn patch_tun(&self, enable: bool) -> Result<(), String> {
        let payload = serde_json::json!({ "tun": { "enable": enable } }).to_string();
        self.patch_configs(&payload).await
    }

    async fn patch_configs(&self, json_body: &str) -> Result<(), String> {
        let ep = self
            .current_endpoint()
            .ok_or_else(|| "尚未连接到 Mihomo 内核".to_string())?;

        match &ep {
            MihomoEndpoint::NamedPipe { pipe_path } => {
                let (status, text) =
                    pipe_http_request(pipe_path, Method::PATCH, "/configs", Some(json_body))
                        .await?;
                if (200..300).contains(&status) {
                    Ok(())
                } else {
                    Err(format!("Mihomo 拒绝修改配置 (HTTP {status}): {text}"))
                }
            }
            MihomoEndpoint::Http { base_url, secret } => {
                let url = format!("{base_url}/configs");
                let mut req = self
                    .http_client
                    .patch(&url)
                    .header("Content-Type", "application/json")
                    .body(json_body.to_string());
                if !secret.is_empty() {
                    req = req.bearer_auth(secret);
                }
                let resp = req
                    .send()
                    .await
                    .map_err(|e| format!("HTTP 请求 Mihomo 失败: {e}"))?;
                if resp.status().is_success() {
                    Ok(())
                } else {
                    let code = resp.status();
                    let body = resp.text().await.unwrap_or_default();
                    Err(format!("Mihomo 返回错误 ({code}): {body}"))
                }
            }
        }
    }

    async fn fetch_configs_on(&self, ep: &MihomoEndpoint) -> Result<MihomoConfigs, String> {
        match ep {
            MihomoEndpoint::NamedPipe { pipe_path } => {
                let (status, text) =
                    pipe_http_request(pipe_path, Method::GET, "/configs", None).await?;
                if !(200..300).contains(&status) {
                    return Err(format!("管道 GET /configs 返回状态码 {status}"));
                }
                serde_json::from_str::<MihomoConfigs>(&text)
                    .map_err(|e| format!("解析 Mihomo 配置失败: {e}"))
            }
            MihomoEndpoint::Http { base_url, secret } => {
                let url = format!("{base_url}/configs");
                let mut req = self.http_client.get(&url);
                if !secret.is_empty() {
                    req = req.bearer_auth(secret);
                }
                let resp = req
                    .send()
                    .await
                    .map_err(|e| format!("连接 {url} 失败: {e}"))?;
                if !resp.status().is_success() {
                    return Err(format!("HTTP GET /configs 返回状态码 {}", resp.status()));
                }
                resp.json::<MihomoConfigs>()
                    .await
                    .map_err(|e| format!("解析 Mihomo 配置 JSON 失败: {e}"))
            }
        }
    }
}

/// 通过 Windows Named Pipe 发送一次 HTTP/1.1 请求（兼容 Mihomo external-controller-pipe）
#[cfg(windows)]
pub async fn open_named_pipe_with_retry(
    pipe_path: &str,
) -> Result<tokio::net::windows::named_pipe::NamedPipeClient, String> {
    use tokio::net::windows::named_pipe::ClientOptions;

    const ERROR_PIPE_BUSY: i32 = 231;
    for attempt in 0..4 {
        match ClientOptions::new().open(pipe_path) {
            Ok(client) => return Ok(client),
            Err(e) if e.raw_os_error() == Some(ERROR_PIPE_BUSY) && attempt < 3 => {
                tokio::time::sleep(Duration::from_millis(60)).await;
            }
            Err(e) => return Err(format!("无法打开命名管道 {pipe_path}: {e}")),
        }
    }
    Err(format!("命名管道 {pipe_path} 持续繁忙"))
}

#[cfg(windows)]
async fn pipe_http_request(
    pipe_path: &str,
    method: Method,
    path: &str,
    body: Option<&str>,
) -> Result<(u16, String), String> {
    let pipe = open_named_pipe_with_retry(pipe_path).await?;
    let io = TokioIo::new(pipe);

    let (mut sender, conn) = hyper::client::conn::http1::handshake(io)
        .await
        .map_err(|e| format!("管道 HTTP 握手失败: {e}"))?;

    // 在独立异步任务中驱动单次连接生命周期
    tokio::spawn(async move {
        let _ = conn.await;
    });

    let body_bytes = body
        .map(|s| Bytes::copy_from_slice(s.as_bytes()))
        .unwrap_or_default();

    let mut builder = Request::builder()
        .method(method)
        .uri(path)
        .header("Host", "localhost");
    if body.is_some() {
        builder = builder.header("Content-Type", "application/json");
    }
    let req = builder
        .body(Full::new(body_bytes))
        .map_err(|e| format!("构建请求失败: {e}"))?;

    let resp = tokio::time::timeout(Duration::from_secs(3), sender.send_request(req))
        .await
        .map_err(|_| "管道请求超时".to_string())?
        .map_err(|e| format!("管道发送请求失败: {e}"))?;

    let status = resp.status().as_u16();
    let collected = resp
        .into_body()
        .collect()
        .await
        .map_err(|e| format!("读取管道响应失败: {e}"))?;
    let text = String::from_utf8_lossy(&collected.to_bytes()).to_string();
    Ok((status, text))
}

#[cfg(not(windows))]
async fn pipe_http_request(
    _pipe_path: &str,
    _method: Method,
    _path: &str,
    _body: Option<&str>,
) -> Result<(u16, String), String> {
    Err("当前非 Windows 平台，不支持 Windows Named Pipe".to_string())
}
