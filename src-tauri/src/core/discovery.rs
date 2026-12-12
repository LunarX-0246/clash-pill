//! Clash Verge Rev 配置自动发现与只读解析模块
//! 职责：
//! 1. 自动定位 Clash Verge Rev 配置目录（兼容标准安装与用户手动覆盖）；
//! 2. 解析 clash-verge.yaml / config.yaml 提取 Named Pipe、External Controller 与 Secret；
//! 3. 解析 verge.yaml 提取混合端口、绕过列表、代理守护状态与全局热键绑定；
//! 4. 解析 profiles.yaml 提取当前激活订阅的名称、流量配额与到期时间。

use serde::{Deserialize, Serialize};
use serde_yaml::Value;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

/// 订阅流量与到期信息（解析自 profiles.yaml 项的 extra 字段，或由只读刷新拉取最新响应头）
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SubscriptionInfo {
    /// 订阅唯一标识（profiles.yaml 中的 uid）
    pub uid: String,
    /// 是否为 Clash Verge Rev 当前激活生效的订阅
    pub is_active: bool,
    pub name: String,
    pub upload: u64,
    pub download: u64,
    pub total: u64,
    pub expire: Option<i64>,
}

/// Clash Verge Rev 配置目录只读快照
#[derive(Debug, Clone, Default)]
pub struct VergeSnapshot {
    /// 识别到的配置目录路径
    pub config_dir: Option<PathBuf>,
    /// 从 clash-verge.yaml 读到的命名管道路径（如 \\.\pipe\verge-mihomo）
    pub controller_pipe: Option<String>,
    /// 从 clash-verge.yaml / config.yaml 读到的 HTTP 外部控制器地址
    pub external_controller: Option<String>,
    /// 外部控制器 Secret
    pub secret: Option<String>,
    /// 代理混合端口（默认 7897）
    pub mixed_port: u16,
    /// Clash Verge Rev 中保存的系统代理绕过列表
    pub system_proxy_bypass: Option<String>,
    /// Clash Verge Rev 是否开启了系统代理守护（防冲突检测依据）
    pub enable_proxy_guard: bool,
    /// verge.yaml 中绑定的「切换系统代理」全局热键（如 "Alt+S"）
    pub hotkey_system_proxy: Option<String>,
    /// verge.yaml 中绑定的「切换 TUN 模式」全局热键（如 "Alt+T"）
    pub hotkey_tun_mode: Option<String>,
    /// verge.yaml 中绑定的「规则模式」全局热键
    pub hotkey_mode_rule: Option<String>,
    /// verge.yaml 中绑定的「全局模式」全局热键
    pub hotkey_mode_global: Option<String>,
    /// verge.yaml 中绑定的「直连模式」全局热键
    pub hotkey_mode_direct: Option<String>,
    /// 当前激活订阅流量信息
    pub subscription: Option<SubscriptionInfo>,
    /// 全部含流量信息或远程链接的订阅列表（当前生效订阅排在首位）
    pub subscriptions: Vec<SubscriptionInfo>,
    /// 各订阅 uid 对应的远程订阅 URL（严格保存在后端内存，绝不暴露给前端）
    pub subscription_urls: HashMap<String, String>,
}

/// 自动定位 Clash Verge Rev 的配置目录
pub fn locate_verge_config_dir(custom_dir: &str) -> Option<PathBuf> {
    let trimmed = custom_dir.trim();
    if !trimmed.is_empty() {
        let p = PathBuf::from(trimmed);
        if p.exists() {
            return Some(p);
        }
    }

    // 标准 Roaming 目录：%APPDATA%\io.github.clash-verge-rev.clash-verge-rev
    if let Some(roaming) = dirs::config_dir() {
        let candidates = [
            roaming.join("io.github.clash-verge-rev.clash-verge-rev"),
            roaming.join("clash-verge-rev"),
            roaming.join("clash-verge"),
        ];
        for dir in candidates {
            if dir.exists() {
                return Some(dir);
            }
        }
    }

    None
}

/// 读取并汇总 Clash Verge Rev 所有只读配置快照
pub fn read_verge_snapshot(custom_dir: &str) -> VergeSnapshot {
    let mut snap = VergeSnapshot {
        mixed_port: 7897,
        ..Default::default()
    };

    let Some(dir) = locate_verge_config_dir(custom_dir) else {
        return snap;
    };
    snap.config_dir = Some(dir.clone());

    // 1. 解析运行态合并配置 clash-verge.yaml（优先）与基础 config.yaml
    for filename in ["clash-verge.yaml", "config.yaml"] {
        let path = dir.join(filename);
        if let Some(val) = read_yaml(&path) {
            if snap.controller_pipe.is_none() {
                snap.controller_pipe = yaml_non_empty_str(&val, "external-controller-pipe");
            }
            if snap.external_controller.is_none() {
                snap.external_controller = yaml_non_empty_str(&val, "external-controller");
            }
            if snap.secret.is_none() {
                snap.secret = yaml_non_empty_str(&val, "secret");
            }
            if let Some(port) = val
                .get("mixed-port")
                .or_else(|| val.get("port"))
                .and_then(|v| v.as_u64())
            {
                if port > 0 && port <= 65535 {
                    snap.mixed_port = port as u16;
                }
            }
        }
    }

    // 2. 解析 verge.yaml（UI 设置、自定义混合端口、代理守护与全局热键）
    if let Some(verge_val) = read_yaml(&dir.join("verge.yaml")) {
        if let Some(port) = verge_val.get("verge_mixed_port").and_then(|v| v.as_u64()) {
            if port > 0 && port <= 65535 {
                snap.mixed_port = port as u16;
            }
        }
        snap.system_proxy_bypass = yaml_non_empty_str(&verge_val, "system_proxy_bypass");
        snap.enable_proxy_guard = verge_val
            .get("enable_proxy_guard")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);

        // 解析 hotkeys 列表，常见格式如 "toggle_system_proxy,Alt+S"
        if let Some(seq) = verge_val.get("hotkeys").and_then(|v| v.as_sequence()) {
            for item in seq {
                if let Some(line) = item.as_str() {
                    if let Some((func, combo)) = line.split_once(',') {
                        let func = func.trim();
                        let combo = combo.trim();
                        if combo.is_empty() {
                            continue;
                        }
                        match func {
                            "toggle_system_proxy" => {
                                snap.hotkey_system_proxy = Some(combo.to_string());
                            }
                            "toggle_tun_mode" => {
                                snap.hotkey_tun_mode = Some(combo.to_string());
                            }
                            "clash_mode_rule" => {
                                snap.hotkey_mode_rule = Some(combo.to_string());
                            }
                            "clash_mode_global" => {
                                snap.hotkey_mode_global = Some(combo.to_string());
                            }
                            "clash_mode_direct" => {
                                snap.hotkey_mode_direct = Some(combo.to_string());
                            }
                            _ => {}
                        }
                    }
                }
            }
        }
    }

    // 3. 解析 profiles.yaml 读取当前激活订阅与全部带流量订阅列表
    let (active_sub, all_subs, sub_urls) = parse_all_subscriptions(&dir.join("profiles.yaml"));
    snap.subscription = active_sub;
    snap.subscriptions = all_subs;
    snap.subscription_urls = sub_urls;

    snap
}

/// 从 profiles.yaml 中解析全部带流量信息的订阅及远程 URL（当前生效项排在第一位）
pub fn parse_all_subscriptions(
    path: &Path,
) -> (
    Option<SubscriptionInfo>,
    Vec<SubscriptionInfo>,
    HashMap<String, String>,
) {
    let Some(val) = read_yaml(path) else {
        return (None, Vec::new(), HashMap::new());
    };
    let current_uid = val.get("current").and_then(|v| v.as_str()).unwrap_or("");
    let Some(items) = val.get("items").and_then(|v| v.as_sequence()) else {
        return (None, Vec::new(), HashMap::new());
    };

    let mut active: Option<SubscriptionInfo> = None;
    let mut list: Vec<SubscriptionInfo> = Vec::new();
    let mut urls: HashMap<String, String> = HashMap::new();

    for item in items {
        let Some(uid) = item.get("uid").and_then(|v| v.as_str()) else {
            continue;
        };
        let is_active = uid == current_uid;

        // 记录远程订阅 URL 供后端只读拉取 Subscription-Userinfo 响应头使用
        if let Some(url) = item
            .get("url")
            .and_then(|v| v.as_str())
            .map(|s| s.trim())
            .filter(|s| s.starts_with("http://") || s.starts_with("https://"))
        {
            urls.insert(uid.to_string(), url.to_string());
        }

        let Some(extra) = item.get("extra") else {
            continue;
        };
        let total = extra.get("total").and_then(|v| v.as_u64()).unwrap_or(0);
        if total == 0 {
            continue;
        }
        let upload = extra.get("upload").and_then(|v| v.as_u64()).unwrap_or(0);
        let download = extra.get("download").and_then(|v| v.as_u64()).unwrap_or(0);
        let expire = extra
            .get("expire")
            .and_then(|v| v.as_i64())
            .filter(|&ts| ts > 0);
        let name = item
            .get("name")
            .and_then(|v| v.as_str())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("当前订阅")
            .to_string();

        let info = SubscriptionInfo {
            uid: uid.to_string(),
            is_active,
            name,
            upload,
            download,
            total,
            expire,
        };
        if is_active {
            active = Some(info.clone());
        }
        list.push(info);
    }

    // 将当前生效订阅稳定置顶
    list.sort_by_key(|item| !item.is_active);
    (active, list, urls)
}

/// 枚举 Windows 系统中所有与 verge-mihomo 相关的活动命名管道候选名
pub fn discover_candidate_pipes(snap: &VergeSnapshot) -> Vec<String> {
    let mut pipes = Vec::new();
    if let Some(p) = &snap.controller_pipe {
        pipes.push(normalize_pipe_path(p));
    }

    // 扫描 \\.\pipe\ 目录以兼容新版 Clash Verge Rev 带随机哈希后缀的 sidecar 管道
    #[cfg(windows)]
    if let Ok(entries) = fs::read_dir(r"\\.\pipe\") {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            let lower = name.to_ascii_lowercase();
            if lower.contains("verge-mihomo") || lower.contains("clash-verge-mihomo") {
                let full = format!(r"\\.\pipe\{name}");
                if !pipes.iter().any(|x| x.eq_ignore_ascii_case(&full)) {
                    pipes.push(full);
                }
            }
        }
    }

    let default_pipe = r"\\.\pipe\verge-mihomo".to_string();
    if !pipes.iter().any(|x| x.eq_ignore_ascii_case(&default_pipe)) {
        pipes.push(default_pipe);
    }
    pipes
}

/// 标准化命名管道路径，确保以 \\.\pipe\ 开头
fn normalize_pipe_path(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.starts_with(r"\\.\pipe\") {
        trimmed.to_string()
    } else {
        format!(r"\\.\pipe\{}", trimmed.trim_start_matches(['\\', '/']))
    }
}

/// 标准化 HTTP External Controller 地址（兼容 ":9097"、"127.0.0.1:9097"、"http://..."）
pub fn normalize_http_base(raw: &str) -> Option<String> {
    let trimmed = raw.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        Some(trimmed.to_string())
    } else if let Some(port_only) = trimmed.strip_prefix(':') {
        Some(format!("http://127.0.0.1:{port_only}"))
    } else if trimmed.starts_with("0.0.0.0:") {
        Some(format!("http://127.0.0.1:{}", &trimmed["0.0.0.0:".len()..]))
    } else {
        Some(format!("http://{trimmed}"))
    }
}

fn read_yaml(path: &Path) -> Option<Value> {
    let content = fs::read_to_string(path).ok()?;
    serde_yaml::from_str::<Value>(&content).ok()
}

fn yaml_non_empty_str(val: &Value, key: &str) -> Option<String> {
    val.get(key)
        .and_then(|v| v.as_str())
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
}
