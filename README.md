# MyLarpList

A private, local tracker for movies, series, anime, manga and books. It runs as a Windows desktop app (Tauri 2 + Svelte 5) and keeps your data on your own computer. It does not use the internet.

Right now the app only opens an empty window; the tracker itself is still to come.

## Requirements

- Node.js and npm
- Rust (stable, via rustup)
- Visual Studio Build Tools with the C++ workload, and WebView2

## Commands

```
npm install
npm run tauri dev        # run the app with hot reload
npm run check            # type and accessibility checks
npm test                 # unit tests
npx tauri build --no-bundle && node scripts/smoke.mjs   # build and smoke-test the real program
npx tauri build          # build the NSIS installer
```
