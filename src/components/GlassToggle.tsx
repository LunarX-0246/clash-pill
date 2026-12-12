/**
 * 毛玻璃瓷砖开关组件（用于系统代理 / TUN 网卡一键开关）
 */

import { motion } from "framer-motion";

interface GlassToggleProps {
  /** 开关标题（如「系统代理」、「TUN 网卡」） */
  label: string;
  /** 当前是否开启 */
  checked: boolean;
  /** 切换回调 */
  onToggle: () => void;
  /** 是否处于等待内核响应的忙碌态 */
  loading?: boolean;
  /** 开启时的主题高亮色（默认翠绿） */
  activeColor?: string;
  /** 副标题或悬浮提示（如同步模式说明） */
  title?: string;
}

export function GlassToggle({
  label,
  checked,
  onToggle,
  loading = false,
  activeColor = "#22c985",
  title,
}: GlassToggleProps) {
  return (
    <button
      type="button"
      title={title}
      disabled={loading}
      onMouseDown={(e) => e.stopPropagation()}
      onClick={onToggle}
      className="glass-tile group flex h-[56px] w-full cursor-pointer items-center justify-between rounded-[14px] px-3 text-left disabled:cursor-wait disabled:opacity-70"
    >
      <span
        className="truncate text-[15.5px] font-semibold tracking-tight"
        style={{ color: "var(--text-primary)" }}
      >
        {label}
      </span>

      {/* 弹簧滑动开关本体 */}
      <span
        className="relative flex h-[22px] w-[40px] shrink-0 items-center rounded-full p-[2.5px] transition-all duration-250"
        style={{
          background: checked
            ? `linear-gradient(135deg, ${activeColor} 0%, #15a66c 100%)`
            : "var(--switch-off-bg)",
          boxShadow: checked
            ? `0 0 12px ${activeColor}77`
            : "inset 0 1px 2px rgba(0,0,0,0.25)",
        }}
      >
        <motion.span
          layout
          transition={{ type: "spring", stiffness: 560, damping: 32 }}
          className={`h-[17px] w-[17px] rounded-full bg-white shadow-[0_1px_4px_rgba(0,0,0,0.35)] ${
            checked ? "ml-auto" : "ml-0"
          }`}
        />
      </span>
    </button>
  );
}
