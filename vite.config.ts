/// <reference types="vitest/config" />
import { defineConfig } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";
import { svelteTesting } from "@testing-library/svelte/vite";

export default defineConfig({
  plugins: [svelte(), svelteTesting()],
  clearScreen: false,
  server: { port: 1420, strictPort: true },
  // Vitest empties every CSS import; the tests that read app.css as text need it whole.
  test: { environment: "jsdom", setupFiles: ["src/lib/test-setup.ts"], css: { include: [/app\.css\?raw$/] } },
});
