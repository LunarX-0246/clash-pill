/**
 * 轻量内嵌设置面板组件（在当前毛玻璃悬浮窗内原位切换，不额外弹出系统窗）
 * 支持切换：形态模式、展开交互（悬停/点击）、深浅主题、毛玻璃透明度、窗口行为与连接覆盖
 */

import { useState } from "react";
import { ArrowLeft, ChevronDown, ChevronUp, RefreshCw } from "lucide-react";
import type {
  AppSettings,
  ExpandTrigger,
  LayoutPreference,
  RuntimeStatus,
  ThemeMode,
  UiScale,
} from "@/types";

interface SettingsPanelProps {
  settings: AppSettings;
  status: RuntimeStatus;
  draggable: boolean;
  onUpdate: (patch: Partial<AppSettings>) => void;
  onBack: () => void;
  onReconnect: () => void;
  onOpenVerge: () => void;
  onHeaderMouseDown: (e: React.MouseEvent) => void;
}

/** 轻量分段选项组 */
function OptionTabs<T extends string>({
  value,
  options,
  onChange,
}: {
  value: T;
  options: { value: T; label: string }[];
  onChange: (next: T) => void;
}) {
  return (
    <div
      className="inline-flex rounded-full border p-[2px]"
      style={{
        background: "var(--glass-tile-bg)",
        borderColor: "var(--glass-border)",
      }}
    >
      {options.map((opt) => {
        const active = opt.value === value;
        return (
          <button
            key={opt.value}
            type="button"
            onClick={() => onChange(opt.value)}
            className="cursor-pointer rounded-full px-2.5 py-[3.5px] text-[13.5px] font-medium transition-all"
            style={{
              background: active
                ? "linear-gradient(135deg, #27d98f 0%, #19a86e 100%)"
                : "transparent",
              color: active ? "#ffffff" : "var(--text-secondary)",
            }}
          >
            {opt.label}
          </button>
        );
      })}
    </div>
  );
}

/** 轻量行内开关 */
function MiniSwitch({
  checked,
  onChange,
}: {
  checked: boolean;
  onChange: (next: boolean) => void;
}) {
  return (
    <button
      type="button"
      onClick={() => onChange(!checked)}
      className="relative flex h-[20px] w-[36px] shrink-0 cursor-pointer items-center rounded-full p-[2px] transition-colors"
      style={{
        background: checked ? "#22c985" : "var(--switch-off-bg)",
      }}
    >
      <span
        className={`h-[16px] w-[16px] rounded-full bg-white shadow transition-transform ${
          checked ? "translate-x-[16px]" : "translate-x-0"
        }`}
      />
    </button>
  );
}

export function SettingsPanel({
  settings,
  status,
  draggable,
  onUpdate,
  onBack,
  onReconnect,
  onOpenVerge,
  onHeaderMouseDown,
}: SettingsPanelProps) {
  const [showAdvanced, setShowAdvanced] = useState(false);

  const channelText =
    status.channel === "disconnected" ? "内核未连接" : "内核已连接";
  const channelDetail =
    status.channel === "named-pipe"
      ? `本地管道直连 (${status.endpointLabel})`
      : status.channel === "http"
        ? `HTTP 接口 (${status.endpointLabel})`
        : "未检测到运行中的 Clash Verge Rev";

  return (
    <div className="flex h-[456px] w-[372px] flex-col p-3">
      {/* 顶部标题栏（仅侧边模式下允许拖拽） */}
      <div
        onMouseDown={draggable ? onHeaderMouseDown : undefined}
        className={`mb-2 flex items-center justify-between pb-2 ${
          draggable ? "cursor-grab active:cursor-grabbing" : ""
        }`}
        style={{ borderBottom: "1px solid var(--glass-divider)" }}
      >
        <div className="flex items-center gap-2">
          <button
            type="button"
            onMouseDown={(e) => e.stopPropagation()}
            onClick={onBack}
            title="返回主面板"
            className="flex h-[26px] w-[26px] cursor-pointer items-center justify-center rounded-full transition-colors hover:bg-white/10"
            style={{ color: "var(--text-primary)" }}
          >
            <ArrowLeft className="h-[15px] w-[15px]" />
          </button>
          <span
            className="text-[16.5px] font-semibold"
            style={{ color: "var(--text-primary)" }}
          >
            clash-pill 设置
          </span>
        </div>

        {/* 内核连接状态与一键重连 */}
        <button
          type="button"
          onMouseDown={(e) => e.stopPropagation()}
          onClick={onReconnect}
          title={`${channelDetail}（点击重新连接）`}
          className="inline-flex cursor-pointer items-center gap-1.5 rounded-full border px-2.5 py-0.5 text-[13px] font-medium transition-colors hover:bg-white/10"
          style={{
            background: "var(--badge-bg)",
            borderColor: "var(--badge-border)",
            color: status.connected ? "var(--status-ok)" : "var(--status-err)",
          }}
        >
          <span
            className="h-1.5 w-1.5 rounded-full"
            style={{
              backgroundColor: status.connected
                ? "var(--status-ok)"
                : "var(--status-err)",
            }}
          />
          <span>{channelText}</span>
          <RefreshCw className="h-3 w-3 opacity-80" />
        </button>
      </div>

      {/* 可滚动设置项区域 */}
      <div
        className="thin-scroll flex flex-col gap-2.5 overflow-y-auto pr-0.5 text-[15px] font-medium"
        onMouseDown={(e) => e.stopPropagation()}
      >
        {/* 形态模式 */}
        <div className="flex items-center justify-between">
          <span style={{ color: "var(--text-secondary)" }}>悬浮形态</span>
          <OptionTabs<LayoutPreference>
            value={settings.layoutPreference === "side" ? "side" : "pill"}
            options={[
              { value: "pill", label: "灵动岛" },
              { value: "side", label: "侧边卡" },
            ]}
            onChange={(layoutPreference) => onUpdate({ layoutPreference })}
          />
        </div>

        {/* 展开/收起交互方式（用户核心需求：一键切换悬停/点击） */}
        <div className="flex items-center justify-between">
          <span style={{ color: "var(--text-secondary)" }}>展开方式</span>
          <OptionTabs<ExpandTrigger>
            value={settings.expandTrigger}
            options={[
              { value: "hover", label: "悬停展开" },
              { value: "click", label: "点击展开" },
            ]}
            onChange={(expandTrigger) => onUpdate({ expandTrigger })}
          />
        </div>

        {/* 主题外观（仅保留浅色 / 深色手动切换） */}
        <div className="flex items-center justify-between">
          <span style={{ color: "var(--text-secondary)" }}>外观主题</span>
          <OptionTabs<ThemeMode>
            value={settings.theme === "dark" ? "dark" : "light"}
            options={[
              { value: "light", label: "浅色" },
              { value: "dark", label: "深色" },
            ]}
            onChange={(theme) => onUpdate({ theme })}
          />
        </div>

        {/* 界面大小（WebView2 原生 DirectWrite 矢量缩放，字号与卡片同步等比调节） */}
        <div className="flex items-center justify-between">
          <span style={{ color: "var(--text-secondary)" }}>界面大小</span>
          <OptionTabs<UiScale>
            value={settings.uiScale || "normal"}
            options={[
              { value: "compact", label: "紧凑" },
              { value: "normal", label: "舒适" },
              { value: "large", label: "偏大" },
            ]}
            onChange={(uiScale) => onUpdate({ uiScale })}
          />
        </div>

        {/* 毛玻璃透明度调节 */}
        <div className="flex items-center justify-between gap-3">
          <span style={{ color: "var(--text-secondary)" }}>
            玻璃浓度 ({Math.round(settings.glassOpacity * 100)}%)
          </span>
          <input
            type="range"
            min={0.55}
            max={0.96}
            step={0.01}
            value={settings.glassOpacity}
            onChange={(e) =>
              onUpdate({ glassOpacity: parseFloat(e.target.value) })
            }
            className="glass-range w-[148px]"
          />
        </div>

        {/* 灵动岛顶部垂直偏移微调（默认 32px 对齐浏览器网址栏） */}
        {settings.layoutPreference !== "side" && (
          <div className="flex items-center justify-between gap-3">
            <span style={{ color: "var(--text-secondary)" }}>
              顶距偏移 ({Math.round(settings.pillTopOffset)}px)
            </span>
            <input
              type="range"
              min={0}
              max={120}
              step={2}
              value={settings.pillTopOffset}
              onChange={(e) =>
                onUpdate({ pillTopOffset: parseFloat(e.target.value) })
              }
              className="glass-range w-[148px]"
            />
          </div>
        )}

        <div
          className="my-0.5 h-px w-full"
          style={{ background: "var(--glass-divider)" }}
        />

        {/* 窗口行为开关 */}
        <div className="flex items-center justify-between">
          <span style={{ color: "var(--text-secondary)" }}>窗口始终置顶</span>
          <MiniSwitch
            checked={settings.alwaysOnTop}
            onChange={(alwaysOnTop) => onUpdate({ alwaysOnTop })}
          />
        </div>

        <div className="flex items-center justify-between">
          <span style={{ color: "var(--text-secondary)" }}>开机自动启动</span>
          <MiniSwitch
            checked={settings.autoStart}
            onChange={(autoStart) => onUpdate({ autoStart })}
          />
        </div>

        {/* 订阅余量定时静默刷新间隔 */}
        <div className="flex items-center justify-between">
          <span style={{ color: "var(--text-secondary)" }}>余量自动刷新</span>
          <OptionTabs<string>
            value={String(settings.subRefreshIntervalMins || 0)}
            options={[
              { value: "0", label: "关闭" },
              { value: "30", label: "30分" },
              { value: "60", label: "60分" },
            ]}
            onChange={(val) =>
              onUpdate({ subRefreshIntervalMins: Number(val) })
            }
          />
        </div>

        {/* Clash Verge Rev 界面双向同步状态卡片 */}
        <div
          className="mt-0.5 flex flex-col gap-1.5 rounded-xl border p-2.5 text-[13px] font-normal"
          style={{
            borderColor: "var(--glass-border)",
            background: "var(--glass-tile-bg)",
          }}
        >
          <div className="flex items-center justify-between">
            <span
              className="font-semibold"
              style={{ color: "var(--text-primary)" }}
            >
              Clash Verge Rev 界面同步
            </span>
            <span
              className="rounded-full px-2 py-[1px] text-[12.5px] font-semibold"
              style={{
                background:
                  status.syncedHotkeysCount >= 5
                    ? "var(--status-ok-bg)"
                    : "var(--status-warn-bg)",
                color:
                  status.syncedHotkeysCount >= 5
                    ? "var(--status-ok)"
                    : "var(--status-warn)",
              }}
            >
              {status.syncedHotkeysCount >= 5
                ? "已全量联动 (5/5)"
                : `内核直连 (${status.syncedHotkeysCount}/5 热键)`}
            </span>
          </div>
          <p
            className="leading-relaxed"
            style={{ color: "var(--text-secondary)" }}
          >
            {status.syncedHotkeysCount >= 5
              ? "已识别到全部 5 项热键，切换模式、系统代理与 TUN 将与 Clash Verge Rev 主界面实时双向同步。"
              : "当前直连修改内核已真实生效，但 Verge 界面不会反向刷新。在 Verge「设置 → 热键设置」绑定 5 项快捷键即可让主界面同步跳动。"}
          </p>
          {status.syncedHotkeysCount < 5 && (
            <button
              type="button"
              onClick={onOpenVerge}
              className="mt-0.5 self-start rounded-lg border px-2.5 py-1 text-[12px] font-medium transition-colors hover:bg-white/10"
              style={{
                borderColor: "var(--glass-border)",
                color: "var(--text-primary)",
              }}
            >
              打开 Clash Verge Rev 配置热键 →
            </button>
          )}
        </div>

        {/* 可折叠的高级 Clash Verge Rev 连接覆盖项 */}
        <button
          type="button"
          onClick={() => setShowAdvanced((v) => !v)}
          className="mt-0.5 flex cursor-pointer items-center justify-between rounded-lg px-1 py-1 text-[13.5px] font-normal transition-colors hover:bg-white/5"
          style={{ color: "var(--text-muted)" }}
        >
          <span>高级：自定义 External Controller / 配置目录</span>
          {showAdvanced ? (
            <ChevronUp className="h-3.5 w-3.5" />
          ) : (
            <ChevronDown className="h-3.5 w-3.5" />
          )}
        </button>

        {showAdvanced && (
          <div className="flex flex-col gap-2 rounded-xl border p-2.5 text-[12.5px]" style={{ borderColor: "var(--glass-border)", background: "var(--glass-tile-bg)" }}>
            <label className="flex flex-col gap-1">
              <span style={{ color: "var(--text-secondary)" }}>
                外部控制地址（留空自动发现 Named Pipe / 配置端口）
              </span>
              <input
                type="text"
                placeholder="例如 http://127.0.0.1:9097"
                value={settings.customControllerUrl}
                onChange={(e) =>
                  onUpdate({ customControllerUrl: e.target.value })
                }
                className="rounded-lg border px-2.5 py-1.5 text-[12.5px] outline-none"
                style={{
                  background: "var(--input-bg)",
                  borderColor: "var(--glass-border)",
                  color: "var(--text-primary)",
                }}
              />
            </label>

            <label className="flex flex-col gap-1">
              <span style={{ color: "var(--text-secondary)" }}>
                外部控制 Secret（可选）
              </span>
              <input
                type="password"
                placeholder="留空则自动读取 Clash Verge Rev 配置"
                value={settings.customSecret}
                onChange={(e) => onUpdate({ customSecret: e.target.value })}
                className="rounded-lg border px-2.5 py-1.5 text-[12.5px] outline-none"
                style={{
                  background: "var(--input-bg)",
                  borderColor: "var(--glass-border)",
                  color: "var(--text-primary)",
                }}
              />
            </label>

            <label className="flex flex-col gap-1">
              <span style={{ color: "var(--text-secondary)" }}>
                Clash Verge Rev 配置目录（留空自动探测）
              </span>
              <input
                type="text"
                placeholder="%APPDATA%\\io.github.clash-verge-rev.clash-verge-rev"
                value={settings.customVergeDir}
                onChange={(e) => onUpdate({ customVergeDir: e.target.value })}
                className="rounded-lg border px-2.5 py-1.5 text-[12.5px] outline-none"
                style={{
                  background: "var(--input-bg)",
                  borderColor: "var(--glass-border)",
                  color: "var(--text-primary)",
                }}
              />
            </label>
          </div>
        )}
      </div>
    </div>
  );
}
