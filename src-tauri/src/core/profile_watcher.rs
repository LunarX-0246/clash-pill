//! Clash Verge Rev 配置文件只读监听器
//! 监听 profiles.yaml、verge.yaml、clash-verge.yaml、config.yaml 变更：
//! - 订阅切换或流量刷新时实时更新订阅进度条与到期日；
//! - 热键或代理守护变更时即时同步防冲突状态。

use notify::{Config, Event, RecommendedWatcher, RecursiveMode, Watcher};
use std::sync::mpsc::channel;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::AppHandle;

use crate::core::discovery::locate_verge_config_dir;
use crate::core::traffic_ws::emit_status;
use crate::core::SharedState;

/// 启动只读文件监听后台线程（带 350ms 防抖避免频繁重读）
pub fn spawn_profile_watcher(app: AppHandle, state: Arc<SharedState>) {
    std::thread::spawn(move || {
        let custom_dir = state
            .settings
            .read()
            .map(|s| s.custom_verge_dir.clone())
            .unwrap_or_default();

        let Some(watch_dir) = locate_verge_config_dir(&custom_dir) else {
            tracing::info!("未找到 Clash Verge Rev 配置目录，跳过文件监听");
            return;
        };

        let (tx, rx) = channel::<notify::Result<Event>>();
        let Ok(mut watcher) = RecommendedWatcher::new(tx, Config::default()) else {
            tracing::warn!("创建配置文件监听器失败");
            return;
        };

        if watcher
            .watch(&watch_dir, RecursiveMode::NonRecursive)
            .is_err()
        {
            tracing::warn!("无法监听目录: {}", watch_dir.display());
            return;
        }

        let mut last_reload = Instant::now() - Duration::from_secs(5);
        for res in rx {
            let Ok(event) = res else { continue };
            let relevant = event.paths.iter().any(|p| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .map(|name| {
                        matches!(
                            name,
                            "profiles.yaml"
                                | "verge.yaml"
                                | "clash-verge.yaml"
                                | "config.yaml"
                        )
                    })
                    .unwrap_or(false)
            });

            if !relevant {
                continue;
            }
            if last_reload.elapsed() < Duration::from_millis(350) {
                continue;
            }
            // 短暂等待 Clash Verge Rev 完成写盘再读取，避免读到半截 YAML
            std::thread::sleep(Duration::from_millis(120));
            last_reload = Instant::now();
            state.reload_verge_snapshot();
            emit_status(&app, &state);
        }
    });
}
