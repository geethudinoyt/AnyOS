import { useEffect, useMemo, useState } from "react";
import { ask } from "@tauri-apps/plugin-dialog";
import { Channel } from "@tauri-apps/api/core";
import { Boxes, Check, Download, Loader2, Search, ShieldCheck, X } from "lucide-react";
import { api } from "../lib/api";
import { useStore } from "../lib/store";
import { navigate } from "../lib/router";
import type { Pack, PackEvent } from "../types";

type InstallState = "installing" | "done" | "error";

/**
 * Optional Workbench Packs. The default Workbench stays small enough for the
 * release asset limit; heavier specialist toolchains are installed on demand
 * inside the Linux machine after the person confirms the size and packages.
 */
export function Packs() {
  const vms = useStore((s) => s.vms);
  const toast = useStore((s) => s.toast);
  const running = vms.filter((v) => v.running);
  const aptMachines = running.filter((v) =>
    /workbench|ubuntu|debian|mint|kali|pop|zorin/i.test(`${v.distro_id} ${v.distro_name}`),
  );

  const [vmId, setVmId] = useState<string | null>(null);
  const [packs, setPacks] = useState<Pack[]>([]);
  const [cat, setCat] = useState("All");
  const [q, setQ] = useState("");
  const [state, setState] = useState<Record<string, InstallState>>({});
  const [log, setLog] = useState<{ pack: string; line: string } | null>(null);

  useEffect(() => {
    api.listPacks().then(setPacks).catch(() => {});
  }, []);

  useEffect(() => {
    if ((!vmId || !aptMachines.some((v) => v.id === vmId)) && aptMachines.length) {
      setVmId(aptMachines[0].id);
    }
  }, [aptMachines, vmId]);

  const categories = useMemo(
    () => ["All", ...Array.from(new Set(packs.map((p) => p.category)))],
    [packs],
  );

  const visible = useMemo(() => {
    const needle = q.trim().toLowerCase();
    return packs.filter(
      (p) =>
        (cat === "All" || p.category === cat) &&
        (!needle ||
          p.name.toLowerCase().includes(needle) ||
          p.blurb.toLowerCase().includes(needle) ||
          p.packages.some((pkg) => pkg.includes(needle))),
    );
  }, [packs, cat, q]);

  const target = vms.find((v) => v.id === vmId);

  const install = async (pack: Pack) => {
    if (!vmId) {
      toast("Start AnyOS Workbench or an Ubuntu/Debian machine first", "info");
      return;
    }
    const yes = await ask(
      `Install the “${pack.name}” pack inside ${target?.name ?? "this Linux machine"}?\n\n` +
        `Approximate download: ${pack.approx_mb} MB. Needs internet inside Linux.\n\n` +
        `Packages: ${pack.packages.join(", ")}`,
      { title: "Install Workbench Pack", kind: "info" },
    );
    if (!yes) return;

    setState((s) => ({ ...s, [pack.id]: "installing" }));
    setLog({ pack: pack.name, line: "Starting…" });

    const channel = new Channel<PackEvent>();
    channel.onmessage = (event) => {
      if (event.done) {
        setState((s) => ({ ...s, [pack.id]: event.ok ? "done" : "error" }));
        toast(
          event.ok
            ? `${pack.name} pack is installed inside Linux`
            : `${pack.name} pack could not be installed`,
          event.ok ? "success" : "error",
        );
        setLog(null);
        return;
      }
      setLog({ pack: pack.name, line: event.line });
    };

    try {
      await api.installPack(vmId, pack.id, channel);
    } catch (e) {
      setState((s) => ({ ...s, [pack.id]: "error" }));
      toast(String(e), "error");
      setLog(null);
    }
  };

  return (
    <div className="page fade-in">
      <div className="page-head">
        <div>
          <div className="page-title">Packs</div>
          <div className="page-sub">
            Extra toolkits for Workbench — choose only what you need, installed inside Linux.
          </div>
        </div>
        <div className="apps-target">
          {aptMachines.length === 0 ? (
            <button className="btn sm" onClick={() => navigate({ name: "library" })}>
              <Boxes size={13} /> Open Workbench first
            </button>
          ) : (
            <>
              <span className="apps-target-label">Install into</span>
              <select
                className="input apps-select"
                value={vmId ?? ""}
                onChange={(e) => setVmId(e.target.value)}
              >
                {aptMachines.map((v) => (
                  <option key={v.id} value={v.id}>
                    {v.name}
                  </option>
                ))}
              </select>
            </>
          )}
        </div>
      </div>

      {aptMachines.length === 0 && (
        <div className="apps-note">
          <Boxes size={16} />
          <div>
            <b>Packs install inside a running Linux machine.</b>
            <span>
              Start AnyOS Workbench (or an Ubuntu/Debian-family machine) from the Library, then
              come back. Packs currently use apt-based Linux systems.
            </span>
          </div>
        </div>
      )}

      <div className="toolbar apps-toolbar">
        <div className="input-wrap">
          <Search size={15} />
          <input
            className="input"
            placeholder="Search packs or packages…"
            value={q}
            onChange={(e) => setQ(e.target.value)}
          />
        </div>
        <div className="chips">
          {categories.map((c) => (
            <button
              key={c}
              className={`chip ${cat === c ? "active" : ""}`}
              onClick={() => setCat(c)}
            >
              {c}
            </button>
          ))}
        </div>
      </div>

      <div className="apps-grid">
        {visible.map((pack) => {
          const st = state[pack.id];
          return (
            <div key={pack.id} className="app-card pack-card">
              <div className="app-card-head">
                <div className="app-name">{pack.name}</div>
                <span className="app-cat">{pack.category}</span>
              </div>
              <div className="app-desc">{pack.blurb}</div>
              <div className="pack-packages">
                {pack.packages.map((pkg) => (
                  <span className="pack-pkg" key={pkg}>
                    {pkg}
                  </span>
                ))}
              </div>
              <div className="app-foot">
                <span className="pack-size">About {pack.approx_mb} MB download</span>
                {st === "done" ? (
                  <span className="app-done">
                    <Check size={14} /> Installed
                  </span>
                ) : st === "error" ? (
                  <button className="btn sm" onClick={() => install(pack)}>
                    <X size={13} /> Retry
                  </button>
                ) : (
                  <button
                    className="btn sm"
                    onClick={() => install(pack)}
                    disabled={st === "installing" || !vmId}
                  >
                    {st === "installing" ? (
                      <>
                        <Loader2 size={13} className="spin" /> Installing
                      </>
                    ) : (
                      <>
                        <Download size={13} /> Install
                      </>
                    )}
                  </button>
                )}
              </div>
            </div>
          );
        })}
        {visible.length === 0 && <div className="apps-empty">Nothing matches that search.</div>}
      </div>

      {log && (
        <div className="apps-log">
          <Loader2 size={14} className="spin" />
          <b>{log.pack}</b>
          <span>{log.line || "Working…"}</span>
        </div>
      )}

      <div className="apps-foot-note">
        <ShieldCheck size={14} />
        Packs are installed only after you confirm the download size. They come from the Linux
        machine's own signed repositories and live inside that machine, never on Windows.
      </div>
    </div>
  );
}
