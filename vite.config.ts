import { defineConfig } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";

const host = process.env.TAURI_DEV_HOST;
const port = Number(process.env.KUROBAR_VITE_PORT ?? 1420);

export default defineConfig({
  plugins: [svelte()],
  clearScreen: false,
  optimizeDeps: {
    exclude: ["kurobar-ui"]
  },
  server: {
    port,
    strictPort: true,
    host: host || false,
    hmr: host
      ? {
          protocol: "ws",
          host,
          port: port + 1,
        }
      : undefined,
    watch: {
      ignored: ["**/src-tauri/**"],
    },
  },
});
