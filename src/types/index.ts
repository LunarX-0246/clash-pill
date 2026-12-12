/**
 * clash-pill 核心领域类型与前后端 IPC 契约定义
 */

/** Mihomo 出站代理模式 */
export type ProxyMode = "rule" | "global" | "direct";

/** 悬浮窗形态模式：灵动岛横向态（顶置居中锁定） / 侧边卡片态（可自由拖拽） */
export type LayoutPreference = "pill" | "side";

/** 实际渲染形态（由 LayoutPreference 与当前停靠边缘共同决定） */
export type ActiveFormFactor = "pill" | "side";

/** 屏幕停靠边缘：顶部居中 / 左侧边缘 / 右侧边缘 / 自由悬浮 */
export type DockEdge = "top" | "left" | "right" | "free";

/** 展开/收起触发方式：悬停自动展开 / 左键点击展开 */
export type ExpandTrigger = "hover" | "click";

/** 主题外观模式（手动切换：浅色 / 深色，默认浅色） */
export type ThemeMode = "light" | "dark";

/** 界面大小档位：紧凑 (0.92x) / 舒适 (1.0x，默认) / 偏大 (1.12x) */
export type UiScale = "compact" | "normal" | "large";

/** 界面大小档位对应的 WebView2 矢量缩放倍率（与 Rust ui_scale_factor 保持完全一致） */
export const UI_SCALE_FACTOR: Record<UiScale, number> = {
  compact: 0.92,
  normal: 1,
  large: 1.12,
};

/** Mihomo 内核连接通道类型 */
export type ConnectionChannel = "named-pipe" | "http" | "disconnected";

/** 同步控制轨道：热键原生协同 / 直连兜底 */
export type SyncStrategy = "hotkey" | "direct";

/** 订阅流量与到期信息（解析自 Clash Verge Rev 的 profiles.yaml 或只读刷新最新头） */
export interface SubscriptionInfo {
  /** 订阅唯一标识（profiles.yaml 中的 uid） */
  uid: string;
  /** 是否为 Clash Verge Rev 当前激活生效的订阅 */
  isActive: boolean;
  /** 当前订阅名称 */
  name: string;
  /** 已用上传字节数 */
  upload: number;
  /** 已用下载字节数 */
  download: number;
  /** 订阅总流量字节数 */
  total: number;
  /** 到期时间 Unix 时间戳（秒），0 或 null 表示无到期信息 */
  expire: number | null;
}

/** 从后端推送的实时运行态数据 */
export interface RuntimeStatus {
  /** 是否成功连接到 Mihomo 内核 */
  connected: boolean;
  /** 当前连接通道（命名管道 / HTTP / 未连接） */
  channel: ConnectionChannel;
  /** 连接诊断提示信息（如端口或错误原因） */
  endpointLabel: string;
  /** 当前出站模式 */
  mode: ProxyMode;
  /** 系统代理是否开启 */
  systemProxy: boolean;
  /** TUN 虚拟网卡是否开启 */
  tunEnabled: boolean;
  /** 实时上传速度（字节/秒） */
  upSpeed: number;
  /** 实时下载速度（字节/秒） */
  downSpeed: number;
  /** 当前激活的订阅流量信息（无流量字段时为 null，前端优雅隐藏） */
  subscription: SubscriptionInfo | null;
  /** 全部带流量信息的订阅列表（当前生效订阅排在第一位，用于多订阅余量速览） */
  subscriptions: SubscriptionInfo[];
  /** 出站模式当前同步方式 */
  modeSync: SyncStrategy;
  /** 当前系统代理同步方式（已检测到 Verge 热键或直连注册表） */
  systemProxySync: SyncStrategy;
  /** 当前 TUN 同步方式 */
  tunSync: SyncStrategy;
  /** 已识别到的 Clash Verge Rev 联动热键数量（0~5） */
  syncedHotkeysCount: number;
  /** 是否检测到 Clash Verge Rev 开启了系统代理守护且未配置热键（用于防冲突提示） */
  proxyGuardWarning: boolean;
  /** 是否处于演示模式（仅在独立浏览器预览非 Tauri 环境时启用） */
  isMock?: boolean;
}

/** 持久化应用配置（与 Rust 端 config/app_settings.rs 结构一一对应） */
export interface AppSettings {
  /** 形态偏好：自动 / 灵动岛 / 侧边卡片 */
  layoutPreference: LayoutPreference;
  /** 展开/收起交互方式：悬停 / 点击 */
  expandTrigger: ExpandTrigger;
  /** 主题模式：浅色 / 深色 */
  theme: ThemeMode;
  /** 界面大小档位：紧凑 / 舒适 / 偏大 */
  uiScale: UiScale;
  /** 毛玻璃基底不透明度（0.55 ~ 0.96） */
  glassOpacity: number;
  /** 是否始终置顶 */
  alwaysOnTop: boolean;
  /** 是否开机自启 */
  autoStart: boolean;
  /** 当前记忆的停靠边缘 */
  dockEdge: DockEdge;
  /** 记忆的窗口左上角逻辑坐标 X */
  posX: number | null;
  /** 记忆的窗口左上角逻辑坐标 Y */
  posY: number | null;
  /** 灵动岛模式顶部垂直偏移（px，默认 32，对齐浏览器网址栏避开标签页） */
  pillTopOffset: number;
  /** 订阅余量定时静默刷新间隔（分钟）：0 = 关闭，30 / 60 */
  subRefreshIntervalMins: number;
  /** 自定义 Clash Verge Rev 配置目录（留空则自动探测） */
  customVergeDir: string;
  /** 手动覆盖外部控制器地址（如 http://127.0.0.1:9097，留空则自动发现） */
  customControllerUrl: string;
  /** 手动覆盖外部控制器 Secret */
  customSecret: string;
}

/** 模式视觉元数据（颜色、标签、提示） */
export interface ModeMeta {
  key: ProxyMode;
  label: string;
  /** 主色调（CSS Hex） */
  color: string;
  /** 状态灯与滑块柔光色 */
  glow: string;
}

export const MODE_META: Record<ProxyMode, ModeMeta> = {
  rule: {
    key: "rule",
    label: "规则",
    color: "#22c985",
    glow: "rgba(34, 201, 133, 0.55)",
  },
  global: {
    key: "global",
    label: "全局",
    color: "#f59e0b",
    glow: "rgba(245, 158, 11, 0.58)",
  },
  direct: {
    key: "direct",
    label: "直连",
    color: "#94a3b8",
    glow: "rgba(148, 163, 184, 0.45)",
  },
};

export const MODE_LIST: ModeMeta[] = [
  MODE_META.rule,
  MODE_META.global,
  MODE_META.direct,
];
