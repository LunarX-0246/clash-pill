/**
 * 灵动岛横向态内容层（Pill 模式，嵌套于 App 的统一单外壳 MorphShell 内部）
 * - PillCollapsedContent：严格等宽防抖动的单行胶囊内容（42px 高）
 * - PillExpandedContent：固定 576px 宽度的两排横向控制内容（外壳形变期间内部零折行重排）
 */

import { ExternalLink, Settings } from "lucide-react";
import { BrandMark, SpeedArrow, StatusDot } from "@/components/BrandMark";
import { GlassToggle } from "@/components/GlassToggle";
import { ModeSegmented } from "@/components/ModeSegmented";
import {
  MultiSubscriptionDrawer,
  SubscriptionCard,
} from "@/components/SubscriptionCard";
import { TrafficRing } from "@/components/TrafficRing";
import { useAppStore } from "@/stores/useAppStore";
import { MODE_META, type ProxyMode } from "@/types";
import {
  computeSubscriptionMetrics,
  formatCompactSpeed,
  formatFullSpeed,
} from "@/utils/format";

/** 计算灵动岛收起态的精确锁定宽度（收紧左右页边距，让大号字体饱满紧致且 0 抖动） */
export function getPillCollapsedWidth(
  systemProxy: boolean,
  tunEnabled: boolean,
  hasSubscription: boolean,
): number {
  const badgeCount = (systemProxy ? 1 : 0) + (tunEnabled ? 1 : 0);
  const badgeWidth = badgeCount === 2 ? 106 : badgeCount === 1 ? 60 : 0;
  return 250 + badgeWidth + (hasSubscription ? 92 : 0);
}

/** 独立订阅实时网速的紧凑展示子组件：饱满 15.5px 大字重 + 加粗矢量箭头，0px 抖动 */
function CompactSpeedPair() {
  const upSpeed = useAppStore((s) => s.status.upSpeed);
  const downSpeed = useAppStore((s) => s.status.downSpeed);

  return (
    <div
      className="flex items-center gap-1.5 text-[15.5px] font-semibold tabular-nums"
      style={{ color: "var(--text-primary)" }}
    >
      <span className="inline-flex w-[72px] items-center gap-0.5 whitespace-nowrap">
        <SpeedArrow direction="up" size={14} />
        <span>{formatCompactSpeed(upSpeed)}</span>
      </span>
      <span className="inline-flex w-[72px] items-center gap-0.5 whitespace-nowrap">
        <SpeedArrow direction="down" size={14} />
        <span>{formatCompactSpeed(downSpeed)}</span>
      </span>
    </div>
  );
}

/** 展开态固定宽度完整网速子组件（上传下载统一字体颜色与清晰粗箭头） */
function FullSpeedPair() {
  const upSpeed = useAppStore((s) => s.status.upSpeed);
  const downSpeed = useAppStore((s) => s.status.downSpeed);

  return (
    <div
      className="flex items-center gap-1.5 text-[14.5px] font-semibold tabular-nums"
      style={{ color: "var(--text-primary)" }}
    >
      <span className="inline-flex w-[84px] items-center gap-0.5 whitespace-nowrap">
        <SpeedArrow direction="up" size={13} />
        <span>{formatFullSpeed(upSpeed)}</span>
      </span>
      <span className="inline-flex w-[84px] items-center gap-0.5 whitespace-nowrap">
        <SpeedArrow direction="down" size={13} />
        <span>{formatFullSpeed(downSpeed)}</span>
      </span>
    </div>
  );
}

interface PillCollapsedContentProps {
  onCollapsedClick: () => void;
}

export function PillCollapsedContent({
  onCollapsedClick,
}: PillCollapsedContentProps) {
  const connected = useAppStore((s) => s.status.connected);
  const mode = useAppStore((s) => s.status.mode);
  const systemProxy = useAppStore((s) => s.status.systemProxy);
  const tunEnabled = useAppStore((s) => s.status.tunEnabled);
  const subscription = useAppStore((s) => s.status.subscription);

  const modeMeta = MODE_META[mode];
  const subMetrics = computeSubscriptionMetrics(subscription);
  const hasAnyBadge = systemProxy || tunEnabled;

  return (
    <div
      onClick={onCollapsedClick}
      className="flex h-[42px] w-full cursor-pointer items-center justify-center gap-2 px-3 text-[16px]"
    >
      {/* 状态灯 + 固定宽度模式文案 */}
      <div className="flex w-[54px] shrink-0 items-center gap-1.5">
        <StatusDot mode={mode} connected={connected} size="md" />
        <span
          className="whitespace-nowrap font-semibold tracking-wide"
          style={{ color: "var(--text-primary)" }}
        >
          {connected ? modeMeta.label : "离线"}
        </span>
      </div>

      {/* 系统代理与 TUN 徽章组（代理徽章位于 TUN 徽章之前，均在开启时展示） */}
      {hasAnyBadge && (
        <>
          <span
            className="h-4 w-px shrink-0"
            style={{ background: "var(--glass-divider)" }}
          />
          <div className="flex shrink-0 items-center gap-1">
            {systemProxy && (
              <span
                className="inline-flex w-[42px] shrink-0 items-center justify-center rounded-[6px] border py-[2px] text-[13.5px] leading-none font-bold tracking-wide"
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
                className="inline-flex w-[42px] shrink-0 items-center justify-center rounded-[6px] border py-[2px] text-[13.5px] leading-none font-bold tracking-wide"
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
        </>
      )}

      {/* 严格固定宽度网速区（数字任意变动绝不改变胶囊宽度） */}
      <span
        className="h-4 w-px shrink-0"
        style={{ background: "var(--glass-divider)" }}
      />
      <CompactSpeedPair />

      {/* 订阅剩余流量小圆环 + 固定宽度百分比 */}
      {subMetrics && (
        <>
          <span
            className="h-4 w-px shrink-0"
            style={{ background: "var(--glass-divider)" }}
          />
          <div className="flex w-[74px] shrink-0 items-center justify-end gap-1.5">
            <TrafficRing remainPercent={subMetrics.remainPercent} size={19} />
            <span
              className="w-[50px] text-right text-[15.5px] font-semibold tabular-nums"
              style={{ color: "var(--text-primary)" }}
            >
              {subMetrics.remainPercentText}
            </span>
          </div>
        </>
      )}
    </div>
  );
}

interface PillExpandedContentProps {
  busyAction: string | null;
  onModeChange: (mode: ProxyMode) => void;
  onToggleSystemProxy: () => void;
  onToggleTun: () => void;
  onOpenVerge: () => void;
  onOpenSettings: () => void;
}

export function PillExpandedContent({
  busyAction,
  onModeChange,
  onToggleSystemProxy,
  onToggleTun,
  onOpenVerge,
  onOpenSettings,
}: PillExpandedContentProps) {
  const connected = useAppStore((s) => s.status.connected);
  const mode = useAppStore((s) => s.status.mode);
  const systemProxy = useAppStore((s) => s.status.systemProxy);
  const tunEnabled = useAppStore((s) => s.status.tunEnabled);
  const subscription = useAppStore((s) => s.status.subscription);
  const subscriptions = useAppStore((s) => s.status.subscriptions);
  const systemProxySync = useAppStore((s) => s.status.systemProxySync);
  const tunSync = useAppStore((s) => s.status.tunSync);
  const multiSubOpen = useAppStore((s) => s.multiSubOpen);
  const setMultiSubOpen = useAppStore((s) => s.setMultiSubOpen);
  const refreshingSubKey = useAppStore((s) => s.refreshingSubKey);
  const refreshSubscriptions = useAppStore((s) => s.refreshSubscriptions);

  const subMetrics = computeSubscriptionMetrics(subscription);
  const isActiveSubRefreshing =
    refreshingSubKey === "all" ||
    (subscription !== null && refreshingSubKey === subscription.uid);

  return (
    <div className="flex w-[576px] flex-col gap-2.5 p-2.5">
      {/* 第一排：品牌图标与名称（灵动岛模式锁定顶部居中不可拖动） + 模式分段条 + 固定宽网速 + 角落极简图标 */}
      <div className="flex items-center justify-between gap-2">
        <div className="flex shrink-0 items-center gap-1.5">
          <BrandMark variant="pill" mode={mode} connected={connected} />
          <span
            className="text-[16.5px] font-semibold tracking-tight"
            style={{ color: "var(--text-primary)" }}
          >
            clash-pill
          </span>
        </div>

        <ModeSegmented
          mode={mode}
          onChange={onModeChange}
          compact
          layoutGroup="pill"
        />

        <div className="flex shrink-0 items-center gap-1.5">
          <FullSpeedPair />

          <div
            className="ml-0.5 flex items-center gap-0.5"
            onMouseDown={(e) => e.stopPropagation()}
          >
            <button
              type="button"
              onClick={onOpenVerge}
              title="打开 Clash Verge Rev 主界面"
              className="flex h-[24px] w-[24px] cursor-pointer items-center justify-center rounded-full opacity-45 transition-all hover:bg-white/10 hover:opacity-100"
              style={{ color: "var(--text-primary)" }}
            >
              <ExternalLink className="h-[13px] w-[13px]" />
            </button>
            <button
              type="button"
              onClick={onOpenSettings}
              title="小组件设置"
              className="flex h-[24px] w-[24px] cursor-pointer items-center justify-center rounded-full opacity-45 transition-all hover:bg-white/10 hover:opacity-100"
              style={{ color: "var(--text-primary)" }}
            >
              <Settings className="h-[13.5px] w-[13.5px]" />
            </button>
          </div>
        </div>
      </div>

      {/* 第二排：系统代理 + TUN 网卡 + 订阅流量进度卡片（给订阅卡片更宽裕的展示空间） */}
      <div
        className={`grid gap-2.5 ${
          subMetrics ? "grid-cols-[0.9fr_0.9fr_1.6fr]" : "grid-cols-2"
        }`}
      >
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
        {subMetrics && subscription && (
          <SubscriptionCard
            subscription={subscription}
            variant="horizontal"
            totalCount={subscriptions.length}
            multiSubOpen={multiSubOpen}
            refreshing={isActiveSubRefreshing}
            onRefresh={() => void refreshSubscriptions(subscription.uid)}
            onToggleMulti={() => setMultiSubOpen(!multiSubOpen)}
          />
        )}
      </div>

      {/* 多订阅余量速览抽屉（点击 1/N ▾ 后在原位平滑展开） */}
      {multiSubOpen && subscriptions.length >= 2 && (
        <MultiSubscriptionDrawer
          subscriptions={subscriptions}
          refreshingKey={refreshingSubKey}
          onRefreshOne={(uid) => void refreshSubscriptions(uid)}
          onRefreshAll={() => void refreshSubscriptions()}
          onClose={() => setMultiSubOpen(false)}
        />
      )}
    </div>
  );
}
