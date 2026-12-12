/**
 * clash-pill 应用根容器
 * 苹果灵动岛级「单外壳一体形变」+「固定画布零闪烁」架构：
 * 1. 全程仅渲染唯一一个连续的 .glass-surface 外壳，顶边 100% 钉死在 y = 0：
 *    - 展开时外壳严格从上往下（及侧边向内）平滑延展，绝不向上跳动、绝无双框重影；
 *    - 收起时同一个外壳平滑收回细胶囊，内部控件纯透明度交叉切换，零折行抖动；
 * 2. 窗口始终保持 584×468 固定透明画布，配合 Rust Win32 WS_EX_TRANSPARENT 像素级鼠标穿透，
 *    既彻底消灭 WebView2 缩放闪烁，又保证透明外围点击 100% 透传到底层应用。
 */

import { useCallback, useEffect, useRef } from "react";
import { AnimatePresence, motion } from "framer-motion";
import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  getPillCollapsedWidth,
  PillCollapsedContent,
  PillExpandedContent,
} from "@/components/PillView";
import { SettingsPanel } from "@/components/SettingsPanel";
import {
  SIDE_COLLAPSED_HEIGHT,
  SIDE_COLLAPSED_RADIUS,
  SIDE_COLLAPSED_WIDTH,
  SideCollapsedContent,
  SideExpandedContent,
} from "@/components/SideView";
import {
  invokeDockWindowForMode,
  invokeFinishWindowDrag,
  invokeUpdateHitRect,
  isTauriRuntime,
  subscribeCursorHover,
  subscribeOutsideClick,
} from "@/services/tauriBridge";
import { useAppStore } from "@/stores/useAppStore";
import { MODE_META, UI_SCALE_FACTOR } from "@/types";
import { computeSubscriptionMetrics } from "@/utils/format";

/** 固定透明画布尺寸（与 Rust window_dock.rs CANVAS_W / CANVAS_H 保持一致，容纳最大 1.12x 缩放） */
const CANVAS_W = 680;
const CANVAS_PAD = 10;

/** 悬停触发防误触延迟（毫秒） */
const HOVER_OPEN_DELAY_MS = 130;
/** 鼠标移出后延迟收起时间（毫秒） */
const HOVER_CLOSE_DELAY_MS = 280;
/** 区分拖拽与点击的像素移动阈值 */
const DRAG_THRESHOLD_PX = 4;

/** 单外壳丝滑形变曲线（快起柔收，无多余回弹晃动） */
const SHELL_TRANSITION = {
  duration: 0.24,
  ease: [0.22, 1, 0.36, 1] as const,
};

export function App() {
  // 原子选择器：刻意不订阅 upSpeed / downSpeed，杜绝每秒网速跳动干扰动画帧率
  const mode = useAppStore((s) => s.status.mode);
  const systemProxy = useAppStore((s) => s.status.systemProxy);
  const tunEnabled = useAppStore((s) => s.status.tunEnabled);
  const subscription = useAppStore((s) => s.status.subscription);
  const subscriptionsCount = useAppStore((s) => s.status.subscriptions.length);
  const isMock = useAppStore((s) => s.status.isMock);
  const statusForSettings = useAppStore((s) =>
    s.settingsOpen ? s.status : null,
  );

  const settings = useAppStore((s) => s.settings);
  const expanded = useAppStore((s) => s.expanded);
  const settingsOpen = useAppStore((s) => s.settingsOpen);
  const multiSubOpen = useAppStore((s) => s.multiSubOpen);
  const toastMessage = useAppStore((s) => s.toastMessage);
  const busyAction = useAppStore((s) => s.busyAction);

  const bootstrap = useAppStore((s) => s.bootstrap);
  const setExpanded = useAppStore((s) => s.setExpanded);
  const setSettingsOpen = useAppStore((s) => s.setSettingsOpen);
  const updateSettings = useAppStore((s) => s.updateSettings);
  const setDockEdge = useAppStore((s) => s.setDockEdge);
  const setRuntimeStatus = useAppStore((s) => s.setRuntimeStatus);
  const switchMode = useAppStore((s) => s.switchMode);
  const toggleSystemProxy = useAppStore((s) => s.toggleSystemProxy);
  const toggleTun = useAppStore((s) => s.toggleTun);
  const reconnect = useAppStore((s) => s.reconnect);
  const openVerge = useAppStore((s) => s.openVerge);
  const getActiveFormFactor = useAppStore((s) => s.getActiveFormFactor);

  const formFactor = getActiveFormFactor();
  const hasSubscription = Boolean(computeSubscriptionMetrics(subscription));

  const openTimerRef = useRef<number | null>(null);
  const closeTimerRef = useRef<number | null>(null);
  const prevFormFactorRef = useRef<string | null>(null);
  const draggedRecentlyRef = useRef(false);

  const clearHoverTimers = useCallback(() => {
    if (openTimerRef.current !== null) {
      window.clearTimeout(openTimerRef.current);
      openTimerRef.current = null;
    }
    if (closeTimerRef.current !== null) {
      window.clearTimeout(closeTimerRef.current);
      closeTimerRef.current = null;
    }
  }, []);

  // 启动时初始化 Rust 状态快照与事件订阅（带 disposed 标记防 StrictMode/HMR 竞态）
  useEffect(() => {
    let disposed = false;
    let cleanup: (() => void) | undefined;
    void bootstrap().then((fn) => {
      if (disposed) {
        fn();
      } else {
        cleanup = fn;
      }
    });
    return () => {
      disposed = true;
      cleanup?.();
    };
  }, [bootstrap]);

  // 形态切换时自动归位：切灵动岛立即锁定顶部正中，切侧边卡自动停靠右侧偏上便于拖动
  useEffect(() => {
    if (!isTauriRuntime()) return;
    if (prevFormFactorRef.current === null) {
      prevFormFactorRef.current = formFactor;
      return;
    }
    if (prevFormFactorRef.current === formFactor) return;
    prevFormFactorRef.current = formFactor;

    void invokeDockWindowForMode(formFactor).then((snap) => {
      if (snap) {
        setDockEdge(snap.dockEdge, snap.posX, snap.posY);
      }
    });
  }, [formFactor, setDockEdge]);

  // 当前 WebView2 矢量缩放倍率（紧凑 0.92 / 舒适 1.0 / 偏大 1.12）
  const scaleFactor = UI_SCALE_FACTOR[settings.uiScale] ?? 1;

  // 计算唯一毛玻璃外壳在当前状态下的精确目标宽高与圆角（DOM 基准像素，由 WebView2 原生缩放）
  const shellW = settingsOpen
    ? 372
    : formFactor === "pill"
      ? expanded
        ? 576
        : getPillCollapsedWidth(systemProxy, tunEnabled, hasSubscription)
      : expanded
        ? 336
        : SIDE_COLLAPSED_WIDTH;

  // 多订阅抽屉展开时的附加高度（严格封顶不超出 568px 固定透明画布）
  const pillMultiExtra =
    multiSubOpen && subscriptionsCount >= 2
      ? Math.min(subscriptionsCount, 4) * 56 + 52
      : 0;
  const sideMultiExtra =
    multiSubOpen && subscriptionsCount >= 2
      ? Math.min(subscriptionsCount, 2) * 56 + 54
      : 0;

  const shellH = settingsOpen
    ? 456
    : formFactor === "pill"
      ? expanded
        ? 134 + pillMultiExtra
        : 42
      : expanded
        ? (hasSubscription ? 296 : 192) + sideMultiExtra
        : SIDE_COLLAPSED_HEIGHT;

  const shellRadius =
    settingsOpen || expanded
      ? 22
      : formFactor === "pill"
        ? 21
        : SIDE_COLLAPSED_RADIUS;

  // 统一边角锚点（唯一真相源，确保外壳、内部内容层、命中矩形与轻提示 100% 同步）：
  // - 灵动岛：永远锁定顶部居中（top center）
  // - 侧边卡（含设置页）：贴左时锚定左上角（top left），贴右与自由悬浮统一锚定右上角（top right）
  const anchorSide: "left" | "right" | "center" =
    formFactor === "pill"
      ? "center"
      : settings.dockEdge === "left"
        ? "left"
        : "right";

  // 上报外壳精确窗口逻辑矩形给 Rust Win32 鼠标穿透守护（乘以当前 WebView2 缩放倍率）
  useEffect(() => {
    if (!isTauriRuntime()) return;

    const pad = CANVAS_PAD * scaleFactor;
    const hitW = shellW * scaleFactor;
    const hitH = shellH * scaleFactor;
    let x: number;
    if (anchorSide === "center") {
      x = (CANVAS_W - hitW) / 2;
    } else if (anchorSide === "right") {
      x = CANVAS_W - pad - hitW;
    } else {
      x = pad;
    }

    void invokeUpdateHitRect(x, pad, hitW, hitH);
  }, [shellW, shellH, scaleFactor, anchorSide]);

  // 同步深/浅色主题（不读取系统偏好，完全由用户手动选择，默认浅色）
  useEffect(() => {
    document.documentElement.dataset.theme =
      settings.theme === "dark" ? "dark" : "light";
  }, [settings.theme]);

  // 同步毛玻璃不透明度与模式环境溢光
  useEffect(() => {
    const root = document.documentElement;
    const meta = MODE_META[mode];
    root.style.setProperty("--glass-opacity", String(settings.glassOpacity));
    root.style.setProperty("--accent-color", meta.color);
    const ambientGlow =
      mode === "rule"
        ? "rgba(34, 201, 133, 0.22)"
        : mode === "global"
          ? "rgba(245, 158, 11, 0.26)"
          : "rgba(148, 163, 184, 0.16)";
    root.style.setProperty("--accent-glow", ambientGlow);
  }, [settings.glassOpacity, mode]);

  // 仅在独立浏览器预览模式模拟柔和网速跳动
  useEffect(() => {
    if (!isMock) return;
    const timer = window.setInterval(() => {
      const up = 8_000 + Math.round(Math.random() * 14_000);
      const down = 2_400_000 + Math.round(Math.random() * 3_800_000);
      setRuntimeStatus({ upSpeed: up, downSpeed: down });
    }, 1400);
    return () => window.clearInterval(timer);
  }, [isMock, setRuntimeStatus]);

  // 窗口失焦自动收起
  useEffect(() => {
    const onBlur = () => {
      clearHoverTimers();
      if (!settingsOpen) {
        setExpanded(false);
      }
    };
    window.addEventListener("blur", onBlur);
    return () => window.removeEventListener("blur", onBlur);
  }, [clearHoverTimers, setExpanded, settingsOpen]);

  const handleHoverEnter = useCallback(() => {
    clearHoverTimers();

    const cur = useAppStore.getState();
    if (cur.settings.expandTrigger === "hover" && !cur.expanded) {
      openTimerRef.current = window.setTimeout(() => {
        setExpanded(true);
      }, HOVER_OPEN_DELAY_MS);
    }
  }, [clearHoverTimers, setExpanded]);

  const handleHoverLeave = useCallback(() => {
    clearHoverTimers();
    const cur = useAppStore.getState();
    if (
      cur.settings.expandTrigger === "hover" &&
      cur.expanded &&
      !cur.settingsOpen
    ) {
      closeTimerRef.current = window.setTimeout(() => {
        setExpanded(false);
      }, HOVER_CLOSE_DELAY_MS);
    }
  }, [clearHoverTimers, setExpanded]);

  // 桌面端由 Rust Win32 无锁光标守护驱动悬停进入/离开，以及外部点击自动收起设置页
  useEffect(() => {
    if (!isTauriRuntime()) return;
    let disposed = false;
    let unlistenHover: (() => void) | undefined;
    let unlistenOutside: (() => void) | undefined;

    void subscribeCursorHover((inside) => {
      if (inside) {
        handleHoverEnter();
      } else {
        handleHoverLeave();
      }
    }).then((fn) => {
      if (disposed) {
        fn();
      } else {
        unlistenHover = fn;
      }
    });

    // 仅在卡片外部真实点击鼠标时收起设置页与展开面板（单纯鼠标移出不会触发）
    void subscribeOutsideClick(() => {
      const cur = useAppStore.getState();
      if (cur.settingsOpen || cur.expanded) {
        clearHoverTimers();
        setSettingsOpen(false);
        setExpanded(false);
      }
    }).then((fn) => {
      if (disposed) {
        fn();
      } else {
        unlistenOutside = fn;
      }
    });

    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape" && useAppStore.getState().settingsOpen) {
        setSettingsOpen(false);
      }
    };
    window.addEventListener("keydown", onKeyDown);

    return () => {
      disposed = true;
      unlistenHover?.();
      unlistenOutside?.();
      window.removeEventListener("keydown", onKeyDown);
    };
  }, [
    clearHoverTimers,
    handleHoverEnter,
    handleHoverLeave,
    setExpanded,
    setSettingsOpen,
  ]);

  // 仅侧边胶囊模式允许自由拖拽，灵动岛模式锁定在顶部居中禁止移动
  const canDrag = formFactor === "side";

  const handleHeaderMouseDown = useCallback(
    (e: React.MouseEvent) => {
      if (!canDrag || e.button !== 0) return;
      draggedRecentlyRef.current = false;
      const startX = e.screenX;
      const startY = e.screenY;

      const onMove = (moveEvent: MouseEvent) => {
        const dx = Math.abs(moveEvent.screenX - startX);
        const dy = Math.abs(moveEvent.screenY - startY);
        if (dx > DRAG_THRESHOLD_PX || dy > DRAG_THRESHOLD_PX) {
          draggedRecentlyRef.current = true;
          clearHoverTimers();
          cleanup();
          if (isTauriRuntime()) {
            void getCurrentWindow()
              .startDragging()
              .then(async () => {
                const snap = await invokeFinishWindowDrag();
                if (snap) {
                  setDockEdge(snap.dockEdge, snap.posX, snap.posY);
                }
              });
          }
        }
      };

      const cleanup = () => {
        window.removeEventListener("mousemove", onMove);
        window.removeEventListener("mouseup", cleanup);
      };

      window.addEventListener("mousemove", onMove);
      window.addEventListener("mouseup", cleanup);
    },
    [canDrag, clearHoverTimers, setDockEdge],
  );

  const handleCollapsedClick = useCallback(() => {
    if (draggedRecentlyRef.current) {
      draggedRecentlyRef.current = false;
      return;
    }
    clearHoverTimers();
    setExpanded(true);
  }, [clearHoverTimers, setExpanded]);

  // 外壳与内部内容层的边角对齐、缩放原点及轻提示停靠位置（全部由 anchorSide 统一驱动）
  const shellAlignClass =
    anchorSide === "right"
      ? "justify-end"
      : anchorSide === "left"
        ? "justify-start"
        : "justify-center";

  const innerAnchorClass =
    anchorSide === "right"
      ? "right-0"
      : anchorSide === "left"
        ? "left-0"
        : "inset-x-0 mx-auto w-max";

  const transformOrigin =
    anchorSide === "right"
      ? "top right"
      : anchorSide === "left"
        ? "top left"
        : "top center";

  const toastAlignClass =
    anchorSide === "right"
      ? "right-[10px]"
      : anchorSide === "left"
        ? "left-[10px]"
        : "inset-x-0 mx-auto";

  const isExpandedLayer = settingsOpen || expanded;
  const layerEnterOffsetX =
    isExpandedLayer && anchorSide === "right"
      ? 10
      : isExpandedLayer && anchorSide === "left"
        ? -10
        : 0;

  const activeLayerKey = settingsOpen
    ? "settings"
    : `${formFactor}-${expanded ? "expanded" : "collapsed"}`;

  return (
    <div
      className={`relative flex h-full w-full items-start p-[10px] ${shellAlignClass}`}
      onContextMenu={(e) => {
        e.preventDefault();
        setSettingsOpen(!settingsOpen);
      }}
      onMouseEnter={!isTauriRuntime() ? handleHoverEnter : undefined}
      onMouseLeave={!isTauriRuntime() ? handleHoverLeave : undefined}
    >
      {/* 唯一连续物理毛玻璃外壳：锁死锚点边角（灵动岛顶中 / 侧边卡右上角或左上角），叠加 DOM onMouseEnter 双保险 */}
      <motion.div
        initial={false}
        animate={{
          width: shellW,
          height: shellH,
          borderRadius: shellRadius,
        }}
        transition={SHELL_TRANSITION}
        style={{ transformOrigin }}
        onMouseEnter={handleHoverEnter}
        className="glass-surface gpu-morph relative overflow-hidden"
      >
        <AnimatePresence initial={false}>
          <motion.div
            key={activeLayerKey}
            initial={{
              opacity: 0,
              scale: isExpandedLayer ? 0.95 : 1,
              x: layerEnterOffsetX,
              y: isExpandedLayer ? -4 : 0,
            }}
            animate={{ opacity: 1, scale: 1, x: 0, y: 0 }}
            exit={{
              opacity: 0,
              scale: isExpandedLayer ? 0.96 : 1,
              x: layerEnterOffsetX,
              pointerEvents: "none",
            }}
            transition={{ duration: 0.18, ease: [0.22, 1, 0.36, 1] }}
            style={{ transformOrigin }}
            className={`absolute top-0 ${innerAnchorClass}`}
          >
            {settingsOpen && statusForSettings ? (
              <SettingsPanel
                settings={settings}
                status={statusForSettings}
                draggable={canDrag}
                onUpdate={updateSettings}
                onBack={() => setSettingsOpen(false)}
                onReconnect={() => void reconnect()}
                onOpenVerge={() => void openVerge()}
                onHeaderMouseDown={handleHeaderMouseDown}
              />
            ) : formFactor === "pill" ? (
              expanded ? (
                <PillExpandedContent
                  busyAction={busyAction}
                  onModeChange={(next) => void switchMode(next)}
                  onToggleSystemProxy={() => void toggleSystemProxy()}
                  onToggleTun={() => void toggleTun()}
                  onOpenVerge={() => void openVerge()}
                  onOpenSettings={() => setSettingsOpen(true)}
                />
              ) : (
                <div style={{ width: shellW }}>
                  <PillCollapsedContent
                    onCollapsedClick={handleCollapsedClick}
                  />
                </div>
              )
            ) : expanded ? (
              <SideExpandedContent
                busyAction={busyAction}
                onHeaderMouseDown={handleHeaderMouseDown}
                onModeChange={(next) => void switchMode(next)}
                onToggleSystemProxy={() => void toggleSystemProxy()}
                onToggleTun={() => void toggleTun()}
                onOpenVerge={() => void openVerge()}
                onOpenSettings={() => setSettingsOpen(true)}
              />
            ) : (
              <SideCollapsedContent
                onHeaderMouseDown={handleHeaderMouseDown}
                onCollapsedClick={handleCollapsedClick}
              />
            )}
          </motion.div>
        </AnimatePresence>
      </motion.div>

      {/* 底部轻提示条（独立绝对定位层，与当前锚点对齐且绝不挤压主外壳） */}
      <AnimatePresence>
        {toastMessage && (
          <motion.div
            initial={{ opacity: 0, y: -4, scale: 0.96 }}
            animate={{ opacity: 1, y: 0, scale: 1 }}
            exit={{ opacity: 0, y: -4, scale: 0.96 }}
            transition={{ duration: 0.16 }}
            style={{ position: "absolute", top: shellH + 16 }}
            className={`glass-surface gpu-morph pointer-events-none w-max rounded-full px-2.5 py-1 text-center text-[13.5px] font-semibold ${
              formFactor === "side" ? "max-w-[260px]" : "max-w-[360px]"
            } ${toastAlignClass}`}
          >
            {toastMessage}
          </motion.div>
        )}
      </AnimatePresence>
    </div>
  );
}

export default App;
