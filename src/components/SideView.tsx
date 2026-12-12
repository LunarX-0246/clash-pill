/**
 * 侧边卡片态内容层（Side / Orb 模式，嵌套于 App 的统一单外壳 MorphShell 内部）
 * - SideCollapsedContent：严格固定 162×56px 的双行紧凑微卡片（上行状态灯+模式+代理/TUN徽章，下行高字重实时网速）
 * - SideExpandedContent：固定 336px 宽度的竖向四段式磨砂控制内容
 */

import { ExternalLink, Settings } from "lucide-react";
import { BrandMark, SpeedArrow, StatusDot } from "@/components/BrandMark";
import { GlassToggle } from "@/components/GlassToggle";
import { ModeSegmented } from "@/components/ModeSegmented";
import {
  MultiSubscriptionDrawer,
  SubscriptionCard,
} from "@/components/SubscriptionCard";
import { useAppStore } from "@/stores/useAppStore";
import { MODE_META, type ProxyMode } from "@/types";
import {
  computeSubscriptionMetrics,
  formatCompactSpeed,
  formatFullSpeed,
} from "@/utils/format";

/** 侧边微卡片收起态固定尺寸常量（外壳紧凑不变，内部字体向中聚拢饱满清晰） */
export const SIDE_COLLAPSED_WIDTH = 162;
export const SIDE_COLLAPSED_HEIGHT = 54;
export const SIDE_COLLAPSED_RADIUS = 15;

/** 独立订阅实时网速的微卡片下行区域（14.5px 饱满字号 + 加粗矢量箭头，居中聚拢且 0px 抖动） */
function SideCompactSpeed() {
  const upSpeed = useAppStore((s) => s.status.upSpeed);
  const downSpeed = useAppStore((s) => s.status.downSpeed);

  return (
    <div
      className="flex items-center justify-center gap-2 text-[14.5px] leading-none font-semibold tabular-nums"
      style={{ color: "var(--text-primary)" }}
    >
      <span className="inline-flex w-[66px] items-center gap-0.5 whitespace-nowrap">
        <SpeedArrow direction="up" size={12.5} />
        <span>{formatCompactSpeed(upSpeed)}</span>
      </span>
      <span className="inline-flex w-[66px] items-center justify-end gap-0.5 whitespace-nowrap">
        <SpeedArrow direction="down" size={12.5} />
        <span>{formatCompactSpeed(downSpeed)}</span>
      </span>
    </div>
  );
}

function SideFullSpeed() {
  const upSpeed = useAppStore((s) => s.status.upSpeed);
  const downSpeed = useAppStore((s) => s.status.downSpeed);

  return (
    <div
      className="flex items-center gap-1 text-[14px] font-semibold tabular-nums"
      style={{ color: "var(--text-primary)" }}
    >
      <span className="inline-flex w-[78px] items-center gap-0.5 whitespace-nowrap">
        <SpeedArrow direction="up" size={12.5} />
        <span>{formatFullSpeed(upSpeed)}</span>
      </span>
      <span className="inline-flex w-[78px] items-center gap-0.5 whitespace-nowrap">
        <SpeedArrow direction="down" size={12.5} />
        <span>{formatFullSpeed(downSpeed)}</span>
      </span>
    </div>
  );
}

interface SideCollapsedContentProps {
  onHeaderMouseDown: (e: React.MouseEvent) => void;
  onCollapsedClick: () => void;
}

export function SideCollapsedContent({
  onHeaderMouseDown,
  onCollapsedClick,
}: SideCollapsedContentProps) {
  const connected = useAppStore((s) => s.status.connected);
  const mode = useAppStore((s) => s.status.mode);
  const systemProxy = useAppStore((s) => s.status.systemProxy);
  const tunEnabled = useAppStore((s) => s.status.tunEnabled);
  const modeMeta = MODE_META[mode];
  const hasAnyBadge = systemProxy || tunEnabled;

  return (
    <div
      onMouseDown={onHeaderMouseDown}
      onClick={onCollapsedClick}
      className="flex h-[54px] w-[162px] cursor-pointer flex-col justify-center gap-[4px] px-2.5 active:cursor-grabbing"
    >
      {/* 上行：模式状态灯 + 当前模式 + 代理/TUN 徽章（代理在前、TUN 在后） */}
      <div className="flex items-center justify-between gap-1">
        <div className="flex shrink-0 items-center gap-1.5">
          <StatusDot mode={mode} connected={connected} size="sm" />
          <span
            className="whitespace-nowrap text-[15.5px] leading-none font-semibold tracking-wide"
            style={{ color: "var(--text-primary)" }}
          >
            {connected ? modeMeta.label : "离线"}
          </span>
        </div>

        {hasAnyBadge ? (
          <div className="flex shrink-0 items-center gap-1">
            {systemProxy && (
              <span
                className="inline-flex w-[38px] shrink-0 items-center justify-center rounded-[5px] border py-[2px] text-[12.5px] leading-none font-bold tracking-wide"
                style={{
                  background: "var(--badge-bg)",
                  borderColor: "var(--badge-border)",
                  color: "var(--text-primary)",
                }}
              >
                代理
              </span>
            )}
            {tunEnabled && (
              <span
                className="inline-flex w-[38px] shrink-0 items-center justify-center rounded-[5px] border py-[2px] text-[12.5px] leading-none font-bold tracking-wide"
                style={{
                  background: "var(--badge-bg)",
                  borderColor: "var(--badge-border)",
                  color: "var(--text-primary)",
                }}
              >
                TUN
              </span>
            )}
          </div>
        ) : (
          <span
            className="whitespace-nowrap text-[12px] leading-none font-medium"
            style={{ color: "var(--text-muted)" }}
          >
            未开启代理
          </span>
        )}
      </div>

      {/* 居中对称细分隔线 */}
      <div
        className="h-px w-full shrink-0"
        style={{ background: "var(--glass-divider)" }}
      />

      {/* 下行：独立原子订阅的双列等宽实时网速 */}
      <SideCompactSpeed />
    </div>
  );
}

interface SideExpandedContentProps {
  busyAction: string | null;
  onHeaderMouseDown: (e: React.MouseEvent) => void;
  onModeChange: (mode: ProxyMode) => void;
  onToggleSystemProxy: () => void;
  onToggleTun: () => void;
  onOpenVerge: () => void;
  onOpenSettings: () => void;
}

export function SideExpandedContent({
  busyAction,
  onHeaderMouseDown,
  onModeChange,
  onToggleSystemProxy,
  onToggleTun,
  onOpenVerge,
  onOpenSettings,
}: SideExpandedContentProps) {
  const connected = useAppStore((s) => s.status.connected);
  const mode = useAppStore((s) => s.status.mode);
  const systemProxy = useAppStore((s) => s.status.systemProxy);
  const tunEnabled = useAppStore((s) => s.status.tunEnabled);
  const systemProxySync = useAppStore((s) => s.status.systemProxySync);
  const tunSync = useAppStore((s) => s.status.tunSync);
  const subscription = useAppStore((s) => s.status.subscription);
  const subscriptions = useAppStore((s) => s.status.subscriptions);
  const multiSubOpen = useAppStore((s) => s.multiSubOpen);
  const setMultiSubOpen = useAppStore((s) => s.setMultiSubOpen);
  const refreshingSubKey = useAppStore((s) => s.refreshingSubKey);
  const refreshSubscriptions = useAppStore((s) => s.refreshSubscriptions);
  const subMetrics = computeSubscriptionMetrics(subscription);
  const isActiveSubRefreshing =
    refreshingSubKey === "all" ||
    (subscription !== null && refreshingSubKey === subscription.uid);

  return (
    <div className="flex w-[336px] flex-col gap-2.5 p-2.5">
      {/* 第 1 段：立体发光球 + clash-pill + 固定宽度实时网速 + 低调角落微图标 */}
      <div
        onMouseDown={onHeaderMouseDown}
        className="flex cursor-grab items-center justify-between gap-1 pb-1.5 active:cursor-grabbing"
        style={{ borderBottom: "1px solid var(--glass-divider)" }}
      >
        <div className="flex shrink-0 items-center gap-1.5">
          <BrandMark variant="orb" mode={mode} connected={connected} />
          <span
            className="text-[16px] font-semibold tracking-tight"
            style={{ color: "var(--text-primary)" }}
          >
            clash-pill
          </span>
        </div>

        <div className="flex items-center gap-1">
          <SideFullSpeed />

          <div
            className="flex items-center"
            onMouseDown={(e) => e.stopPropagation()}
          >
            <button
              type="button"
              onClick={onOpenVerge}
              title="打开 Clash Verge Rev 主界面"
              className="flex h-[22px] w-[22px] cursor-pointer items-center justify-center rounded-full opacity-45 transition-all hover:bg-white/10 hover:opacity-100"
              style={{ color: "var(--text-primary)" }}
            >
              <ExternalLink className="h-[12.5px] w-[12.5px]" />
            </button>
            <button
              type="button"
              onClick={onOpenSettings}
              title="小组件设置"
              className="flex h-[22px] w-[22px] cursor-pointer items-center justify-center rounded-full opacity-45 transition-all hover:bg-white/10 hover:opacity-100"
              style={{ color: "var(--text-primary)" }}
            >
              <Settings className="h-[13px] w-[13px]" />
            </button>
          </div>
        </div>
      </div>

      {/* 第 2 段：通栏出站模式滑动分段器 */}
      <ModeSegmented
        mode={mode}
        onChange={onModeChange}
        layoutGroup="side"
      />

      {/* 第 3 段：系统代理 + TUN 网卡双开关瓷砖 */}
      <div className="grid grid-cols-2 gap-2.5">
        <GlassToggle
          label="系统代理"
          checked={systemProxy}
          onToggle={onToggleSystemProxy}
          loading={busyAction === "system-proxy"}
          title={
            systemProxySync === "hotkey"
              ? "热键原生同步模式（与 Clash Verge Rev 主界面实时双向同步）"
              : "直连系统代理模式（已生效；如需 Verge 主界面同步开关，请在 Verge 绑定热键）"
          }
        />
        <GlassToggle
          label="TUN 网卡"
          checked={tunEnabled}
          onToggle={onToggleTun}
          loading={busyAction === "tun"}
          title={
            tunSync === "hotkey"
              ? "热键原生同步模式（与 Clash Verge Rev 主界面实时双向同步）"
              : "直连 Mihomo 内核热开关（已生效；如需 Verge 主界面同步开关，请在 Verge 绑定热键）"
          }
        />
      </div>

      {/* 第 4 段：订阅流量进度条与到期日卡片 */}
      {subMetrics && subscription && (
        <SubscriptionCard
          subscription={subscription}
          variant="vertical"
          totalCount={subscriptions.length}
          multiSubOpen={multiSubOpen}
          refreshing={isActiveSubRefreshing}
          onRefresh={() => void refreshSubscriptions(subscription.uid)}
          onToggleMulti={() => setMultiSubOpen(!multiSubOpen)}
        />
      )}

      {/* 多订阅余量速览抽屉 */}
      {multiSubOpen && subscriptions.length >= 2 && (
        <MultiSubscriptionDrawer
          subscriptions={subscriptions}
          refreshingKey={refreshingSubKey}
          onRefreshOne={(uid) => void refreshSubscriptions(uid)}
          onRefreshAll={() => void refreshSubscriptions()}
          onClose={() => setMultiSubOpen(false)}
          compact
        />
      )}
    </div>
  );
}
