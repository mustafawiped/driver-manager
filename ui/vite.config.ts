/// <reference types="vitest/config" />
import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

// Tauri loads the dev server on a fixed port and the production build from `dist`.
// The build entry is Vite's default, `<root>/index.html`, and nothing else:
// `preview.html` (the browser preview with mocked IPC) is served in development only.
export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  envPrefix: ["VITE_", "TAURI_ENV_"],
  server: {
    port: 1420,
    strictPort: true,
  },
  build: {
    target: "chrome120",
    outDir: "dist",
    // The production CSP (`default-src 'self'`) blocks data: URLs for fonts and SVG,
    // so every asset is emitted as a file.
    assetsInlineLimit: 0,
  },
  test: {
    include: ["src/**/*.test.ts"],
    environment: "node",
  },
});
