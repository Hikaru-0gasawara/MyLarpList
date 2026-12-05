# MyLarpList

A private, local tracker for movies, series, anime, manga and books. It runs as a Windows desktop app (Tauri 2 + Svelte 5) and keeps your data on your own computer, in `%APPDATA%\dev.mylarplist.desktop`. It does not use the internet.

## What Stage 1 does

- Add a Work by hand: its Media Type, title, year, creator, synopsis, Topics and Status. Its cover is chosen on its page.
- Browse your list by Media Type as covers, a wall or a table; filter it by Status and Topic, sort it, and search it with Ctrl+K.
- On a Work's page, set its Status and the dates of each Pass, give it a Score and write a Review. Everything saves as you type.
- Show every Score in the Score Format you choose (0 to 10, 0 to 100, percentage, letters or stars), with its Tier. Tier names, colors and cuts can be changed.
- Make a backup copy at the first start of each day, or whenever you ask, and restore one from Settings.
- Light and dark themes, and every screen works from the keyboard.

## Measurements

With 5000 Works of 3 Topics each, 300 of them with a 200 kB cover, measured by `node scripts/smoke.mjs --big` on the release build. The time of an action runs from the click or key to the next painted frame. Three runs each.

| | Before | After | Target |
|---|---|---|---|
| First card, first start of the day (makes the daily copy) | 2336–2386 ms | 1393–1621 ms | 2 s |
| First card, a later start the same day | 609–629 ms | 415–429 ms | 2 s |
| A Topic filter on | 45–47 ms | 28 ms | 100 ms |
| The same Topic off | 156–180 ms | 22 ms | 100 ms |
| The first letter of a search | 264–299 ms | 33–34 ms | 100 ms |
| Erasing it | 231–238 ms | 27–29 ms | 100 ms |
| Switching to the table | 770–821 ms | 33 ms | 100 ms |
| Back to a list scrolled 3000 px down | 995–1044 ms | 23–24 ms | 100 ms |

What changed: a long list draws 200 Works and adds the next 200 as you scroll or Tab near its end, and backups store covers without compressing them.

**Connections:** with that list open on a Work's page, Settings and the covers, `mylarplist.exe` and its six `msedgewebview2.exe` processes had no network connection at all (`Get-NetTCPConnection` and `Get-NetUDPEndpoint`, read every 0.3 s). The only one was `127.0.0.1:9333`, the debug port that the smoke test turns on.

**Installer:** `MyLarpList_0.1.0_x64-setup.exe`, 3.15 MiB (the program inside it is 12.6 MiB). It is not signed.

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
cargo test --manifest-path src-tauri/Cargo.toml          # Rust tests
npx tauri build --no-bundle && node scripts/smoke.mjs   # build and smoke-test the real program
node scripts/smoke.mjs --big                            # the measurements above, on the last build
npx tauri build          # build the NSIS installer, in src-tauri/target/release/bundle/nsis/
```

The smoke test opens the real window with a temporary data folder and the WebView2 debug port 9333, so close MyLarpList before running it.
