/**
 * 三段式滑动出站模式选择器：规则 / 全局 / 直连
 * 使用 Framer Motion layoutId 实现顺滑的弹性高亮滑块过渡
 */

import { motion } from "framer-motion";
import { MODE_LIST, type ProxyMode } from "@/types";

interface ModeSegmentedProps {
  /** 当前激活模式 */
  mode: ProxyMode;
  /** 切换模式回调 */
  onChange: (mode: ProxyMode) => void;
  /** 紧凑模式（用于横向灵动岛顶栏）或通栏模式（用于侧边卡片） */
  compact?: boolean;
  /** 同一页面内用于区分不同形态动画实例的 layoutId 前缀 */
  layoutGroup: string;
}

export function ModeSegmented({
  mode,
  onChange,
  compact = false,
  layoutGroup,
}: ModeSegmentedProps) {
  return (
    <div
      className={`relative inline-grid grid-cols-3 items-center rounded-full border p-[3px] ${
        compact ? "h-[34px] min-w-[174px]" : "h-[38px] w-full"
      }`}
      style={{
        background: "var(--glass-tile-bg)",
        borderColor: "var(--glass-border)",
      }}
      onMouseDown={(e) => e.stopPropagation()}
    >
      {MODE_LIST.map((item) => {
        const active = item.key === mode;
        return (
          <button
            key={item.key}
            type="button"
            onClick={() => onChange(item.key)}
            className={`relative z-10 flex h-full cursor-pointer items-center justify-center rounded-full font-semibold transition-colors duration-200 ${
              compact ? "px-2.5 text-[15px]" : "px-3 text-[15.5px]"
            }`}
            style={{
              color: active ? "#ffffff" : "var(--text-secondary)",
            }}
          >
            {active && (
              <motion.span
                layoutId={`mode-thumb-${layoutGroup}`}
                transition={{
                  type: "spring",
                  stiffness: 540,
                  damping: 40,
                  mass: 0.7,
                }}
                className="absolute inset-0 -z-10 rounded-full"
                style={{
                  background:
                    item.key === "rule"
                      ? "linear-gradient(135deg, #27d98f 0%, #19a86e 100%)"
                      : item.key === "global"
                        ? "linear-gradient(135deg, #fbbf24 0%, #ea8a0a 100%)"
                        : "linear-gradient(135deg, #94a3b8 0%, #64748b 100%)",
                  boxShadow: `0 2px 12px ${item.glow}`,
                }}
              />
            )}
            <span>{item.label}</span>
          </button>
        );
      })}
    </div>
  );
}
