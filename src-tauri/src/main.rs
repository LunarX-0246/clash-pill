// 发布构建下隐藏 Windows 控制台黑窗
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    clash_pill_lib::run();
}
