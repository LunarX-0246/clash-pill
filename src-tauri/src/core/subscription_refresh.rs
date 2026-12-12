//! 订阅余量轻量只读刷新模块
//! 特性：
//! - 严格只读：仅请求订阅 URL 的 HTTP 响应头解析 Subscription-Userinfo，绝不改写 Clash Verge Rev 配置文件；
//! - 省流量极速：收到响应头即结束请求，不读取庞大的 YAML 节点正文；
//! - 网络自适应：优先直连（兼容国内 CDN 与 TUN 模式），失败时自动回退经由本地 Mihomo 混合端口请求；
//! - 可选定时静默刷新：按用户设置（关闭 / 30 分钟 / 60 分钟）后台自动更新最新余量。

use futures_util::future::join_all;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::AppHandle;

use crate::core::traffic_ws::emit_status;
use crate::core::{FreshQuota, SharedState};

/// 解析后的订阅流量响应头数据
#[derive(Debug, Clone, Copy)]
pub struct ParsedUserInfo {
    pub upload: u64,
    pub download: u64,
    pub total: u64,
    pub expire: Option<i64>,
}

/// 刷新单个订阅（uid = Some）或并行刷新全部订阅（uid = None）
/// 返回 (成功刷新条数, 错误详情列表)
pub async fn refresh_subscriptions_now(
    app: &AppHandle,
    state: &Arc<SharedState>,
    target_uid: Option<String>,
) -> Result<(usize, usize), String> {
    let snap = state.reload_verge_snapshot();
    let proxy_port = match state.mihomo.get_configs().await {
        Ok(cfg) if cfg.mixed_port > 0 => cfg.mixed_port,
        _ => snap.mixed_port,
    };

    // 收集待刷新的 (uid, url) 列表
    let targets: Vec<(String, String)> = match target_uid {
        Some(uid) => match snap.subscription_urls.get(&uid) {
            Some(url) => vec![(uid, url.clone())],
            None => return Err("当前订阅为本地配置或缺少订阅链接，无法在线刷新".to_string()),
        },
        None => snap
            .subscriptions
            .iter()
            .filter_map(|sub| {
                snap.subscription_urls
                    .get(&sub.uid)
                    .map(|url| (sub.uid.clone(), url.clone()))
            })
            .collect(),
    };

    if targets.is_empty() {
        return Err("未找到可在线刷新的远程订阅链接".to_string());
    }

    let total_targets = targets.len();
    let tasks = targets.into_iter().map(|(uid, url)| async move {
        let res = fetch_subscription_userinfo(&url, proxy_port).await;
        (uid, res)
    });

    let results = join_all(tasks).await;
    let mut ok_count = 0usize;
    let mut last_err = String::new();

    for (uid, res) in results {
        match res {
            Ok(parsed) => {
                ok_count += 1;
                state.set_fresh_quota(
                    uid,
                    FreshQuota {
                        upload: parsed.upload,
                        download: parsed.download,
                        total: parsed.total,
                        expire: parsed.expire,
                    },
                );
            }
            Err(e) => {
                last_err = e;
            }
        }
    }

    // 应用最新余量到运行态并广播前端
    state.apply_fresh_quotas_to_status();
    emit_status(app, state);

    if ok_count == 0 {
        return Err(if last_err.is_empty() {
            "机场服务器未返回 Subscription-Userinfo 流量信息".to_string()
        } else {
            last_err
        });
    }

    Ok((ok_count, total_targets))
}

/// 发起轻量只读 HTTP 请求，仅解析 Subscription-Userinfo 响应头（不读取正文）
async fn fetch_subscription_userinfo(url: &str, proxy_port: u16) -> Result<ParsedUserInfo, String> {
    // 1. 优先尝试直连（适配 TUN 模式或国内中转订阅地址）
    if let Ok(info) = try_fetch_with_client(url, None).await {
        return Ok(info);
    }
    // 2. 直连受阻时自动回退经由本地 Clash 混合端口拉取
    try_fetch_with_client(url, Some(proxy_port)).await
}

async fn try_fetch_with_client(
    url: &str,
    proxy_port: Option<u16>,
) -> Result<ParsedUserInfo, String> {
    let mut builder = reqwest::Client::builder()
        .timeout(Duration::from_secs(8))
        .user_agent("clash-verge/v2.2.0");

    if let Some(port) = proxy_port {
        let proxy_url = format!("http://127.0.0.1:{port}");
        let proxy =
            reqwest::Proxy::all(&proxy_url).map_err(|e| format!("构造代理客户端失败: {e}"))?;
        builder = builder.proxy(proxy);
    } else {
        builder = builder.no_proxy();
    }

    let client = builder
        .build()
        .map_err(|e| format!("创建 HTTP 客户端失败: {e}"))?;

    // 多数机场仅对 GET 返回 Subscription-Userinfo，收到响应头后直接丢弃 Response 不下载正文
    let resp = client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("请求订阅地址失败: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("订阅服务器返回状态码 {}", resp.status()));
    }

    let header_val = resp
        .headers()
        .get("subscription-userinfo")
        .and_then(|v| v.to_str().ok())
        .ok_or_else(|| "响应头中未包含 Subscription-Userinfo 流量字段".to_string())?;

    parse_userinfo_header(header_val)
}

/// 解析标准 Subscription-Userinfo 头，例如：
/// `upload=1234; download=5678; total=107374182400; expire=1799280000`
fn parse_userinfo_header(raw: &str) -> Result<ParsedUserInfo, String> {
    let mut upload = 0u64;
    let mut download = 0u64;
    let mut total = 0u64;
    let mut expire: Option<i64> = None;

    for part in raw.split(';') {
        let Some((k, v)) = part.split_once('=') else {
            continue;
        };
        let key = k.trim().to_ascii_lowercase();
        let val = v.trim();
        match key.as_str() {
            "upload" => {
                if let Ok(n) = val.parse::<u64>() {
                    upload = n;
                }
            }
            "download" => {
                if let Ok(n) = val.parse::<u64>() {
                    download = n;
                }
            }
            "total" => {
                if let Ok(n) = val.parse::<u64>() {
                    total = n;
                }
            }
            "expire" => {
                if let Ok(n) = val.parse::<i64>() {
                    if n > 0 {
                        expire = Some(n);
                    }
                }
            }
            _ => {}
        }
    }

    if total == 0 {
        return Err("订阅返回的流量总额为 0".to_string());
    }

    Ok(ParsedUserInfo {
        upload,
        download,
        total,
        expire,
    })
}

/// 启动后台可选定时静默刷新任务（遵循用户设置的 sub_refresh_interval_mins）
pub fn spawn_subscription_auto_refresh(app: AppHandle, state: Arc<SharedState>) {
    tauri::async_runtime::spawn(async move {
        let mut last_refresh = Instant::now();
        let mut ticker = tokio::time::interval(Duration::from_secs(60));
        loop {
            ticker.tick().await;
            let mins = state
                .settings
                .read()
                .map(|s| s.sub_refresh_interval_mins)
                .unwrap_or(0);
            if mins == 0 {
                continue;
            }
            if last_refresh.elapsed() >= Duration::from_secs(mins as u64 * 60) {
                last_refresh = Instant::now();
                let _ = refresh_subscriptions_now(&app, &state, None).await;
            }
        }
    });
}
