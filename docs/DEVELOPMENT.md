# 二次开发、架构说明与构建指南

本文档面向希望参与贡献、二次定制或本地编译打包 `clash-pill` 的开发者。

---

## 一、技术栈总览

- **桌面容器与系统层**：[Tauri v2](https://v2.tauri.app/) + Rust (`tokio`, `hyper`, `tokio-tungstenite`, `notify`, `windows 0.58`)
- **前端界面与动效**：React 18 + TypeScript + Tailwind CSS v4 + Framer Motion + Zustand + Lucide Icons
- **构建工具**：Vite 6 + Cargo (MSVC)

---

## 二、目录结构与模块职责

```text
clash-pill/
├── .github/workflows/
│   ├── ci.yml                         # Push / PR 自动校验前端构建与 Rust 编译
│   └── release.yml                    # 推送 v* 标签自动打包 NSIS 安装包 + 便携版 zip 并发布 Releases
├── docs/
│   ├── images/                        # 文档预览图资源
│   └── DEVELOPMENT.md                 # 本文档
├── src/                               # 前端渲染层
│   ├── components/
│   │   ├── BrandMark.tsx              # 发光状态灯、胶囊图标、3D 侧边光球与加粗 SVG 网速箭头
│   │   ├── GlassToggle.tsx            # 毛玻璃瓷砖开关组件
│   │   ├── ModeSegmented.tsx          # 规则/全局/直连 弹簧滑块分段条
│   │   ├── PillView.tsx               # 灵动岛横向态（42px 固定等宽胶囊 + 两排展开面板）
│   │   ├── SideView.tsx               # 侧边微卡片态（162×54 双行微卡 + 四段竖向卡片）
│   │   ├── SubscriptionCard.tsx       # 订阅流量进度卡片 + 多订阅余量速览抽屉（只读刷新）
│   │   ├── TrafficRing.tsx            # 剩余流量 SVG 圆环
│   │   └── SettingsPanel.tsx          # 原位毛玻璃内嵌设置面板（形态/触发/主题/缩放/偏移/刷新）
│   ├── services/
│   │   └── tauriBridge.ts             # 前端与 Rust 后端 IPC 封装（兼容纯浏览器预览降级）
│   ├── stores/
│   │   └── useAppStore.ts             # Zustand 全局运行态、乐观合并保护与设置持久化
│   ├── styles/
│   │   └── index.css                  # 深/浅色无外阴影毛玻璃 CSS 变量、环境溢光与动效
│   ├── types/
│   │   └── index.ts                   # 前后端严格对齐的类型契约（含三档界面缩放倍率表）
│   ├── utils/
│   │   └── format.ts                  # K/s 起步紧凑/完整网速、流量体积与到期日格式化
│   └── App.tsx                        # 单外壳一体形变根容器（边角锚点同步、命中区换算、Toast）
└── src-tauri/                         # Rust 后端与 Windows 原生层
    ├── Cargo.toml
    ├── tauri.conf.json                # 固定 680×568 透明无阴影窗口与 NSIS 打包配置
    ├── capabilities/default.json      # 最小权限声明
    └── src/
        ├── config/app_settings.rs     # 小组件配置 JSON 原子读写持久化与原生缩放倍率映射
        ├── core/
        │   ├── discovery.rs           # Clash Verge Rev 目录探测、5 项热键与多订阅 YAML 只读解析
        │   ├── mihomo_client.rs       # Named Pipe 优先 + HTTP 回退双通道客户端
        │   ├── traffic_ws.rs          # /traffic 实时网速 WebSocket + /configs 状态同步（尊重乐观锁）
        │   ├── profile_watcher.rs     # notify 监听 profiles.yaml / verge.yaml 变更
        │   └── subscription_refresh.rs # 只读拉取 Subscription-Userinfo 响应头与定时静默刷新器
        ├── system/
        │   ├── proxy_win.rs           # Windows 系统代理注册表读写与 RegNotifyChangeKeyValue 零轮询监听
        │   ├── verge_sync.rs          # 5 项热键桥接（SendInput + 扫描码）与跨盘/跨权限呼出主窗口
        │   ├── window_dock.rs         # WS_EX_TOOLWINDOW、无锁 Win32 穿透守护、多屏吸附与自由坐标补偿
        │   └── tray.rs                # Windows 原生系统托盘菜单
        ├── commands.rs                # 暴露给前端的所有 Tauri Commands（含乐观保护锁与原生缩放）
        └── lib.rs                     # 应用初始化、安全位置恢复与五大后台守护任务装配
```

---

## 三、本地开发环境搭建（Windows）

1. **Node.js**：推荐 v20+（含 npm）
2. **Visual Studio C++ 生成工具**：安装「使用 C++ 的桌面开发」（含 MSVC 与 Windows 10/11 SDK）
3. **Rust 工具链**：安装 `x86_64-pc-windows-msvc` stable 工具链（`rustup`）
4. **WebView2 Runtime**：Windows 11 系统自带，Windows 10 若缺失可从微软官网安装 Evergreen Runtime

### 常用开发命令

```powershell
# 安装前端依赖
npm install

# 仅启动前端在浏览器中快速调试样式与动效（自动启用演示数据）
npm run dev

# 启动完整 Tauri 桌面端调试（实时连接本机 Clash Verge Rev）
npm run tauri:dev

# 仅检查 TypeScript 与前端生产构建
npm run build

# 仅检查 Rust 后端编译与静态分析
cargo check --manifest-path src-tauri/Cargo.toml

# 打包本地发布版本（生成 NSIS 安装包与独立 exe）
npm run tauri:build
```

打包完成后产物位于：
- 独立便携可执行文件：`src-tauri/target/release/clash-pill.exe`
- Windows NSIS 安装包：`src-tauri/target/release/bundle/nsis/clash-pill_<version>_x64-setup.exe`

---

## 四、核心架构说明

1. **只读原则，绝不写坏用户配置**
   - `clash-pill` 对 Clash Verge Rev 目录下的 `profiles.yaml`、`verge.yaml`、`clash-verge.yaml` 始终保持**严格只读**，不会与运行中的 Clash Verge Rev 产生文件写竞争。
   - 在线订阅余量刷新（`subscription_refresh.rs`）仅在内存中持有订阅 URL 并发送轻量 `HEAD / GET` 只读解析 `Subscription-Userinfo` 响应头，URL 绝不暴露给前端、日志或磁盘，也不回写 `profiles.yaml`。
2. **零闪烁单外壳形变 + 无锁 Win32 鼠标穿透**
   - 窗口全程维持固定逻辑尺寸 `680 × 568`（容纳最大 `1.12x` 缩放及多订阅抽屉），展开/收起绝不调用 `SetWindowPos` 改窗口大小，彻底消除 WebView2 DirectComposition 交换链重建导致的 1 帧闪烁。
   - 前端将可见玻璃主体按当前 WebView2 缩放倍率换算后的矩形上报给后端，独立 16ms 线程仅用无锁 Win32 API（`IsWindowVisible` / `GetWindowRect` / `GetCursorPos` / `GetAsyncKeyState`）实时判定光标进出与外部点击上升沿，仅在穿透状态边沿调用 `window.set_ignore_cursor_events()`。
3. **双通道自动发现顺序**
   - 用户手动填写的 `customControllerUrl`（若非空）
   - Windows Named Pipe（读取 `clash-verge.yaml` 的 `external-controller-pipe` 并扫描 `\\.\pipe\*verge-mihomo*`）
   - `clash-verge.yaml` / `config.yaml` 中的 `external-controller`
   - 本地常见端口兜底（`127.0.0.1:9097`、`127.0.0.1:9090`）
4. **五端实时同步 + 乐观保护锁防回弹**
   - **轨道 A（优先）**：若 `verge.yaml` 的 `hotkeys` 已绑定对应快捷键（规则/全局/直连/系统代理/TUN），通过 Win32 `SendInput`（附带 `MapVirtualKeyW` 硬件扫描码）触发 Clash Verge Rev 原生逻辑，保证 GUI、托盘、代理守护与内核五端完全一致。
   - **轨道 B（兜底）**：系统代理直接读写 `Internet Settings` 注册表并调用 `InternetSetOptionW` 广播生效；模式与 TUN 通过 Mihomo `PATCH /configs` 热切换并二次校验 `GET /configs` 真实状态。
   - 切换瞬间对后端状态加短时乐观保护锁（`PendingLocks`），避免期间每秒 `/traffic` 广播将旧状态回写导致滑块来回跳动。
5. **原生 DirectWrite 矢量缩放**
   - 「界面大小（紧凑 `0.92x` / 舒适 `1.0x` / 偏大 `1.12x`）」由 Rust 后端直接调用 `WebviewWindow::set_zoom`，实现 WebView2 原生矢量重排缩放，既保持文字刀锋级清晰，又不破坏 Framer Motion `layoutId` 坐标空间。

---

## 五、发布新版本（GitHub Actions 自动构建）

仓库已预置 `.github/workflows/release.yml`。每次发布新版本只需：

1. 同步更新版本号：`package.json`、`src-tauri/tauri.conf.json`、`src-tauri/Cargo.toml` 与 `CHANGELOG.md`；
2. 提交变更并推送对应版本号的 Git Tag：
   ```powershell
   git tag v0.1.0
   git push origin main --tags
   ```
3. GitHub Actions 会自动在 `windows-latest` 上编译，并将 **NSIS 安装包** 与 **便携版 zip** 一并发布到 GitHub Releases。
