// Run a command inside an AnyOS guest over SSH (password auth).
// usage: node sshrun.mjs <port> "<command>"
import { Client } from "ssh2";

const port = Number(process.argv[2] || 14913);
const cmd = process.argv[3] || "echo hello";

const conn = new Client();
const timeout = setTimeout(() => {
  console.error("TIMEOUT connecting to guest");
  process.exit(1);
}, 15000);

conn
  .on("ready", () => {
    clearTimeout(timeout);
    conn.exec(cmd, (err, stream) => {
      if (err) {
        console.error("exec error:", err.message);
        process.exit(1);
      }
      let out = "";
      stream
        .on("close", () => {
          process.stdout.write(out);
          conn.end();
          process.exit(0);
        })
        .on("data", (d) => (out += d.toString()))
        .stderr.on("data", (d) => (out += d.toString()));
    });
  })
  .on("error", (e) => {
    clearTimeout(timeout);
    console.error("SSH error:", e.message);
    process.exit(1);
  })
  .connect({
    host: "127.0.0.1",
    port,
    username: "anyos",
    password: "anyos",
    readyTimeout: 12000,
    algorithms: { serverHostKey: ["ssh-ed25519", "ecdsa-sha2-nistp256", "rsa-sha2-512"] },
  });
