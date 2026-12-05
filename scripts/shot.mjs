// Capture the AnyOS webview exactly as it renders, through CDP.
// usage: node shot.mjs <out.png>
import { writeFileSync } from "node:fs";

const out = process.argv[2] || "D:\\games\\anyos\\spike\\logs\\shot.png";

const list = await (await fetch("http://127.0.0.1:9222/json")).json();
const page = list.find((t) => t.type === "page");
if (!page) {
  console.error("no page target");
  process.exit(1);
}

const ws = new WebSocket(page.webSocketDebuggerUrl);
let id = 0;
const pending = new Map();
const send = (method, params = {}) => {
  const mid = ++id;
  ws.send(JSON.stringify({ id: mid, method, params }));
  return new Promise((res) => pending.set(mid, res));
};
ws.onmessage = (e) => {
  const msg = JSON.parse(e.data);
  if (msg.id && pending.has(msg.id)) {
    pending.get(msg.id)(msg);
    pending.delete(msg.id);
  }
};

await new Promise((r) => (ws.onopen = r));
// A webview that is occluded (window behind another app) stops compositing,
// so captures come back as a stale frame. Bringing the page to the front
// forces a fresh composite before the screenshot is taken.
await send("Page.enable");
await send("Page.bringToFront");
await new Promise((r) => setTimeout(r, 400));
const r = await send("Page.captureScreenshot", { format: "png", captureBeyondViewport: false });
if (!r.result?.data) {
  console.error("capture failed", JSON.stringify(r));
  process.exit(1);
}
writeFileSync(out, Buffer.from(r.result.data, "base64"));
console.log("saved", out);
ws.close();
process.exit(0);
