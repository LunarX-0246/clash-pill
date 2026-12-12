/**
 * 剩余流量 SVG 小圆环组件（用于灵动岛收起态）
 * 根据剩余流量比例动态变化色相：>30% 翠绿、10%~30% 琥珀、<10% 珊瑚红
 */

interface TrafficRingProps {
  /** 剩余流量百分比（0 ~ 100） */
  remainPercent: number;
  /** 圆环像素尺寸，默认 16px */
  size?: number;
}

export function TrafficRing({ remainPercent, size = 16 }: TrafficRingProps) {
  const clamped = Math.min(100, Math.max(0, remainPercent));
  const strokeWidth = 2.2;
  const radius = (size - strokeWidth) / 2;
  const circumference = 2 * Math.PI * radius;
  const dashOffset = circumference * (1 - clamped / 100);

  const ringColor =
    clamped > 30 ? "#22c985" : clamped > 10 ? "#f59e0b" : "#f43f5e";

  return (
    <svg
      width={size}
      height={size}
      viewBox={`0 0 ${size} ${size}`}
      className="-rotate-90 shrink-0"
      aria-label={`剩余流量 ${clamped.toFixed(1)}%`}
    >
      {/* 底层轨道圆环 */}
      <circle
        cx={size / 2}
        cy={size / 2}
        r={radius}
        fill="none"
        stroke="var(--glass-track)"
        strokeWidth={strokeWidth}
      />
      {/* 剩余流量高亮弧线 */}
      <circle
        cx={size / 2}
        cy={size / 2}
        r={radius}
        fill="none"
        stroke={ringColor}
        strokeWidth={strokeWidth}
        strokeLinecap="round"
        strokeDasharray={circumference}
        strokeDashoffset={dashOffset}
        style={{
          transition: "stroke-dashoffset 0.45s ease, stroke 0.3s ease",
          filter: `drop-shadow(0 0 3px ${ringColor})`,
        }}
      />
    </svg>
  );
}
