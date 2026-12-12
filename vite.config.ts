import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";
import path from "path";

// Vite 构建配置：供 Tauri v2 开发服务器与生产打包使用
export default defineConfig(async () => ({
  plugins: [react(), tailwindcss()],
  resolve: {
    alias: {
      "@": path.resolve(__dirname, "src"),
    },
  },
  // 防止 Vite 清空 Rust 编译输出的终端日志
  clearScreen: false,
  server: {
    // 固定开发端口以匹配 tauri.conf.json 中的 devUrl
    port: 1420,
    strictPort: true,
    watch: {
      // 忽略 Rust 源码目录，避免后端文件变动触发前端热重载
      ignored: ["**/src-tauri/**"],
    },
  },
}));
