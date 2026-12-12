<div align="center">

<img src="src-tauri/icons/128x128@2x.png" alt="clash-pill icon" width="84" height="84" />

# clash-pill

**专为 Clash Verge Rev（Mihomo 内核）打造的 Windows 双形态毛玻璃悬浮小组件**

[![License: MIT](https://img.shields.io/badge/License-MIT-22c985.svg)](LICENSE)
[![Platform](https://img.shields.io/badge/Platform-Windows%2010%2F11-0078d4.svg)](#安装与使用)
[![Built with Tauri v2](https://img.shields.io/badge/Built%20with-Tauri%20v2-ffc131.svg)](https://v2.tauri.app/)
[![Mihomo Core](https://img.shields.io/badge/Core-Clash%20Verge%20Rev%20%2F%20Mihomo-10b981.svg)](https://github.com/clash-verge-rev/clash-verge-rev)

简体中文 · [English](README_EN.md) · [二次开发指南](docs/DEVELOPMENT.md) · [更新日志](CHANGELOG.md)

</div>

---

## 效果图展示

### 1. 灵动岛横向态（Pill 模式 · 锁定屏幕顶部正中）
收起时为超薄无外阴影磨砂胶囊条，单行等宽呈现「模式状态灯 + 代理/TUN 徽章 + 实时代理网速 + 剩余流量圆环」，默认下移 `32px` 避开浏览器标签栏并支持 `0~120px` 实时微调；悬停/点击向下单外壳丝滑形变为两排横向控制面板：

![灵动岛横向态预览](docs/images/preview-pill.jpg)

### 2. 侧边卡片态（Side 模式 · 自由拖拽与边缘吸附）
收起时为 `162 × 54px` 双行紧凑磨砂微卡片（上行显示状态灯、当前模式与 `代理`/`TUN` 徽章，下行显示双列等宽实时网速）；支持自由拖拽、左右边缘自动吸附与位置记忆，展开时锁死右上角（贴左时锁死左上角）向屏幕内侧展开为四段式竖向磨砂控制卡片：

![侧边卡片态预览](docs/images/preview-side.jpg)

---

## 核心亮点

- **双形态丝滑单外壳形变**
  - **灵动岛横向态（Pill）**：锁定停靠在屏幕顶部正中防误拖，支持 `0~120px` 顶距偏移实时微调（默认 `32px` 对齐浏览器网址栏），单行集成「状态灯 + 代理/TUN 双徽章 + 加粗矢量箭头实时网速 + 剩余流量圆环」，网速跳动 `0px` 不抖动。
  - **侧边微卡片态（Side）**：紧凑双行微卡片设计，支持自由拖拽、左右边缘自动吸附与多显示器位置记忆；停靠右侧或自由悬浮时锚定右上角向左下方优雅展开，贴左时锚定左上角向右下方展开。
  - **零闪烁、零遮挡底层窗口引擎**：采用固定透明画布 + 无锁 Win32 像素级鼠标穿透守护（`set_ignore_cursor_events`）+ `WS_EX_TOOLWINDOW` 样式，不占任务栏与 `Alt+Tab`，彻底消除 WebView2 缩放闪烁，透明外围点击 100% 透传至下方应用。
  - **双展开交互 + 外部点击收起**：支持在设置页一键切换「悬停展开（带防误触延迟）」与「点击展开（零误触）」；打开设置面板后鼠标移出不会误关，点击外部任意区域或按 `Esc` 自动收起。
- **纯净毛玻璃质感、防呆状态灯与三档原生矢量缩放**
  - 纯净无外围阴影的玻璃描边与顶部内高光，支持浅色（默认）/ 深色手动切换与玻璃浓度滑块调节。
  - 内置 **「界面大小」三档调节（紧凑 / 舒适 / 偏大）**，底层直调 WebView2 原生 DirectWrite 矢量缩放，大屏/高分屏下字体与图标依然刀锋级锐利。
  - 状态灯一眼区分出站模式：**翠绿 = 规则（Rule）**、**琥珀橙呼吸光 = 全局（Global，防忘切偷跑流量）**、**雾灰 = 直连（Direct）**。
- **开箱即用，深度协同 Clash Verge Rev**
  - **零配置 Named Pipe 自动直连**：优先自动发现并直连 Clash Verge Rev 的 Windows 命名管道（`\\.\pipe\verge-mihomo` 及新版 sidecar 管道），无需手动配置外部控制端口或 Secret；同时支持自动/手动回退至 HTTP External Controller。
  - **防冲突双轨同步 + 乐观锁防回弹**：
    - 实时监听 Windows 注册表事件（`RegNotifyChangeKeyValue` 零轮询）与 Mihomo `/configs` 真实状态，绝不虚报；
    - 自动识别 `verge.yaml` 中绑定的 5 项全局热键实现与 Clash Verge Rev 主界面、托盘、代理守护五端 100% 实时双向同步；未配热键时自动直连内核控制，并在检测到代理守护或未启服务模式时给出清晰提示。
- **实时代理网速与多订阅余量监控**
  - 通过 Mihomo WebSocket `/traffic` 实时刷新代理上传/下载速率（最小 `K/s`，自动进位 `M/s` / `G/s`），断线与休眠唤醒后自动指数退避重连。
  - **严格只读**监听 `profiles.yaml` 展示当前订阅原名、已用/总流量进度条、剩余圆环与到期日期（无流量字段时自动优雅隐藏）。
  - **悬停在线只读刷新 + 多订阅余量速览**：悬停订阅卡片点击 `↻` 可只读拉取最新 `Subscription-Userinfo` 响应头（绝不改动 Verge 配置文件，直连失败自动走本机代理兜底），支持配置 `关闭 / 30分 / 60分` 定时静默刷新；存在多个带流量订阅时自动出现 `1/N ▾` 角标，点击即可原地展开全部订阅余量速览与一键「全部刷新」。
- **极致轻量工程化**
  - 基于 **Tauri v2 + Rust + React** 构建，复用 Windows 内置 WebView2，安装包与便携版仅数 MB；原生系统托盘 + 开机自启 + 单实例保护。

---

## 安装与使用

### 方式一：从 Releases 直接下载（推荐）

前往 [GitHub Releases](https://github.com/LunarX-0246/clash-pill/releases) 下载最新版本：

- **安装版**：`clash-pill_x.x.x_x64-setup.exe`（标准 Windows 安装向导，支持一键卸载）
- **便携版**：`clash-pill_x.x.x_x64-portable.zip`（解压后直接双击 `clash-pill.exe` 运行）

> **运行要求**：Windows 10 (1903+) 或 Windows 11 64 位，并已安装运行 [Clash Verge Rev](https://github.com/clash-verge-rev/clash-verge-rev)（Windows 11 已自带 WebView2 运行时）。

### 方式二：与 Clash Verge Rev 达到「100% 零冲突双向同步」的最佳配置（推荐）

`clash-pill` 装好即可直接运行。如果你在 Clash Verge Rev 中开启了 **「系统代理守护」**，或者希望在小组件里点击 **「规则 / 全局 / 直连 / 系统代理 / TUN 网卡」** 时 Clash Verge Rev 主界面按钮也实时同步跳动，只需在 Clash Verge Rev 中做一次 10 秒钟配置：

1. 打开 Clash Verge Rev → **设置** → **热键设置**；
2. 开启「启用全局热键」，并给以下 **5 项** 绑定不常用的全局快捷键（例如 `Ctrl+Alt+Shift+1/2/3/S/T`）：
   - **规则模式**（`clash_mode_rule`）
   - **全局模式**（`clash_mode_global`）
   - **直连模式**（`clash_mode_direct`）
   - **打开/关闭系统代理**（`toggle_system_proxy`）
   - **打开/关闭 TUN 模式**（`toggle_tun_mode`）
3. `clash-pill` 会自动监听 `verge.yaml` 识别这 5 项热键，此后在小组件点击任意模式或开关，Clash Verge Rev 主界面、托盘、`verge.yaml`、代理守护与内核将**五端实时同步**（可在 `clash-pill` 设置页随时查看绿色状态徽章 `已全量联动 (5/5)`）。

### 快捷操作速览

| 操作 | 效果 |
| :--- | :--- |
| 设置页 / 托盘切换「灵动岛 / 侧边卡」 | 在顶部居中锁定灵动岛与可自由拖拽双行侧边微卡片之间一键切换 |
| 侧边卡模式下拖拽至屏幕左/右边缘 | 自动吸附边缘并记住坐标，右侧/自由态锚定右上角向左下展开 |
| 右键点击悬浮窗 / 点击右上角齿轮 | 打开内嵌设置面板（形态、悬停/点击展开、浅/深色、界面大小、顶距偏移、玻璃浓度等） |
| 打开设置页后点击外部任意位置 / 按 `Esc` | 平滑收起设置页回到胶囊态（单纯鼠标移出不会误关） |
| 悬停订阅卡片点击 `↻` / 点击 `1/N ▾` | 只读刷新最新剩余流量，或原地展开全部多订阅余量速览与「全部刷新」 |
| 点击右上角外链小图标 | 一键呼出 / 恢复 Clash Verge Rev 主窗口（支持管理员权限窗口与任意盘符安装） |
| 单击 / 右键系统托盘图标 | 单击快速显示或隐藏悬浮窗；右键重置位置、切换模式/形态、退出程序 |

---

## 常见问题排查（FAQ）

<details>
<summary><b>1. 小组件显示「离线 / 内核未连接」怎么办？</b></summary>

1. 确认 Clash Verge Rev 已经启动且 Mihomo 内核处于运行状态；
2. 如果你使用的是便携版 Clash Verge Rev（配置目录不在 `%APPDATA%\io.github.clash-verge-rev.clash-verge-rev`），请打开 `clash-pill` 设置 → 展开「高级」→ 填入你的 Clash Verge Rev 配置目录，或直接填入外部控制地址（如 `http://127.0.0.1:9097`）与 Secret，点击右上角状态徽章重连即可。
</details>

<details>
<summary><b>2. 点击「TUN 网卡」后开关自动弹回关闭？</b></summary>

在 Windows 上创建 TUN 虚拟网卡需要管理员或系统服务权限。请先在 Clash Verge Rev 的 **设置** 中安装并开启 **「服务模式（Service Mode）」**（或者以管理员权限运行 Clash Verge Rev），然后再切换即可正常生效。
</details>

<details>
<summary><b>3. 关闭「系统代理」几十秒后又自动重新打开？</b></summary>

这是因为你在 Clash Verge Rev 中开启了 **「系统代理守护（Proxy Guard）」**，它会定时强制恢复注册表代理状态。建议按照上方「最佳配置」在 Clash Verge Rev 热键设置中绑定 `打开/关闭系统代理` 快捷键（`clash-pill` 会自动识别并走热键原生联动），或关闭 Clash Verge Rev 中的系统代理守护。
</details>

<details>
<summary><b>4. 订阅流量进度条没有显示，或者数值比实际旧？</b></summary>

- **没有显示**：订阅流量数据解析自 Clash Verge Rev 的 `profiles.yaml` 中订阅的 `extra` 字段（来源于机场下发的 `Subscription-Userinfo` 响应头）。本地配置或未下发流量头的机场会自动优雅隐藏进度条与圆环，不影响其他功能。
- **想看实时最新余量**：将鼠标移到订阅卡片上点击右侧出现的 `↻` 图标（或在多订阅抽屉点击「全部刷新」），即可只读获取机场服务器最新流量头；也可以在设置页把 **「余量自动刷新」** 设为 `30分` 或 `60分` 静默定时更新。
</details>

<details>
<summary><b>5. 插拔外接显示器后找不到悬浮窗了怎么办？</b></summary>

右键点击 Windows 右下角系统托盘中的 `clash-pill` 图标，选择 **「重置位置到顶部居中」** 即可立刻把悬浮窗召回当前主屏幕顶部居中。
</details>

---

## 二次开发与本地构建

完整架构说明、目录解析、环境搭建与发布流程请查阅 **[docs/DEVELOPMENT.md](docs/DEVELOPMENT.md)**。

```powershell
# 1. 克隆仓库
git clone https://github.com/LunarX-0246/clash-pill.git
cd clash-pill

# 2. 安装前端依赖
npm install

# 3. 启动本地开发模式（前端热重载 + Rust 桌面窗口）
npm run tauri:dev

# 4. 打包 Windows 发布版（NSIS 安装包 + 独立 exe）
npm run tauri:build
```

---

## 开源协议

本项目基于 [MIT License](LICENSE) 开源，欢迎提交 Issue 与 Pull Request！
