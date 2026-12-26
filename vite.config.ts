/// <reference types="vitest/config" />
import { defineConfig } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";
import { svelteTesting } from "@testing-library/svelte/vite";

export default defineConfig({
  plugins: [svelte(), svelteTesting()],
  clearScreen: false,
  // Tauri watches src-tauri itself; its build folders hold so many files that watching them here leaves the window blank for a while.
  server: { port: 1420, strictPort: true, watch: { ignored: ["**/src-tauri/**"] } },
  // Vitest empties every CSS import; the tests that read app.css as text need it whole.
  test: { environment: "jsdom", setupFiles: ["src/lib/test-setup.ts"], css: { include: [/app\.css\?raw$/] } },
});
