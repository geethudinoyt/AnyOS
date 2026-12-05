// End-to-end probe of the AnyOS WebSocket->VNC bridge.
const port = process.argv[2] || "14915";
const ws = new WebSocket(`ws://127.0.0.1:${port}`);
ws.binaryType = "arraybuffer";

const timer = setTimeout(() => {
  console.log("TIMEOUT - no data");
  process.exit(1);
}, 6000);

ws.onopen = () => {
  console.log("ws open");
  ws.send(new TextEncoder().encode("RFB 003.008\n"));
};

ws.onmessage = (e) => {
  const buf = new Uint8Array(e.data);
  console.log("got", buf.length, "bytes:", JSON.stringify(new TextDecoder().decode(buf.slice(0, 32))));
  clearTimeout(timer);
  ws.close();
  process.exit(0);
};

ws.onerror = (e) => {
  console.log("ws error", e.message || e);
  process.exit(1);
};
