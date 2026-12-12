//! Clash Verge Rev 无冲突协同模块
//! 职责：
//! 1. 热键原生协同（轨道 A）：将 verge.yaml 中用户配置的全局热键转为 Win32 SendInput 触发，
//!    由 Clash Verge Rev 自身完成系统代理 / TUN 切换，实现 UI、托盘、代理守护与内核 100% 同步；
//! 2. 一键呼出 Clash Verge Rev 主界面：先查找已有窗口置前，若藏于托盘则自动定位并唤起 clash-verge.exe。

use std::path::PathBuf;
use std::process::Command;

/// 触发 Clash Verge Rev 全局热键（例如 "Alt+S"、"Ctrl+Alt+T"）
/// 补充硬件扫描码（MapVirtualKeyW）与按下/抬起节拍，确保 Windows 全局热键钩子稳定响应
#[cfg(windows)]
pub fn trigger_verge_hotkey(combo: &str) -> Result<(), String> {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        MapVirtualKeyW, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP,
        MAPVK_VK_TO_VSC, VIRTUAL_KEY,
    };

    let keys = parse_hotkey_combo(combo)?;
    if keys.is_empty() {
        return Err(format!("无法解析热键组合: {combo}"));
    }

    let make_input = |vk: u16, up: bool| -> INPUT {
        let scan = unsafe { MapVirtualKeyW(vk as u32, MAPVK_VK_TO_VSC) as u16 };
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VIRTUAL_KEY(vk),
                    wScan: scan,
                    dwFlags: if up {
                        KEYEVENTF_KEYUP
                    } else {
                        Default::default()
                    },
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        }
    };

    let down_inputs: Vec<INPUT> = keys.iter().map(|&vk| make_input(vk, false)).collect();
    let up_inputs: Vec<INPUT> = keys.iter().rev().map(|&vk| make_input(vk, true)).collect();

    unsafe {
        let sent_down = SendInput(&down_inputs, std::mem::size_of::<INPUT>() as i32);
        if sent_down == 0 {
            return Err("触发系统热键被 Windows 拦截".to_string());
        }
    }
    std::thread::sleep(std::time::Duration::from_millis(20));
    unsafe {
        let _ = SendInput(&up_inputs, std::mem::size_of::<INPUT>() as i32);
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn trigger_verge_hotkey(_combo: &str) -> Result<(), String> {
    Err("非 Windows 平台暂不支持热键桥接".to_string())
}

/// 将 verge.yaml 热键字符串（如 "Ctrl+Alt+S" / "Alt+T"）解析为 Win32 虚拟键码列表
#[cfg(windows)]
fn parse_hotkey_combo(combo: &str) -> Result<Vec<u16>, String> {
    let mut vks = Vec::new();
    for raw in combo.split('+') {
        let token = raw.trim().to_ascii_uppercase();
        if token.is_empty() {
            continue;
        }
        let vk: u16 = match token.as_str() {
            "CTRL" | "CONTROL" | "COMMANDORCONTROL" => 0x11, // VK_CONTROL
            "ALT" | "OPTION" => 0x12,                        // VK_MENU
            "SHIFT" => 0x10,                                 // VK_SHIFT
            "SUPER" | "WIN" | "META" => 0x5B,                // VK_LWIN
            "SPACE" => 0x20,
            "TAB" => 0x09,
            "ENTER" | "RETURN" => 0x0D,
            "ESC" | "ESCAPE" => 0x1B,
            "-" | "MINUS" => 0xBD,
            "=" | "EQUAL" | "PLUS" => 0xBB,
            "[" => 0xDB,
            "]" => 0xDD,
            ";" => 0xBA,
            "'" => 0xDE,
            "," => 0xBC,
            "." => 0xBE,
            "/" => 0xBF,
            "\\" => 0xDC,
            "`" => 0xC0,
            s if s.starts_with('F') && s.len() <= 3 => {
                let n: u16 = s[1..]
                    .parse()
                    .map_err(|_| format!("不支持的功能键: {token}"))?;
                if (1..=24).contains(&n) {
                    0x6F + n // VK_F1 = 0x70
                } else {
                    return Err(format!("不支持的功能键: {token}"));
                }
            }
            s if s.len() == 1 => {
                let ch = s.as_bytes()[0];
                if ch.is_ascii_alphanumeric() {
                    ch as u16
                } else {
                    return Err(format!("不支持的按键: {token}"));
                }
            }
            _ => return Err(format!("不支持的热键标识: {token}")),
        };
        vks.push(vk);
    }
    Ok(vks)
}

/// 一键唤起 Clash Verge Rev 主窗口
/// 策略：
/// 1. 优先枚举并恢复真正带标题栏（WS_CAPTION）的 Clash Verge 主窗口，避开隐藏的托盘/消息辅助窗口；
/// 2. 若窗口被最小化、隐藏到托盘或因高权限 UIPI 导致跨进程 ShowWindow 受限，
///    则自动从注册表 URL 协议定位 clash-verge.exe 并触发其原生单实例机制自行恢复并置前。
#[cfg(windows)]
pub fn open_clash_verge_window() -> Result<String, String> {
    use windows::Win32::Foundation::{BOOL, HWND, LPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowLongW, GetWindowTextLengthW, GetWindowTextW, IsIconic,
        IsWindowVisible, SetForegroundWindow, ShowWindow, GWL_STYLE, SW_RESTORE, SW_SHOW,
        WS_CAPTION,
    };

    unsafe extern "system" fn enum_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        // 过滤掉无标题栏的隐藏消息/托盘辅助窗口，避免误命中假句柄
        let style = GetWindowLongW(hwnd, GWL_STYLE) as u32;
        if (style & WS_CAPTION.0) == 0 {
            return BOOL(1);
        }
        let len = GetWindowTextLengthW(hwnd);
        if len > 0 {
            let mut buf = vec![0u16; (len + 1) as usize];
            let read = GetWindowTextW(hwnd, &mut buf);
            let title = String::from_utf16_lossy(&buf[..read as usize]);
            if title == "Clash Verge" || title.starts_with("Clash Verge Rev") {
                let out = lparam.0 as *mut Option<HWND>;
                *out = Some(hwnd);
                return BOOL(0);
            }
        }
        BOOL(1)
    }

    let mut found: Option<HWND> = None;
    let mut restored_via_hwnd = false;
    unsafe {
        let _ = EnumWindows(Some(enum_cb), LPARAM(&mut found as *mut _ as isize));
        if let Some(hwnd) = found {
            let was_iconic = IsIconic(hwnd).as_bool();
            let was_visible = IsWindowVisible(hwnd).as_bool();
            if was_iconic {
                let _ = ShowWindow(hwnd, SW_RESTORE);
            } else {
                let _ = ShowWindow(hwnd, SW_SHOW);
            }
            let _ = SetForegroundWindow(hwnd);
            // 若窗口成功从最小化/隐藏恢复为可见非最小化态，说明未受 UIPI 限制
            if (was_visible || IsWindowVisible(hwnd).as_bool()) && !IsIconic(hwnd).as_bool() {
                restored_via_hwnd = true;
            }
        }
    }

    if restored_via_hwnd {
        return Ok("已打开Clash主界面".to_string());
    }

    // 兜底/跨权限唤起：通过 clash-verge.exe 自身单实例机制恢复最小化或托盘隐藏窗口
    if let Some(exe) = locate_clash_verge_exe() {
        Command::new(&exe)
            .spawn()
            .map_err(|e| format!("启动 Clash Verge Rev 失败: {e}"))?;
        return Ok("已打开Clash主界面".to_string());
    }

    Err("未找到 Clash Verge Rev 主程序，请手动从系统托盘打开".to_string())
}

#[cfg(not(windows))]
pub fn open_clash_verge_window() -> Result<String, String> {
    Err("仅支持 Windows 平台唤起 Clash Verge Rev".to_string())
}

/// 自动定位 clash-verge.exe（支持任意盘符安装：优先查 URL 协议注册表，再查开机自启与默认目录）
#[cfg(windows)]
fn locate_clash_verge_exe() -> Option<PathBuf> {
    use windows::core::w;
    use windows::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CLASSES_ROOT, HKEY_CURRENT_USER,
        KEY_READ,
    };

    // 1. 优先查询 HKEY_CLASSES_ROOT\clash-verge 与 clash 协议处理器（无论装在哪个盘都能精准命中）
    for subkey in [
        w!("clash-verge\\shell\\open\\command"),
        w!("clash\\shell\\open\\command"),
    ] {
        if let Some(raw) = read_reg_sz(HKEY_CLASSES_ROOT, subkey, windows::core::PCWSTR::null()) {
            if let Some(p) = extract_exe_path(&raw) {
                return Some(p);
            }
        }
    }

    // 2. 查 HKCU Run 开机自启注册表项
    unsafe {
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run"),
            0,
            KEY_READ,
            &mut hkey,
        )
        .is_ok()
        {
            for key_name in [w!("Clash Verge"), w!("Clash Verge Rev"), w!("clash-verge")] {
                let mut size: u32 = 0;
                if RegQueryValueExW(hkey, key_name, None, None, None, Some(&mut size)).is_ok()
                    && size > 2
                {
                    let mut buf = vec![0u16; (size as usize) / 2];
                    if RegQueryValueExW(
                        hkey,
                        key_name,
                        None,
                        None,
                        Some(buf.as_mut_ptr() as *mut u8),
                        Some(&mut size),
                    )
                    .is_ok()
                    {
                        let raw = String::from_utf16_lossy(&buf)
                            .trim_end_matches('\0')
                            .trim()
                            .to_string();
                        if let Some(p) = extract_exe_path(&raw) {
                            let _ = RegCloseKey(hkey);
                            return Some(p);
                        }
                    }
                }
            }
            let _ = RegCloseKey(hkey);
        }
    }

    // 3. 常见标准安装位置回退
    let mut candidates = vec![
        PathBuf::from(r"C:\Program Files\Clash Verge\clash-verge.exe"),
        PathBuf::from(r"C:\Program Files (x86)\Clash Verge\clash-verge.exe"),
    ];
    if let Some(local_app) = dirs::data_local_dir() {
        candidates.push(local_app.join("Clash Verge").join("clash-verge.exe"));
        candidates.push(
            local_app
                .join("Programs")
                .join("Clash Verge")
                .join("clash-verge.exe"),
        );
    }

    candidates.into_iter().find(|p| p.exists())
}

/// 读取指定注册表键的字符串值（value_name 为空指针时读取默认值）
#[cfg(windows)]
fn read_reg_sz(
    root: windows::Win32::System::Registry::HKEY,
    subkey: windows::core::PCWSTR,
    value_name: windows::core::PCWSTR,
) -> Option<String> {
    use windows::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, KEY_READ,
    };

    unsafe {
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(root, subkey, 0, KEY_READ, &mut hkey).is_err() {
            return None;
        }
        let mut size: u32 = 0;
        let ok_len = RegQueryValueExW(hkey, value_name, None, None, None, Some(&mut size)).is_ok();
        if !ok_len || size <= 2 {
            let _ = RegCloseKey(hkey);
            return None;
        }
        let mut buf = vec![0u16; (size as usize) / 2];
        let ok_val = RegQueryValueExW(
            hkey,
            value_name,
            None,
            None,
            Some(buf.as_mut_ptr() as *mut u8),
            Some(&mut size),
        )
        .is_ok();
        let _ = RegCloseKey(hkey);
        if !ok_val {
            return None;
        }
        Some(
            String::from_utf16_lossy(&buf)
                .trim_end_matches('\0')
                .trim()
                .to_string(),
        )
    }
}

/// 从带引号或带空格路径与启动参数的命令行中提取真实 .exe 路径
#[cfg(windows)]
fn extract_exe_path(cmd: &str) -> Option<PathBuf> {
    let trimmed = cmd.trim();
    let candidate = if let Some(rest) = trimmed.strip_prefix('"') {
        rest.split('"').next()?
    } else if let Some(idx) = trimmed.to_ascii_lowercase().find(".exe") {
        &trimmed[..idx + 4]
    } else {
        trimmed.split_whitespace().next()?
    };
    let path = PathBuf::from(candidate.trim());
    if path.exists() {
        Some(path)
    } else {
        None
    }
}
