// Drive the guest through the app's own noVNC client, exactly like a person:
// real PointerEvents on the canvas and real KeyboardEvents with a `code`, so
// modifier handling and coordinate scaling are exercised for real.
//
// usage: node scripts/cdp.mjs eval-file scripts/guest-input.js
const sleep = (ms) => new Promise((res) => setTimeout(res, ms));
const rfb = window.__rfb;
if (!rfb) throw new Error("display is not open");

const canvas = document.querySelector(".rfb-target canvas") || document.querySelector("canvas");
const rect = canvas.getBoundingClientRect();

// Screenshot coordinates are device pixels at 1.5x DPI; convert them to the
// guest framebuffer through the canvas rect.
const toGuest = (px, py) => ({
  x: ((px / 1.5 - rect.left) / rect.width) * canvas.width,
  y: ((py / 1.5 - rect.top) / rect.height) * canvas.height,
});

const pointer = (type, px, py) => {
  const { x, y } = toGuest(px, py);
  canvas.dispatchEvent(
    new PointerEvent(type, {
      clientX: rect.left + (x / canvas.width) * rect.width,
      clientY: rect.top + (y / canvas.height) * rect.height,
      bubbles: true,
      cancelable: true,
      pointerId: 1,
      pointerType: "mouse",
      isPrimary: true,
      button: type === "pointermove" ? -1 : 0,
      buttons: type === "pointerup" ? 0 : type === "pointermove" ? 0 : 1,
    }),
  );
};

const click = async (px, py) => {
  pointer("pointermove", px, py);
  await sleep(100);
  pointer("pointerdown", px, py);
  await sleep(80);
  pointer("pointerup", px, py);
  await sleep(500);
};

const fire = (type, key, code, keyCode) =>
  canvas.dispatchEvent(
    new KeyboardEvent(type, {
      key,
      code,
      keyCode,
      which: keyCode,
      bubbles: true,
      cancelable: true,
    }),
  );

const press = async (key, code, keyCode) => {
  fire("keydown", key, code, keyCode);
  await sleep(70);
  fire("keyup", key, code, keyCode);
  await sleep(70);
};

const type = async (text) => {
  for (const ch of text) await press(ch, null, ch.toUpperCase().charCodeAt(0));
};

// Super opens the Activities overview, so a search + Enter launches an app the
// same way a person would.
const launch = async (name) => {
  await press("Meta", "MetaLeft", 91);
  await sleep(1100);
  await type(name);
  await sleep(1200);
  await press("Enter", "Enter", 13);
  await sleep(3500);
};

await launch("Files");
return "opened Files";
