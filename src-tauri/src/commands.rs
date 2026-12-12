//! 暴露给前端的全部 Tauri Commands 接口层
//! 包含：初始状态获取、配置保存与自启同步、模式切换、系统代理/TUN 双轨防冲突切换、
//! 窗口锚点缩放、拖拽贴边吸附以及一键呼出 Clash Verge Rev。

use serde::Serialize;
use std::sync::Arc;
use std::time::Duration;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_autostart::ManagerExt;

use crate::config::app_settings::{save_settings, ui_scale_factor, AppSettings};
use crate::core::subscription_refresh::refresh_subscriptions_now;
use crate::core::traffic_ws::{emit_status, normalize_mode};
use crate::core::{HitRect, RuntimeStatus, SharedState};
use crate::system::proxy_win::{read_system_proxy_enabled, set_system_proxy};
use crate::system::verge_sync::{open_clash_verge_window, trigger_verge_hotkey};
use crate::system::window_dock::{
    dock_window_to_right_side, reset_window_to_top_center, snap_to_nearest_edge,
};

/// 初始化返回载荷
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InitialPayload {
    pub settings: AppSettings,
    pub status: RuntimeStatus,
}

/// 切换系统代理或 TUN 时的操作反馈（含可选的温馨防冲突提醒）
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActionFeedback {
    pub ok: bool,
    pub notice: Option<String>,
    pub status: RuntimeStatus,
}

/// 拖拽贴边吸附返回的新停靠状态
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DockSnapResult {
    pub dock_edge: String,
    pub pos_x: f64,
    pub pos_y: f64,
}

/// 获取应用初始配置与实时运行态快照
#[tauri::command]
pub fn get_initial_state(
    app: AppHandle,
    state: State<'_, Arc<SharedState>>,
) -> Result<InitialPayload, String> {
    // 读取真实开机自启状态同步到配置中
    let actual_autostart = app.autolaunch().is_enabled().unwrap_or(false);
    let mut settings = state
        .settings
        .read()
        .map_err(|_| "读取配置锁失败".to_string())?
        .clone();
    settings.auto_start = actual_autostart;

    let status = state
        .status
        .read()
        .map_err(|_| "读取运行态锁失败".to_string())?
        .clone();

    Ok(InitialPayload { settings, status })
}

/// 保存用户偏好设置并立即应用置顶、开机自启与连接配置变更
#[tauri::command]
pub async fn save_app_settings(
    app: AppHandle,
    state: State<'_, Arc<SharedState>>,
    next: AppSettings,
) -> Result<AppSettings, String> {
    let (prev_verge_dir, prev_ctrl, prev_secret, prev_autostart, prev_top_offset, prev_ui_scale) = {
        let cur = state
            .settings
            .read()
            .map_err(|_| "读取配置失败".to_string())?;
        (
            cur.custom_verge_dir.clone(),
            cur.custom_controller_url.clone(),
            cur.custom_secret.clone(),
            cur.auto_start,
            cur.pill_top_offset,
            cur.ui_scale.clone(),
        )
    };

    // 应用始终置顶、WebView2 原生矢量缩放；灵动岛模式下调节顶距偏移时实时平滑定位
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.set_always_on_top(next.always_on_top);
        if next.ui_scale != prev_ui_scale {
            let _ = win.set_zoom(ui_scale_factor(&next.ui_scale));
        }
        if next.layout_preference == "pill"
            && (next.pill_top_offset - prev_top_offset).abs() > 0.1
        {
            let _ = reset_window_to_top_center(&win, next.pill_top_offset);
        }
    }

    // 应用开机自启状态
    if next.auto_start != prev_autostart {
        let launcher = app.autolaunch();
        let res = if next.auto_start {
            launcher.enable()
        } else {
            launcher.disable()
        };
        if let Err(e) = res {
            tracing::warn!("设置开机自启失败: {e}");
        }
    }

    // 写入内存与磁盘
    {
        let mut guard = state
            .settings
            .write()
            .map_err(|_| "写入配置失败".to_string())?;
        *guard = next.clone();
    }
    save_settings(&next)?;

    // 若用户修改了自定义连接地址、Secret 或配置目录，立即重新探测连接
    if next.custom_verge_dir != prev_verge_dir
        || next.custom_controller_url != prev_ctrl
        || next.custom_secret != prev_secret
    {
        let verge = state.reload_verge_snapshot();
        state.mihomo.clear_endpoint();
        if let Some((ep, cfg)) = state.mihomo.probe_endpoint(&next, &verge).await {
            if let Ok(mut st) = state.status.write() {
                st.connected = true;
                st.channel = ep.channel_name().to_string();
                st.endpoint_label = ep.display_label();
                st.mode = normalize_mode(&cfg.mode);
                st.tun_enabled = cfg.tun.as_ref().map(|t| t.enable).unwrap_or(false);
            }
        }
        emit_status(&app, &state);
    }

    Ok(next)
}

/// 切换出站代理模式（规则 / 全局 / 直连）
/// 乐观加锁防回弹：立即写入目标模式并保护 1.2s，防止期间 /traffic 网速推送把旧模式盖回前端。
#[tauri::command]
pub async fn switch_proxy_mode(
    app: AppHandle,
    state: State<'_, Arc<SharedState>>,
    mode: String,
) -> Result<ActionFeedback, String> {
    let target = normalize_mode(&mode);
    let prev_mode = state
        .status
        .read()
        .map(|s| s.mode.clone())
        .unwrap_or_else(|_| "rule".to_string());

    // 立即乐观写入后端运行态并加保护锁，确保期间的每秒网速广播与定时轮询不会回写旧模式
    state.lock_mode_for(Duration::from_millis(1200));
    if let Ok(mut st) = state.status.write() {
        st.mode = target.clone();
    }

    let verge = state.reload_verge_snapshot();

    // 轨道 A：优先走 Clash Verge Rev 全局热键原生同步
    let hotkey = match target.as_str() {
        "rule" => verge.hotkey_mode_rule.as_deref(),
        "global" => verge.hotkey_mode_global.as_deref(),
        "direct" => verge.hotkey_mode_direct.as_deref(),
        _ => None,
    };

    if let Some(combo) = hotkey {
        if trigger_verge_hotkey(combo).is_ok() {
            // 最多等待 450ms 分次检查内核是否已切换完成（既快又稳，避免反复覆盖）
            for _ in 0..5 {
                tokio::time::sleep(Duration::from_millis(90)).await;
                if let Ok(cfg) = state.mihomo.get_configs().await {
                    if normalize_mode(&cfg.mode) == target {
                        emit_status(&app, &state);
                        let status = state.status.read().map(|s| s.clone()).unwrap_or_default();
                        return Ok(ActionFeedback {
                            ok: true,
                            notice: None,
                            status,
                        });
                    }
                }
            }
        }
    }

    // 轨道 B：直接通过 Mihomo API 热切换内核（兜底确保立即生效）
    if let Err(err) = state.mihomo.patch_mode(&target).await {
        if let Ok(mut st) = state.status.write() {
            st.mode = prev_mode;
        }
        emit_status(&app, &state);
        let status = state
            .status
            .read()
            .map(|s| s.clone())
            .unwrap_or_default();
        return Ok(ActionFeedback {
            ok: false,
            notice: Some(format!("切换模式失败：{err}")),
            status,
        });
    }

    emit_status(&app, &state);
    let status = state
        .status
        .read()
        .map(|s| s.clone())
        .unwrap_or_default();
    Ok(ActionFeedback {
        ok: true,
        notice: None,
        status,
    })
}

/// 切换系统代理（双轨防冲突 + 乐观保护锁防回弹）
#[tauri::command]
pub async fn toggle_system_proxy(
    app: AppHandle,
    state: State<'_, Arc<SharedState>>,
) -> Result<ActionFeedback, String> {
    let verge = state.reload_verge_snapshot();
    let current = read_system_proxy_enabled();
    let target = !current;
    let mut notice: Option<String> = None;

    state.lock_proxy_for(Duration::from_millis(1000));
    if let Ok(mut st) = state.status.write() {
        st.system_proxy = target;
    }

    // 轨道 A：若用户已在 Clash Verge Rev 配置 toggle_system_proxy 热键，走原生热键五端同步
    if let Some(combo) = &verge.hotkey_system_proxy {
        if trigger_verge_hotkey(combo).is_ok() {
            for _ in 0..5 {
                tokio::time::sleep(Duration::from_millis(90)).await;
                if read_system_proxy_enabled() == target {
                    emit_status(&app, &state);
                    let status = state.status.read().map(|s| s.clone()).unwrap_or_default();
                    return Ok(ActionFeedback {
                        ok: true,
                        notice: None,
                        status,
                    });
                }
            }
        }
    }

    // 轨道 B：免配置直连 Windows 注册表
    let port = match state.mihomo.get_configs().await {
        Ok(cfg) if cfg.mixed_port > 0 => cfg.mixed_port,
        _ => verge.mixed_port,
    };
    if let Err(err) = set_system_proxy(target, port, verge.system_proxy_bypass.as_deref()) {
        if let Ok(mut st) = state.status.write() {
            st.system_proxy = current;
        }
        emit_status(&app, &state);
        let status = state.status.read().map(|s| s.clone()).unwrap_or_default();
        return Ok(ActionFeedback {
            ok: false,
            notice: Some(format!("切换系统代理失败：{err}")),
            status,
        });
    }

    if verge.enable_proxy_guard {
        notice = Some(
            "检测到 Clash Verge Rev 已开启「系统代理守护」，建议在 Verge 热键设置中绑定切换系统代理快捷键以防自动还原"
                .to_string(),
        );
    }

    let actual = read_system_proxy_enabled();
    if let Ok(mut st) = state.status.write() {
        st.system_proxy = actual;
    }
    emit_status(&app, &state);

    let status = state.status.read().map(|s| s.clone()).unwrap_or_default();
    Ok(ActionFeedback {
        ok: true,
        notice,
        status,
    })
}

/// 切换 TUN 虚拟网卡模式（双轨协同 + 乐观保护锁防回弹）
#[tauri::command]
pub async fn toggle_tun_mode(
    app: AppHandle,
    state: State<'_, Arc<SharedState>>,
) -> Result<ActionFeedback, String> {
    let verge = state.reload_verge_snapshot();
    let current = state
        .status
        .read()
        .map(|s| s.tun_enabled)
        .unwrap_or(false);
    let target = !current;

    state.lock_tun_for(Duration::from_millis(1500));
    if let Ok(mut st) = state.status.write() {
        st.tun_enabled = target;
    }

    // 轨道 A：优先走 Clash Verge Rev 热键原生协同
    if let Some(combo) = &verge.hotkey_tun_mode {
        if trigger_verge_hotkey(combo).is_ok() {
            for _ in 0..6 {
                tokio::time::sleep(Duration::from_millis(110)).await;
                if let Ok(cfg) = state.mihomo.get_configs().await {
                    let real_tun = cfg.tun.as_ref().map(|t| t.enable).unwrap_or(false);
                    if real_tun == target {
                        emit_status(&app, &state);
                        let status = state.status.read().map(|s| s.clone()).unwrap_or_default();
                        return Ok(ActionFeedback {
                            ok: true,
                            notice: None,
                            status,
                        });
                    }
                }
            }
        }
    }

    // 轨道 B：直接通过 Mihomo API 热切换，随后向内核二次确认真实状态
    if let Err(err) = state.mihomo.patch_tun(target).await {
        if let Ok(mut st) = state.status.write() {
            st.tun_enabled = current;
        }
        emit_status(&app, &state);
        let status = state.status.read().map(|s| s.clone()).unwrap_or_default();
        return Ok(ActionFeedback {
            ok: false,
            notice: Some(format!("切换 TUN 失败：{err}")),
            status,
        });
    }

    tokio::time::sleep(Duration::from_millis(320)).await;
    let real_tun = match state.mihomo.get_configs().await {
        Ok(cfg) => cfg.tun.as_ref().map(|t| t.enable).unwrap_or(target),
        Err(_) => target,
    };

    if let Ok(mut st) = state.status.write() {
        st.tun_enabled = real_tun;
    }
    emit_status(&app, &state);

    let notice = if target && !real_tun {
        Some("内核未能启用 TUN 网卡，请先在 Clash Verge Rev 中开启「服务模式」".to_string())
    } else {
        None
    };

    let status = state.status.read().map(|s| s.clone()).unwrap_or_default();
    Ok(ActionFeedback {
        ok: real_tun == target,
        notice,
        status,
    })
}

/// 上报可见玻璃主体在固定画布中的逻辑矩形，并同步刷新当前屏幕 DPI 缩放比（供无锁穿透守护使用）
#[tauri::command]
pub fn update_hit_rect(
    app: AppHandle,
    state: State<'_, Arc<SharedState>>,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
) -> Result<(), String> {
    if width <= 0.0 || height <= 0.0 {
        return Ok(());
    }
    let scale_factor = app
        .get_webview_window("main")
        .and_then(|w| w.scale_factor().ok())
        .unwrap_or(1.0);
    if let Ok(mut guard) = state.hit_rect.write() {
        *guard = HitRect {
            x,
            y,
            width,
            height,
            scale_factor,
        };
    }
    Ok(())
}

/// 根据切换后的目标形态自动归位：
/// - 灵动岛模式（pill）：强制锁定到屏幕顶部正中，不可拖动；
/// - 侧边胶囊模式（side）：若当前还在顶部则自动停靠至右侧边缘，方便自由拖动。
#[tauri::command]
pub fn dock_window_for_mode(
    app: AppHandle,
    state: State<'_, Arc<SharedState>>,
    target_mode: String,
) -> Result<DockSnapResult, String> {
    let win = app
        .get_webview_window("main")
        .ok_or_else(|| "主窗口不存在".to_string())?;

    if target_mode == "pill" {
        let top_offset = state
            .settings
            .read()
            .map(|s| s.pill_top_offset)
            .unwrap_or(32.0);
        let (x, y) = reset_window_to_top_center(&win, top_offset);
        if let Ok(mut s) = state.settings.write() {
            s.dock_edge = "top".to_string();
            s.pos_x = Some(x);
            s.pos_y = Some(y);
            let _ = save_settings(&s);
        }
        return Ok(DockSnapResult {
            dock_edge: "top".to_string(),
            pos_x: x,
            pos_y: y,
        });
    }

    // 侧边模式：若之前停在顶部或无位置记录，默认优雅停靠在屏幕右缘偏上
    let (cur_edge, cur_x, cur_y) = state
        .settings
        .read()
        .map(|s| (s.dock_edge.clone(), s.pos_x, s.pos_y))
        .unwrap_or_else(|_| ("top".to_string(), None, None));

    if cur_edge == "top" || cur_x.is_none() || cur_y.is_none() {
        let (x, y) = dock_window_to_right_side(&win);
        if let Ok(mut s) = state.settings.write() {
            s.dock_edge = "right".to_string();
            s.pos_x = Some(x);
            s.pos_y = Some(y);
            let _ = save_settings(&s);
        }
        Ok(DockSnapResult {
            dock_edge: "right".to_string(),
            pos_x: x,
            pos_y: y,
        })
    } else {
        let x = cur_x.unwrap_or(0.0);
        let y = cur_y.unwrap_or(0.0);
        let _ = win.set_position(tauri::LogicalPosition::new(x, y));
        Ok(DockSnapResult {
            dock_edge: cur_edge,
            pos_x: x,
            pos_y: y,
        })
    }
}

/// 拖拽松手后执行多显示器智能贴边吸附并持久化记忆位置
#[tauri::command]
pub fn finish_window_drag(
    app: AppHandle,
    state: State<'_, Arc<SharedState>>,
) -> Result<DockSnapResult, String> {
    let win = app
        .get_webview_window("main")
        .ok_or_else(|| "主窗口不存在".to_string())?;
    let hit_rect = state.hit_rect.read().map(|g| *g).unwrap_or_default();
    let (dock_edge, pos_x, pos_y) = snap_to_nearest_edge(&win, hit_rect)?;

    if let Ok(mut s) = state.settings.write() {
        s.dock_edge = dock_edge.clone();
        s.pos_x = Some(pos_x);
        s.pos_y = Some(pos_y);
        let _ = save_settings(&s);
    }

    Ok(DockSnapResult {
        dock_edge,
        pos_x,
        pos_y,
    })
}

/// 手动触发重新探测并连接 Clash Verge Rev / Mihomo 内核
#[tauri::command]
pub async fn reconnect_mihomo(
    app: AppHandle,
    state: State<'_, Arc<SharedState>>,
) -> Result<RuntimeStatus, String> {
    let settings = state
        .settings
        .read()
        .map(|s| s.clone())
        .unwrap_or_default();
    let verge = state.reload_verge_snapshot();
    state.mihomo.clear_endpoint();

    if let Some((ep, cfg)) = state.mihomo.probe_endpoint(&settings, &verge).await {
        if let Ok(mut st) = state.status.write() {
            st.connected = true;
            st.channel = ep.channel_name().to_string();
            st.endpoint_label = ep.display_label();
            st.mode = normalize_mode(&cfg.mode);
            st.tun_enabled = cfg.tun.as_ref().map(|t| t.enable).unwrap_or(false);
        }
    } else if let Ok(mut st) = state.status.write() {
        st.connected = false;
        st.channel = "disconnected".to_string();
        st.endpoint_label = "未检测到 Clash Verge Rev 内核".to_string();
    }

    emit_status(&app, &state);
    Ok(state.status.read().map(|s| s.clone()).unwrap_or_default())
}

/// 手动只读刷新单个订阅（传 uid）或全部订阅（uid 为 None）的最新剩余流量
#[tauri::command]
pub async fn refresh_subscriptions(
    app: AppHandle,
    state: State<'_, Arc<SharedState>>,
    uid: Option<String>,
) -> Result<ActionFeedback, String> {
    match refresh_subscriptions_now(&app, &state, uid.clone()).await {
        Ok((ok_count, total)) => {
            let status = state.status.read().map(|s| s.clone()).unwrap_or_default();
            let notice = if uid.is_some() {
                "余量已刷新".to_string()
            } else if ok_count == total {
                format!("已刷新 {ok_count} 个订阅")
            } else {
                format!("已刷新 {ok_count}/{total} 订阅")
            };
            Ok(ActionFeedback {
                ok: true,
                notice: Some(notice),
                status,
            })
        }
        Err(err) => {
            let status = state.status.read().map(|s| s.clone()).unwrap_or_default();
            Ok(ActionFeedback {
                ok: false,
                notice: Some(format!("刷新余量失败：{err}")),
                status,
            })
        }
    }
}

/// 一键唤起 Clash Verge Rev 主窗口
#[tauri::command]
pub fn open_clash_verge() -> Result<String, String> {
    open_clash_verge_window()
}
