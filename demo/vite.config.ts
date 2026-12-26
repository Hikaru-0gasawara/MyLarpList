import { svelte, vitePreprocess } from "@sveltejs/vite-plugin-svelte";
import { defineConfig } from "vite";

// The demo in the browser: `npm run demo`, or `npm run demo:build` for the page that GitHub Pages serves.
export default defineConfig({
  base: "./", // it is served from a folder of the site
  plugins: [svelte({ configFile: false, preprocess: vitePreprocess() })],
  server: { port: 1430, strictPort: true },
});
