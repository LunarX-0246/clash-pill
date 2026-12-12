pub mod discovery;
pub mod mihomo_client;
pub mod profile_watcher;
pub mod subscription_refresh;
pub mod traffic_ws;

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

use crate::config::app_settings::AppSettings;
use discovery::{SubscriptionInfo, VergeSnapshot};

/// 推送给前端的实时运行态快照（与前端 src/types/index.ts 中的 RuntimeStatus 对齐）
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeStatus {
    /// 是否已连通 Mihomo 内核
    pub connected: bool,
    /// 当前通信通道："named-pipe" | "http" | "disconnected"
    pub channel: String,
    /// 连接终端描述（例如管道名或 HTTP 地址）
    pub endpoint_label: String,
    /// 出站模式："rule" | "global" | "direct"
    pub mode: String,
    /// 系统代理开关真实状态（来自 Windows 注册表）
    pub system_proxy: bool,
    /// TUN 虚拟网卡真实状态（来自 Mihomo /configs）
    pub tun_enabled: bool,
    /// 实时上传网速（字节/秒）
    pub up_speed: u64,
    /// 实时下载网速（字节/秒）
    pub down_speed: u64,
    /// 当前激活订阅的流量与到期信息（无流量字段时为 None）
    pub subscription: Option<SubscriptionInfo>,
    /// 全部带流量信息的订阅列表（当前激活订阅位于首位，用于多订阅余量速览）
    pub subscriptions: Vec<SubscriptionInfo>,
    /// 出站模式同步策略："hotkey" | "direct"
    pub mode_sync: String,
    /// 系统代理当前采用的同步策略："hotkey" | "direct"
    pub system_proxy_sync: String,
    /// TUN 当前采用的同步策略："hotkey" | "direct"
    pub tun_sync: String,
    /// 已在 Clash Verge Rev 中绑定并识别到的联动热键数量（满分 5 项）
    pub synced_hotkeys_count: u8,
    /// 是否检测到 Clash Verge Rev 开启代理守护且未配置热键（供前端温馨防冲突提醒）
    pub proxy_guard_warning: bool,
}

impl Default for RuntimeStatus {
    fn default() -> Self {
        Self {
            connected: false,
            channel: "disconnected".to_string(),
            endpoint_label: "正在探测 Clash Verge Rev...".to_string(),
            mode: "rule".to_string(),
            system_proxy: false,
            tun_enabled: false,
            up_speed: 0,
            down_speed: 0,
            subscription: None,
            subscriptions: Vec::new(),
            mode_sync: "direct".to_string(),
            system_proxy_sync: "direct".to_string(),
            tun_sync: "direct".to_string(),
            synced_hotkeys_count: 0,
            proxy_guard_warning: false,
        }
    }
}

/// 前端上报的可见玻璃主体矩形（相对主窗口左上角的逻辑像素坐标）及当前显示器缩放比
/// 用于驱动 Win32 像素级鼠标穿透：仅在可见卡片区域内响应鼠标，其余透明画布完全透传到底层应用
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HitRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    #[serde(default = "default_scale")]
    pub scale_factor: f64,
}

fn default_scale() -> f64 {
    1.0
}

impl Default for HitRect {
    fn default() -> Self {
        Self {
            x: 100.0,
            y: 10.0,
            width: 384.0,
            height: 44.0,
            scale_factor: 1.0,
        }
    }
}

/// 切换期乐观保护锁（防止 1 秒网速流或后台轮询在热键生效间隙把旧状态盖回前端导致滑块反复跳动）
#[derive(Debug, Default)]
pub struct PendingLocks {
    pub mode_until: Option<Instant>,
    pub tun_until: Option<Instant>,
    pub proxy_until: Option<Instant>,
}

/// 只读在线刷新后缓存在内存中的最新订阅余量（绝不写回 Clash Verge Rev 磁盘文件）
#[derive(Debug, Clone, Copy)]
pub struct FreshQuota {
    pub upload: u64,
    pub download: u64,
    pub total: u64,
    pub expire: Option<i64>,
}

/// 跨线程共享的全局应用状态容器
pub struct SharedState {
    pub settings: RwLock<AppSettings>,
    pub status: RwLock<RuntimeStatus>,
    pub verge: RwLock<VergeSnapshot>,
    pub hit_rect: RwLock<HitRect>,
    pub locks: RwLock<PendingLocks>,
    pub fresh_quotas: RwLock<HashMap<String, FreshQuota>>,
    pub mihomo: mihomo_client::MihomoClient,
}

impl SharedState {
    pub fn new(settings: AppSettings) -> Arc<Self> {
        let verge = discovery::read_verge_snapshot(&settings.custom_verge_dir);
        let mut status = RuntimeStatus::default();
        apply_verge_meta_to_status(&mut status, &verge, &HashMap::new());

        Arc::new(Self {
            settings: RwLock::new(settings),
            status: RwLock::new(status),
            verge: RwLock::new(verge),
            hit_rect: RwLock::new(HitRect::default()),
            locks: RwLock::new(PendingLocks::default()),
            fresh_quotas: RwLock::new(HashMap::new()),
            mihomo: mihomo_client::MihomoClient::new(),
        })
    }

    /// 写入内存级最新在线刷新余量
    pub fn set_fresh_quota(&self, uid: String, quota: FreshQuota) {
        if let Ok(mut map) = self.fresh_quotas.write() {
            map.insert(uid, quota);
        }
    }

    /// 将当前 verge 快照与内存最新刷新余量合并后写入 status
    pub fn apply_fresh_quotas_to_status(&self) {
        let snap = self.verge.read().map(|v| v.clone()).unwrap_or_default();
        let quotas = self
            .fresh_quotas
            .read()
            .map(|q| q.clone())
            .unwrap_or_default();
        if let Ok(mut st) = self.status.write() {
            apply_verge_meta_to_status(&mut st, &snap, &quotas);
        }
    }

    pub fn lock_mode_for(&self, dur: Duration) {
        if let Ok(mut l) = self.locks.write() {
            l.mode_until = Some(Instant::now() + dur);
        }
    }

    pub fn is_mode_locked(&self) -> bool {
        self.locks
            .read()
            .ok()
            .and_then(|l| l.mode_until)
            .map(|t| Instant::now() < t)
            .unwrap_or(false)
    }

    pub fn lock_tun_for(&self, dur: Duration) {
        if let Ok(mut l) = self.locks.write() {
            l.tun_until = Some(Instant::now() + dur);
        }
    }

    pub fn is_tun_locked(&self) -> bool {
        self.locks
            .read()
            .ok()
            .and_then(|l| l.tun_until)
            .map(|t| Instant::now() < t)
            .unwrap_or(false)
    }

    pub fn lock_proxy_for(&self, dur: Duration) {
        if let Ok(mut l) = self.locks.write() {
            l.proxy_until = Some(Instant::now() + dur);
        }
    }

    pub fn is_proxy_locked(&self) -> bool {
        self.locks
            .read()
            .ok()
            .and_then(|l| l.proxy_until)
            .map(|t| Instant::now() < t)
            .unwrap_or(false)
    }

    /// 刷新 Clash Verge Rev 配置文件快照并同步更新运行态元数据
    pub fn reload_verge_snapshot(&self) -> VergeSnapshot {
        let custom_dir = self
            .settings
            .read()
            .map(|s| s.custom_verge_dir.clone())
            .unwrap_or_default();
        let snap = discovery::read_verge_snapshot(&custom_dir);

        // 若 Clash Verge Rev 自身刚更新了某个订阅的已用流量，清除对应内存旧缓存以 Verge 文件为准
        let prev_subs = self
            .verge
            .read()
            .map(|v| v.subscriptions.clone())
            .unwrap_or_default();
        if let Ok(mut quotas) = self.fresh_quotas.write() {
            for sub in &snap.subscriptions {
                if let Some(old) = prev_subs.iter().find(|p| p.uid == sub.uid) {
                    if old.upload != sub.upload || old.download != sub.download || old.total != sub.total {
                        quotas.remove(&sub.uid);
                    }
                }
            }
        }

        if let Ok(mut v) = self.verge.write() {
            *v = snap.clone();
        }
        let quotas = self
            .fresh_quotas
            .read()
            .map(|q| q.clone())
            .unwrap_or_default();
        if let Ok(mut st) = self.status.write() {
            apply_verge_meta_to_status(&mut st, &snap, &quotas);
        }
        snap
    }
}

/// 将 VergeSnapshot 中的订阅流量与热键协同元数据写入 RuntimeStatus（叠加内存最新刷新值）
fn apply_verge_meta_to_status(
    st: &mut RuntimeStatus,
    snap: &VergeSnapshot,
    quotas: &HashMap<String, FreshQuota>,
) {
    let merged_subs: Vec<SubscriptionInfo> = snap
        .subscriptions
        .iter()
        .cloned()
        .map(|mut sub| {
            if let Some(q) = quotas.get(&sub.uid) {
                sub.upload = q.upload;
                sub.download = q.download;
                sub.total = q.total;
                sub.expire = q.expire.or(sub.expire);
            }
            sub
        })
        .collect();

    let active_sub = merged_subs
        .iter()
        .find(|s| s.is_active)
        .cloned()
        .or_else(|| {
            snap.subscription.clone().map(|mut sub| {
                if let Some(q) = quotas.get(&sub.uid) {
                    sub.upload = q.upload;
                    sub.download = q.download;
                    sub.total = q.total;
                    sub.expire = q.expire.or(sub.expire);
                }
                sub
            })
        });

    st.subscription = active_sub;
    st.subscriptions = merged_subs;
    let mode_all = snap.hotkey_mode_rule.is_some()
        && snap.hotkey_mode_global.is_some()
        && snap.hotkey_mode_direct.is_some();
    st.mode_sync = if mode_all {
        "hotkey".to_string()
    } else {
        "direct".to_string()
    };
    st.system_proxy_sync = if snap.hotkey_system_proxy.is_some() {
        "hotkey".to_string()
    } else {
        "direct".to_string()
    };
    st.tun_sync = if snap.hotkey_tun_mode.is_some() {
        "hotkey".to_string()
    } else {
        "direct".to_string()
    };
    let count = [
        snap.hotkey_mode_rule.is_some(),
        snap.hotkey_mode_global.is_some(),
        snap.hotkey_mode_direct.is_some(),
        snap.hotkey_system_proxy.is_some(),
        snap.hotkey_tun_mode.is_some(),
    ]
    .into_iter()
    .filter(|&b| b)
    .count() as u8;
    st.synced_hotkeys_count = count;
    st.proxy_guard_warning = snap.enable_proxy_guard && snap.hotkey_system_proxy.is_none();
}
