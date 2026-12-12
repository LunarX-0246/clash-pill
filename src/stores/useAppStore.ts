/**
 * 全局应用状态管理（Zustand）
 * 统一管理 Clash Verge Rev 实时运行态、界面展开/设置状态及配置持久化同步
 */

import { create } from "zustand";
import {
  fetchInitialState,
  invokeOpenClashVerge,
  invokeReconnectMihomo,
  invokeRefreshSubscriptions,
  invokeSwitchMode,
  invokeToggleSystemProxy,
  invokeToggleTun,
  isTauriRuntime,
  persistAppSettings,
  subscribeRuntimeStatus,
  subscribeSettingsUpdated,
} from "@/services/tauriBridge";
import type {
  ActiveFormFactor,
  AppSettings,
  DockEdge,
  ProxyMode,
  RuntimeStatus,
} from "@/types";

/** 默认用户配置（首次启动默认灵动岛横向态） */
export const DEFAULT_SETTINGS: AppSettings = {
  layoutPreference: "pill",
  expandTrigger: "hover",
  theme: "light",
  uiScale: "normal",
  glassOpacity: 0.78,
  alwaysOnTop: true,
  autoStart: false,
  dockEdge: "top",
  posX: null,
  posY: null,
  pillTopOffset: 32,
  subRefreshIntervalMins: 0,
  customVergeDir: "",
  customControllerUrl: "",
  customSecret: "",
};

/** 仅在纯浏览器预览非 Tauri 环境时使用的演示数据 */
const MOCK_BROWSER_STATUS: RuntimeStatus = {
  connected: true,
  channel: "named-pipe",
  endpointLabel: "\\\\.\\pipe\\verge-mihomo",
  mode: "rule",
  systemProxy: false,
  tunEnabled: true,
  upSpeed: 12_697,
  downSpeed: 5_033_164,
  subscription: {
    uid: "mock-sub-1",
    isActive: true,
    name: "US ISP 订阅",
    upload: Math.round(0.39 * 1024 ** 3),
    download: Math.round(1.9 * 1024 ** 3),
    total: 100 * 1024 ** 3,
    expire: Math.floor(new Date("2027-01-07T00:00:00Z").getTime() / 1000),
  },
  subscriptions: [
    {
      uid: "mock-sub-1",
      isActive: true,
      name: "US ISP 订阅",
      upload: Math.round(0.39 * 1024 ** 3),
      download: Math.round(1.9 * 1024 ** 3),
      total: 100 * 1024 ** 3,
      expire: Math.floor(new Date("2027-01-07T00:00:00Z").getTime() / 1000),
    },
  ],
  modeSync: "direct",
  systemProxySync: "direct",
  tunSync: "direct",
  syncedHotkeysCount: 0,
  proxyGuardWarning: false,
  isMock: true,
};

/** Tauri 桌面端启动瞬间的真实初始占位态（几毫秒内会被 Rust 真数据覆盖） */
const INITIAL_DESKTOP_STATUS: RuntimeStatus = {
  connected: false,
  channel: "disconnected",
  endpointLabel: "正在连接 Clash Verge Rev...",
  mode: "rule",
  systemProxy: false,
  tunEnabled: false,
  upSpeed: 0,
  downSpeed: 0,
  subscription: null,
  subscriptions: [],
  modeSync: "direct",
  systemProxySync: "direct",
  tunSync: "direct",
  syncedHotkeysCount: 0,
  proxyGuardWarning: false,
  isMock: false,
};

interface AppStore {
  status: RuntimeStatus;
  settings: AppSettings;
  expanded: boolean;
  settingsOpen: boolean;
  multiSubOpen: boolean;
  toastMessage: string | null;
  busyAction: string | null;
  /** 正在在线刷新的订阅标识："all" | 单个 uid | null */
  refreshingSubKey: string | null;

  getActiveFormFactor: () => ActiveFormFactor;
  bootstrap: () => Promise<() => void>;

  setExpanded: (expanded: boolean) => void;
  setSettingsOpen: (open: boolean) => void;
  setMultiSubOpen: (open: boolean) => void;
  showToast: (message: string, durationMs?: number) => void;
  setRuntimeStatus: (patch: Partial<RuntimeStatus>) => void;
  updateSettings: (patch: Partial<AppSettings>) => void;
  setDockEdge: (edge: DockEdge, posX?: number, posY?: number) => void;

  switchMode: (mode: ProxyMode) => Promise<void>;
  toggleSystemProxy: () => Promise<void>;
  toggleTun: () => Promise<void>;
  reconnect: () => Promise<void>;
  refreshSubscriptions: (uid?: string) => Promise<void>;
  openVerge: () => Promise<void>;
}

let toastTimer: number | null = null;
let saveDebounceTimer: number | null = null;

export const useAppStore = create<AppStore>((set, get) => ({
  status: isTauriRuntime() ? INITIAL_DESKTOP_STATUS : MOCK_BROWSER_STATUS,
  settings: DEFAULT_SETTINGS,
  expanded: false,
  settingsOpen: false,
  multiSubOpen: false,
  toastMessage: null,
  busyAction: null,
  refreshingSubKey: null,

  getActiveFormFactor: () => {
    const { layoutPreference } = get().settings;
    return layoutPreference === "side" ? "side" : "pill";
  },

  bootstrap: async () => {
    if (!isTauriRuntime()) {
      return () => {};
    }

    try {
      const init = await fetchInitialState();
      if (init) {
        set({
          settings: { ...DEFAULT_SETTINGS, ...init.settings },
          status: { ...init.status, isMock: false },
        });
      }
    } catch (err) {
      get().showToast(`初始化读取状态失败：${String(err)}`);
    }

    const unlistenStatus = await subscribeRuntimeStatus((nextStatus) => {
      // 若某个按钮正处于切换保护期，保留该字段的乐观值防止滑块来回跳动
      set((state) => {
        const merged: RuntimeStatus = { ...nextStatus, isMock: false };
        if (state.busyAction === "mode") {
          merged.mode = state.status.mode;
        } else if (state.busyAction === "system-proxy") {
          merged.systemProxy = state.status.systemProxy;
        } else if (state.busyAction === "tun") {
          merged.tunEnabled = state.status.tunEnabled;
        }
        return { status: merged };
      });
    });
    const unlistenSettings = await subscribeSettingsUpdated((nextSettings) => {
      set({ settings: { ...DEFAULT_SETTINGS, ...nextSettings } });
    });

    return () => {
      unlistenStatus();
      unlistenSettings();
    };
  },

  setExpanded: (expanded) =>
    set((state) => ({
      expanded,
      settingsOpen: expanded ? state.settingsOpen : false,
      multiSubOpen: expanded ? state.multiSubOpen : false,
    })),

  setSettingsOpen: (open) =>
    set({
      settingsOpen: open,
      multiSubOpen: false,
      expanded: open ? true : get().expanded,
    }),

  setMultiSubOpen: (open) => set({ multiSubOpen: open }),

  showToast: (message, durationMs = 3200) => {
    if (toastTimer !== null) {
      window.clearTimeout(toastTimer);
    }
    set({ toastMessage: message });
    toastTimer = window.setTimeout(() => {
      set({ toastMessage: null });
      toastTimer = null;
    }, durationMs);
  },

  setRuntimeStatus: (patch) =>
    set((state) => ({
      status: { ...state.status, ...patch },
    })),

  updateSettings: (patch) => {
    const merged: AppSettings = { ...get().settings, ...patch };
    set({ settings: merged });

    if (!isTauriRuntime()) return;
    if (saveDebounceTimer !== null) {
      window.clearTimeout(saveDebounceTimer);
    }
    // 滑块与输入框采用 220ms 轻防抖写盘，避免拖动透明度滑块时频繁落盘
    saveDebounceTimer = window.setTimeout(() => {
      void persistAppSettings(useAppStore.getState().settings).catch((err) => {
        get().showToast(`保存设置失败：${String(err)}`);
      });
    }, 220);
  },

  setDockEdge: (edge, posX, posY) =>
    set((state) => ({
      settings: {
        ...state.settings,
        dockEdge: edge,
        posX: posX ?? state.settings.posX,
        posY: posY ?? state.settings.posY,
      },
    })),

  switchMode: async (mode) => {
    if (!isTauriRuntime()) {
      set((state) => ({ status: { ...state.status, mode } }));
      return;
    }
    const prevMode = get().status.mode;
    set((state) => ({
      status: { ...state.status, mode },
      busyAction: "mode",
    }));
    try {
      const res = await invokeSwitchMode(mode);
      if (res) {
        set({ status: { ...res.status, isMock: false } });
        if (!res.ok) {
          set((state) => ({ status: { ...state.status, mode: prevMode } }));
        }
        if (res.notice) {
          get().showToast(res.notice);
        }
      }
    } catch (err) {
      set((state) => ({ status: { ...state.status, mode: prevMode } }));
      get().showToast(`切换模式失败：${String(err)}`);
    } finally {
      set({ busyAction: null });
    }
  },

  toggleSystemProxy: async () => {
    if (!isTauriRuntime()) {
      set((state) => ({
        status: { ...state.status, systemProxy: !state.status.systemProxy },
      }));
      return;
    }
    const nextProxy = !get().status.systemProxy;
    set((state) => ({
      status: { ...state.status, systemProxy: nextProxy },
      busyAction: "system-proxy",
    }));
    try {
      const res = await invokeToggleSystemProxy();
      if (res) {
        set({ status: { ...res.status, isMock: false } });
        if (res.notice) {
          get().showToast(res.notice, 4500);
        }
      }
    } catch (err) {
      get().showToast(`系统代理切换异常：${String(err)}`);
    } finally {
      set({ busyAction: null });
    }
  },

  toggleTun: async () => {
    if (!isTauriRuntime()) {
      set((state) => ({
        status: { ...state.status, tunEnabled: !state.status.tunEnabled },
      }));
      return;
    }
    const nextTun = !get().status.tunEnabled;
    set((state) => ({
      status: { ...state.status, tunEnabled: nextTun },
      busyAction: "tun",
    }));
    try {
      const res = await invokeToggleTun();
      if (res) {
        set({ status: { ...res.status, isMock: false } });
        if (res.notice) {
          get().showToast(res.notice, 4500);
        }
      }
    } catch (err) {
      get().showToast(`TUN 切换异常：${String(err)}`);
    } finally {
      set({ busyAction: null });
    }
  },

  reconnect: async () => {
    if (!isTauriRuntime()) {
      get().showToast("当前为浏览器预览模式");
      return;
    }
    get().showToast("正在重连内核...", 1800);
    try {
      const next = await invokeReconnectMihomo();
      if (next) {
        set({ status: { ...next, isMock: false } });
        get().showToast(next.connected ? "内核已连接" : "未检测到内核");
      }
    } catch (err) {
      get().showToast(`重连失败：${String(err)}`);
    }
  },

  refreshSubscriptions: async (uid) => {
    const key = uid ?? "all";
    if (get().refreshingSubKey !== null) return;
    if (!isTauriRuntime()) {
      get().showToast("浏览器预览模式无法在线拉取订阅余量");
      return;
    }
    set({ refreshingSubKey: key });
    try {
      const res = await invokeRefreshSubscriptions(uid);
      if (res) {
        set({ status: { ...res.status, isMock: false } });
        if (res.notice) {
          get().showToast(res.notice, 2600);
        }
      }
    } catch (err) {
      get().showToast(`刷新订阅余量失败：${String(err)}`, 3600);
    } finally {
      set({ refreshingSubKey: null });
    }
  },

  openVerge: async () => {
    if (!isTauriRuntime()) {
      get().showToast("浏览器预览模式无法呼出桌面窗口");
      return;
    }
    try {
      const msg = await invokeOpenClashVerge();
      if (msg) get().showToast(msg, 1800);
    } catch (err) {
      get().showToast(String(err), 3800);
    }
  },
}));
