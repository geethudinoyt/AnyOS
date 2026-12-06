// Minimal CDP client for the AnyOS WebView2 instance.
// usage: node cdp.mjs eval "<js expression>"
//        node cdp.mjs eval-file <path>  (runs a file, no shell quoting)
//        node cdp.mjs console          (dumps buffered console + logs for 2s)
import { readFileSync } from "node:fs";

const mode = process.argv[2] || "eval";
const expr =
  mode === "eval-file"
    ? `(async () => {\n${readFileSync(process.argv[3], "utf8")}\n})()`
    : process.argv[3] || "1+1";

const list = await (await fetch("http://127.0.0.1:9222/json")).json();
const page = list.find((t) => t.type === "page");
if (!page) {
  console.log("no page target", JSON.stringify(list, null, 2));
  process.exit(1);
}
const ws = new WebSocket(page.webSocketDebuggerUrl);
let id = 0;
const pending = new Map();

function send(method, params = {}) {
  const mid = ++id;
  ws.send(JSON.stringify({ id: mid, method, params }));
  return new Promise((res) => pending.set(mid, res));
}

ws.onmessage = (e) => {
  const msg = JSON.parse(e.data);
  if (msg.id && pending.has(msg.id)) {
    pending.get(msg.id)(msg);
    pending.delete(msg.id);
  } else if (msg.method === "Runtime.consoleAPICalled") {
    const args = msg.params.args.map((a) => a.value ?? a.description ?? a.type).join(" ");
    console.log(`[console.${msg.params.type}] ${args}`);
  } else if (msg.method === "Runtime.exceptionThrown") {
    console.log("[exception]", msg.params.exceptionDetails.text, msg.params.exceptionDetails.exception?.description || "");
  } else if (msg.method === "Log.entryAdded") {
    console.log(`[log.${msg.params.entry.level}] ${msg.params.entry.text}`);
  }
};

await new Promise((r) => (ws.onopen = r));
await send("Runtime.enable");
await send("Log.enable");

if (mode === "key") {
  // Real key event through the browser input pipeline (not a synthetic DOM
  // event), so the guest's noVNC handler sees it too.
  const key = process.argv[3];
  const modifiers = Number(process.argv[4] || 0);
  await send("Input.dispatchKeyEvent", {
    type: "rawKeyDown",
    key,
    code: key,
    windowsVirtualKeyCode: key.toUpperCase().charCodeAt(0),
    modifiers,
  });
  await send("Input.dispatchKeyEvent", { type: "keyUp", key, modifiers });
  console.log("sent", key, modifiers);
  ws.close();
  process.exit(0);
}

if (mode === "eval" || mode === "eval-file") {
  const r = await send("Runtime.evaluate", {
    expression: expr,
    awaitPromise: true,
    returnByValue: true,
  });
  console.log(JSON.stringify(r.result?.result?.value ?? r.result, null, 2));
  ws.close();
  process.exit(0);
} else {
  // replay recent history then wait
  await send("Runtime.evaluate", { expression: "location.href", returnByValue: true });
  await new Promise((r) => setTimeout(r, 2500));
  ws.close();
  process.exit(0);
}
