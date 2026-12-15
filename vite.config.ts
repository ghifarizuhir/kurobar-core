import { resolve } from "node:path";
import { defineConfig } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";
import tailwindcss from "@tailwindcss/vite";

const host = process.env.TAURI_DEV_HOST;
const port = Number(process.env.KUROBAR_VITE_PORT ?? 1420);

export default defineConfig({
  plugins: [tailwindcss(), svelte()],
  resolve: {
    alias: {
      $lib: resolve("./src/lib"),
    },
  },
  clearScreen: false,
  optimizeDeps: {
    exclude: ["kurobar-ui"]
  },
  build: {
    rollupOptions: {
      input: {
        main: resolve("index.html"),
        capture: resolve("capture.html")
      }
    }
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
