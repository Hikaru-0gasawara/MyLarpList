# Local desktop app with Tauri 2, a Rust core and Svelte

MyLarpList is for one person on one computer, and a phone version comes later. We build a Tauri 2 desktop app: Rust owns storage (one SQLite file), provider requests, scoring and suggestions; Svelte with plain CSS draws the interface. Every comparable tracker we studied is a server that needs Docker, which this app exists to avoid.

## Considered Options

- **Self-hosted web server** (Yamtrack, Ryot, Floppy): works on phones today, but needs Docker and an always-on machine.
- **Electron**: no mobile target and no Rust core.
- **Native Rust UI** (Slint, Iced, egui): no CSS, and font, color and layout customization is a core requirement.

## Consequences

- Nothing syncs between devices. The phone version will need a sync design of its own.
- Building for iPhone requires a Mac.
