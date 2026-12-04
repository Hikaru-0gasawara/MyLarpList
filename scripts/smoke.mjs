// End-to-end smoke test: runs the built program and inspects its window over the WebView2 debug port.
// Add new checks with check(name, async (evaluate) => boolean).
import { spawn } from "node:child_process";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const PORT = 9333;
const exe = "src-tauri/target/release/mylarplist.exe";
const checks = [];
const check = (name, fn) => checks.push({ name, fn });

check("window shows the app name", async (evaluate) =>
  (await evaluate("document.querySelector('h1').textContent")) === "MyLarpList");

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

async function waitForTarget() {
  for (let i = 0; i < 60; i++) {
    try {
      const list = await (await fetch(`http://127.0.0.1:${PORT}/json`)).json();
      const page = list.find((p) => p.type === "page" && p.webSocketDebuggerUrl);
      if (page) return page.webSocketDebuggerUrl;
    } catch {}
    await sleep(250);
  }
  throw new Error("program did not open the debug port within 15 s");
}

async function connect(url) {
  const ws = new WebSocket(url);
  await new Promise((res, rej) => { ws.onopen = res; ws.onerror = () => rej(new Error("websocket failed")); });
  let id = 0;
  const pending = new Map();
  ws.onmessage = (e) => {
    const m = JSON.parse(e.data);
    pending.get(m.id)?.(m);
  };
  const evaluate = (js) => new Promise((res, rej) => {
    const n = ++id;
    pending.set(n, (m) => (m.error || m.result.exceptionDetails ? rej(new Error(JSON.stringify(m.error ?? m.result.exceptionDetails))) : res(m.result.result.value)));
    ws.send(JSON.stringify({ id: n, method: "Runtime.evaluate", params: { expression: js, returnByValue: true, awaitPromise: true } }));
  });
  return { evaluate, close: () => ws.close() };
}

const dir = mkdtempSync(join(tmpdir(), "mylarplist-smoke-"));
const child = spawn(exe, [], {
  env: { ...process.env, MYLARPLIST_DATA_DIR: dir, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${PORT}` },
  stdio: "ignore",
});
let failed = false;
try {
  const page = await connect(await waitForTarget());
  for (let i = 0; i < 60 && !(await page.evaluate("!!document.querySelector('#app > *')")); i++) await sleep(250);
  for (const { name, fn } of checks) {
    const ok = await fn(page.evaluate).catch((e) => { console.error(e.message); return false; });
    console.log(`${ok ? "ok  " : "FAIL"} ${name}`);
    failed ||= !ok;
  }
  page.close();
} catch (e) {
  console.error(e.message);
  failed = true;
} finally {
  child.kill();
  await sleep(500);
  try { rmSync(dir, { recursive: true, force: true }); } catch {}
}
if (!failed) console.log("smoke: ok");
process.exit(failed ? 1 : 0);
