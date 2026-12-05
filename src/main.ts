import { mount } from "svelte";
import { isTauri } from "@tauri-apps/api/core";
import "./app.css";
import App from "./App.svelte";
import { t } from "./lib/strings";

const target = document.getElementById("app")!;
// A plain browser has no app behind the page: say so instead of showing a black screen.
if (isTauri()) mount(App, { target });
else {
  target.className = "browser-only";
  target.textContent = t.browserOnly;
}
