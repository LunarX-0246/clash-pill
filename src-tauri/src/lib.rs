//! clash-pill 后端主入口
//! 负责模块装配、单实例保护、开机自启初始化、系统托盘挂载及各项后台监听协程启动。

mod commands;
mod config;
mod core;
mod system;

use tauri::{LogicalSize, Manager};

use crate::config::app_settings::{load_settings, ui_scale_factor};
use crate::core::profile_watcher::spawn_profile_watcher;
use crate::core::subscription_refresh::spawn_subscription_auto_refresh;
use crate::core::traffic_ws::spawn_background_sync;
use crate::core::SharedState;
use crate::system::proxy_win::spawn_proxy_registry_watcher;
use crate::system::tray::setup_tray;
use crate::system::window_dock::{
    apply_tool_window_style, reset_window_to_top_center, restore_side_window_position,
    spawn_hit_test_watcher, CANVAS_H, CANVAS_W,
};

/// 启动 clash-pill Tauri v2 桌面应用
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // 初始化轻量日志输出（可通过 RUST_LOG 环境变量控制详细程度）
    let _ = tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .try_init();

    let initial_settings = load_settings();
    let shared_state = SharedState::new(initial_settings.clone());

    tauri::Builder::default()
        .manage(shared_state.clone())
        // 单实例保护：重复启动时自动显示已有悬浮窗
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
                let _ = window.set_focus();
            }
        }))
        // Windows 开机自启支持
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec!["--silent"]),
        ))
        .invoke_handler(tauri::generate_handler![
            commands::get_initial_state,
            commands::save_app_settings,
            commands::switch_proxy_mode,
            commands::toggle_system_proxy,
            commands::toggle_tun_mode,
            commands::update_hit_rect,
            commands::dock_window_for_mode,
            commands::finish_window_drag,
            commands::reconnect_mihomo,
            commands::refresh_subscriptions,
            commands::open_clash_verge,
        ])
        .setup(move |app| {
            let app_handle = app.handle().clone();

            // 1. 挂载 Windows 原生系统托盘图标与右键菜单
            if let Err(err) = setup_tray(&app_handle, shared_state.clone()) {
                tracing::error!("初始化系统托盘失败: {err}");
            }

            // 2. 初始化固定透明画布悬浮窗（永不在悬停展开/收起时改尺寸，彻底杜绝闪烁）
            if let Some(window) = app.get_webview_window("main") {
                apply_tool_window_style(&window);
                let _ = window.set_always_on_top(initial_settings.always_on_top);
                let _ = window.set_size(LogicalSize::new(CANVAS_W, CANVAS_H));
                // 应用用户偏好的 WebView2 原生矢量缩放档位（紧凑 / 舒适 / 偏大）
                let _ = window.set_zoom(ui_scale_factor(&initial_settings.ui_scale));
                // 启动首帧默认开启透明穿透，光标移入可见胶囊区域后由守护线程自动恢复交互
                let _ = window.set_ignore_cursor_events(true);

                let is_side_startup = initial_settings.layout_preference == "side";

                if is_side_startup {
                    restore_side_window_position(
                        &window,
                        &initial_settings.dock_edge,
                        initial_settings.pos_x,
                        initial_settings.pos_y,
                    );
                } else {
                    // 灵动岛模式启动即强制锁定在当前主显示器顶部正中（按顶距偏移避开浏览器标签栏）
                    reset_window_to_top_center(&window, initial_settings.pill_top_offset);
                }

                // 延迟极短时间等待前端首帧透明层渲染就绪再显示，避免白闪
                let win_clone = window.clone();
                tauri::async_runtime::spawn(async move {
                    tokio::time::sleep(std::time::Duration::from_millis(90)).await;
                    let _ = win_clone.show();
                });
            }

            // 3. 启动四大后台守护任务：
            //    - Win32 像素级鼠标穿透守护（固定画布零闪烁 + 透明区完全透传点击）
            //    - Windows 系统代理注册表零轮询事件监听
            //    - Clash Verge Rev profiles.yaml / verge.yaml 文件监听
            //    - Mihomo Named Pipe / HTTP 自动发现 + /traffic 实时网速 WebSocket
            spawn_hit_test_watcher(app_handle.clone(), shared_state.clone());
            spawn_proxy_registry_watcher(app_handle.clone(), shared_state.clone());
            spawn_profile_watcher(app_handle.clone(), shared_state.clone());
            spawn_subscription_auto_refresh(app_handle.clone(), shared_state.clone());
            spawn_background_sync(app_handle, shared_state);

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("启动 clash-pill 应用失败");
}
