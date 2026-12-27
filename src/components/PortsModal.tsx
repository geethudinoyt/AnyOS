import { useState } from "react";
import { ExternalLink, Loader2, Network, Plus, Trash2, X } from "lucide-react";
import { api } from "../lib/api";
import { useStore } from "../lib/store";

/**
 * Per-machine port forwarding. A guest server (for example `python3 -m
 * http.server 8080`) becomes reachable on Windows at http://127.0.0.1:8080
 * without exposing it to the local network. Rules apply immediately while the
 * VM is running and are saved for every future start.
 */
export function PortsModal({ vmId, onClose }: { vmId: string; onClose: () => void }) {
  const vm = useStore((s) => s.vms.find((v) => v.id === vmId));
  const refreshVms = useStore((s) => s.refreshVms);
  const toast = useStore((s) => s.toast);
  const [guestPort, setGuestPort] = useState("");
  const [hostPort, setHostPort] = useState("");
  const [protocol, setProtocol] = useState("tcp");
  const [busy, setBusy] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  if (!vm) return null;

  const add = async () => {
    setError(null);
    const guest = Number(guestPort.trim());
    if (!Number.isInteger(guest) || guest < 1 || guest > 65535) {
      setError("Enter the port your server uses inside Linux (1–65535).");
      return;
    }
    let host: number | undefined;
    if (hostPort.trim()) {
      host = Number(hostPort.trim());
      if (!Number.isInteger(host) || host < 1 || host > 65535) {
        setError("The Windows port must be between 1 and 65535 — or leave it empty to use the same number.");
        return;
      }
    }
    setBusy("add");
    try {
      await api.addPortForward(vm.id, guest, host, protocol);
      await refreshVms();
      setGuestPort("");
      setHostPort("");
      toast(
        `Port ${host ?? guest} on this PC now reaches port ${guest} in ${vm.name}`,
        "success",
      );
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(null);
    }
  };

  const remove = async (host: number, proto: string) => {
    setError(null);
    setBusy(`${proto}-${host}`);
    try {
      await api.removePortForward(vm.id, host, proto);
      await refreshVms();
      toast(`Removed port ${host}`, "success");
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(null);
    }
  };

  const open = (host: number) => {
    api.openTarget(`http://127.0.0.1:${host}`).catch((e) => toast(String(e), "error"));
  };

  const presets = [
    { label: "Web :8080", port: 8080 },
    { label: "Jupyter :8888", port: 8888 },
    { label: "Node :3000", port: 3000 },
    { label: "Vite :5173", port: 5173 },
  ];

  return (
    <div className="overlay" onMouseDown={(e) => e.target === e.currentTarget && !busy && onClose()}>
      <div
        className="modal fade-in"
        role="dialog"
        aria-modal="true"
        aria-label={`Ports for ${vm.name}`}
        style={{ maxWidth: 580 }}
      >
        <div className="modal-head">
          <div style={{ display: "flex", alignItems: "flex-start", justifyContent: "space-between", gap: 12 }}>
            <div>
              <div className="modal-title">
                <Network size={17} style={{ verticalAlign: -2, marginRight: 7 }} />
                Ports · {vm.name}
              </div>
              <div className="modal-sub">
                Reach a server running inside Linux from this PC at{" "}
                <code>http://127.0.0.1:&lt;port&gt;</code>. Only this PC can connect — never
                your local network.
              </div>
            </div>
            <button className="btn sm ghost" onClick={onClose} aria-label="Close ports panel" disabled={!!busy}>
              <X size={14} />
            </button>
          </div>
        </div>

        <div className="modal-body">
          <div
            style={{
              display: "flex",
              gap: 8,
              alignItems: "flex-end",
              flexWrap: "wrap",
              padding: "12px",
              border: "1px solid var(--border)",
              borderRadius: 12,
              background: "var(--surface)",
            }}
          >
            <div className="field" style={{ flex: "1 1 130px" }}>
              <label htmlFor="pf-guest">Linux server port</label>
              <input
                id="pf-guest"
                className="input"
                inputMode="numeric"
                placeholder="e.g. 8080"
                value={guestPort}
                onChange={(e) => setGuestPort(e.target.value)}
                disabled={!!busy}
              />
            </div>
            <div className="field" style={{ flex: "1 1 130px" }}>
              <label htmlFor="pf-host">Windows port (optional)</label>
              <input
                id="pf-host"
                className="input"
                inputMode="numeric"
                placeholder="same number"
                value={hostPort}
                onChange={(e) => setHostPort(e.target.value)}
                disabled={!!busy}
              />
            </div>
            <div className="field" style={{ flex: "0 0 88px" }}>
              <label htmlFor="pf-proto">Protocol</label>
              <select
                id="pf-proto"
                className="input"
                value={protocol}
                onChange={(e) => setProtocol(e.target.value)}
                disabled={!!busy}
              >
                <option value="tcp">TCP</option>
                <option value="udp">UDP</option>
              </select>
            </div>
            <button className="btn primary" onClick={add} disabled={!!busy || !guestPort.trim()}>
              {busy === "add" ? <Loader2 size={14} className="spin" /> : <Plus size={14} />}
              Forward
            </button>
          </div>

          <div style={{ display: "flex", alignItems: "center", gap: 6, flexWrap: "wrap", marginTop: 10 }}>
            <span style={{ fontSize: 11.5, color: "var(--text-3)" }}>Common ports:</span>
            {presets.map((p) => (
              <button
                key={p.port}
                type="button"
                className="chip"
                onClick={() => setGuestPort(String(p.port))}
                disabled={!!busy}
              >
                {p.label}
              </button>
            ))}
          </div>

          {error && (
            <div
              role="alert"
              style={{
                marginTop: 12,
                padding: "9px 11px",
                borderRadius: 9,
                border: "1px solid rgba(248,113,113,0.35)",
                background: "rgba(248,113,113,0.08)",
                color: "var(--red)",
                fontSize: 12,
                lineHeight: 1.5,
              }}
            >
              {error}
            </div>
          )}

          <div style={{ marginTop: 18 }}>
            <div className="block-title" style={{ marginBottom: 8 }}>
              Forwarded ports ({vm.port_forwards?.length ?? 0})
            </div>
            {!vm.port_forwards || vm.port_forwards.length === 0 ? (
              <div style={{ fontSize: 12.5, color: "var(--text-3)", lineHeight: 1.6 }}>
                Nothing forwarded yet. Example: in Linux run{" "}
                <code>python3 -m http.server 8080</code>, add port 8080 here, then open{" "}
                <code>http://127.0.0.1:8080</code> on Windows.
              </div>
            ) : (
              <div style={{ display: "flex", flexDirection: "column", gap: 7 }}>
                {vm.port_forwards.map((rule) => {
                  const key = `${rule.protocol}-${rule.host_port}`;
                  const working = busy === key;
                  return (
                    <div
                      key={key}
                      style={{
                        display: "flex",
                        alignItems: "center",
                        gap: 10,
                        padding: "9px 11px",
                        border: "1px solid var(--border)",
                        borderRadius: 10,
                        background: "var(--surface)",
                      }}
                    >
                      <span className="badge">{rule.protocol.toUpperCase()}</span>
                      <div style={{ flex: 1, minWidth: 0, fontSize: 12.5 }}>
                        <code>127.0.0.1:{rule.host_port}</code>
                        <span style={{ color: "var(--text-3)" }}> → Linux port </span>
                        <code>{rule.guest_port}</code>
                      </div>
                      {rule.protocol === "tcp" && (
                        <button
                          className="btn sm"
                          title={`Open http://127.0.0.1:${rule.host_port}`}
                          aria-label={`Open http://127.0.0.1:${rule.host_port} in the default browser`}
                          onClick={() => open(rule.host_port)}
                        >
                          <ExternalLink size={13} /> Open
                        </button>
                      )}
                      <button
                        className="btn sm ghost danger-ghost"
                        title="Remove this forward"
                        aria-label={`Remove forward on port ${rule.host_port}`}
                        onClick={() => void remove(rule.host_port, rule.protocol)}
                        disabled={!!busy}
                      >
                        {working ? <Loader2 size={13} className="spin" /> : <Trash2 size={13} />}
                      </button>
                    </div>
                  );
                })}
              </div>
            )}
          </div>

          <div className="settings-note" style={{ paddingBottom: 0, marginTop: 14 }}>
            {vm.running
              ? "Changes apply immediately while the machine is running. Forwarding requires an app inside Linux to listen on 0.0.0.0 or 127.0.0.1 at that port."
              : "The machine is stopped. Saved ports open automatically the next time it starts."}
          </div>
        </div>

        <div className="modal-foot">
          <button className="btn" onClick={onClose} disabled={!!busy}>
            Done
          </button>
        </div>
      </div>
    </div>
  );
}
