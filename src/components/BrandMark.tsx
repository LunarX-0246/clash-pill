/**
 * 品牌标识、发光状态灯与加粗网速箭头组件
 * - StatusDot：收起态/状态栏发光圆点（全局模式自带温柔呼吸提醒）
 * - BrandMark：灵动岛态使用发光小胶囊方标，侧边卡片态使用 3D 立体光球
 * - SpeedArrow：加粗圆润矢量上传/下载箭头，替代细弱的字体 ↑ ↓ 字符
 */

import { MODE_META, type ProxyMode } from "@/types";

interface SpeedArrowProps {
  direction: "up" | "down";
  size?: number;
}

/** 加粗圆润矢量网速箭头，与 semibold 数字笔画粗细保持一致 */
export function SpeedArrow({ direction, size = 12 }: SpeedArrowProps) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 12 12"
      fill="none"
      aria-hidden="true"
      className="shrink-0 opacity-85"
    >
      {direction === "up" ? (
        <path
          d="M6 10.2V2.2M2.6 5.4L6 2L9.4 5.4"
          stroke="currentColor"
          strokeWidth="2.15"
          strokeLinecap="round"
          strokeLinejoin="round"
        />
      ) : (
        <path
          d="M6 1.8V9.8M2.6 6.6L6 10L9.4 6.6"
          stroke="currentColor"
          strokeWidth="2.15"
          strokeLinecap="round"
          strokeLinejoin="round"
        />
      )}
    </svg>
  );
}

interface StatusDotProps {
  mode: ProxyMode;
  connected?: boolean;
  size?: "sm" | "md";
}

export function StatusDot({
  mode,
  connected = true,
  size = "sm",
}: StatusDotProps) {
  const meta = MODE_META[mode];
  const color = connected ? meta.color : "#ef4444";
  const glow = connected ? meta.glow : "rgba(239, 68, 68, 0.55)";
  const dim = size === "sm" ? "h-[9px] w-[9px]" : "h-[11px] w-[11px]";

  return (
    <span
      className={`inline-block shrink-0 rounded-full transition-colors duration-300 ${dim} ${
        connected && mode === "global" ? "status-dot-global" : ""
      }`}
      style={{
        backgroundColor: color,
        boxShadow: `0 0 10px 1px ${glow}, inset 0 1px 2px rgba(255,255,255,0.55)`,
      }}
    />
  );
}

interface BrandMarkProps {
  variant: "pill" | "orb";
  mode: ProxyMode;
  connected?: boolean;
}

export function BrandMark({
  variant,
  mode,
  connected = true,
}: BrandMarkProps) {
  const meta = MODE_META[mode];
  const color = connected ? meta.color : "#ef4444";
  const glow = connected ? meta.glow : "rgba(239, 68, 68, 0.55)";

  if (variant === "orb") {
    // 侧边卡片态：立体感发光玻璃球（呼应概念图 1）
    return (
      <span
        className="relative inline-flex h-[22px] w-[22px] shrink-0 items-center justify-center rounded-full transition-all duration-300"
        style={{
          background: `radial-gradient(circle at 34% 30%, #ffffffcc 0%, ${color} 42%, #0c1f18 100%)`,
          boxShadow: `0 0 14px ${glow}, inset 0 -2px 5px rgba(0,0,0,0.45)`,
        }}
      >
        <span className="absolute left-[4px] top-[3px] h-[6px] w-[7px] rounded-full bg-white/65 blur-[1px]" />
      </span>
    );
  }

  // 灵动岛态：自适应深/浅色清透玻璃徽标 + 水平发光胶囊
  return (
    <span
      className="relative inline-flex h-[26px] w-[26px] shrink-0 items-center justify-center rounded-[8px] border transition-all duration-300"
      style={{
        background: `${color}1e`,
        borderColor: `${color}55`,
        boxShadow: `0 0 12px ${glow}`,
      }}
    >
      <span
        className="flex h-[10px] w-[16px] items-center justify-center rounded-full border-[1.75px] transition-colors duration-300"
        style={{
          borderColor: color,
          boxShadow: `0 0 8px ${glow}`,
        }}
      >
        <span
          className="h-[2.5px] w-[7px] rounded-full transition-colors duration-300"
          style={{ backgroundColor: color }}
        />
      </span>
    </span>
  );
}
