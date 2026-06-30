import { defineConfig } from "vite";
import vue from "@vitejs/plugin-vue";
import ui from "@nuxt/ui/vite";

export default defineConfig({
  clearScreen: false,
  plugins: [vue(), ui({ dts: false })],
  server: {
    host: "127.0.0.1",
    port: 1420,
    strictPort: true,
    watch: {
      ignored: ["**/src-tauri/**", "**/auto-imports.d.ts", "**/components.d.ts"]
    }
  }
});
