import { defineConfig } from "vite";
import { sveltekit } from "@sveltejs/kit/vite";
import process from "node:process";
const host = process.env.TAURI_DEV_HOST;

// https://vite.dev/config/
export default defineConfig(() => ({
  plugins: [sveltekit()],
  // One Svelte for the app and packages/core alike.
  resolve: { dedupe: ["svelte"] },
  // Svelte's server build, which Vitest uses by default, skips effects, so
  // tests that need them get its browser build. The first import can be slow.
  test: {
    testTimeout: 20_000,
    projects: [
      { extends: true, test: { name: "plain", include: ["src/**/*.test.ts"], exclude: ["src/**/*.effect.svelte.test.ts"] } },
      {
        extends: true,
        resolve: { conditions: ["browser"] },
        test: {
          name: "effects",
          include: ["src/**/*.effect.svelte.test.ts"],
          environment: "./src/lib/svelteClient.env.ts",
          server: { deps: { inline: [/svelte/] } },
        },
      },
    ],
  },

  // Vite options tailored for Tauri development and only applied in `tauri dev` or `tauri build`
  //
  // 1. prevent Vite from obscuring rust errors
  clearScreen: false,
  // 2. tauri expects a fixed port, fail if that port is not available
  server: {
    port: 1420,
    strictPort: true,
    host: host || "127.0.0.1",
    hmr: host
      ? {
          protocol: "ws",
          host,
          port: 1421,
        }
      : undefined,
    // packages/core sits outside the app, so the dev server may serve it too.
    fs: { allow: ["../../packages/core"] },
    watch: {
      // 3. tell Vite to ignore watching `src-tauri`
      ignored: ["**/src-tauri/**"],
    },
  },
}));
