import { LayoutGrid, Compass, GraduationCap, Settings, Plus, Cpu } from "lucide-react";
import { useStore } from "../lib/store";
import { navigate, useRoute, type Route } from "../lib/router";

export function Sidebar({ onNew }: { onNew: () => void }) {
  const route = useRoute();
  const vms = useStore((s) => s.vms);
  const qemu = useStore((s) => s.qemu);

  const items: { id: Route["name"]; label: string; icon: typeof LayoutGrid; route: Route }[] = [
    { id: "library", label: "Library", icon: LayoutGrid, route: { name: "library" } },
    { id: "distros", label: "Distros", icon: Compass, route: { name: "distros" } },
    { id: "learn", label: "Learn", icon: GraduationCap, route: { name: "learn" } },
    { id: "settings", label: "Settings", icon: Settings, route: { name: "settings" } },
  ];

  // A distro page still belongs to "Distros".
  const active = route.name === "distro" ? "distros" : route.name;

  return (
    <aside className="sidebar">
      <button className="btn primary" style={{ width: "100%", marginBottom: 10 }} onClick={onNew}>
        <Plus size={16} /> New virtual machine
      </button>

      <div className="nav-group-label">Workspace</div>
      {items.map(({ id, label, icon: Icon, route: target }) => (
        <button
          key={id}
          className={`nav-item ${active === id ? "active" : ""}`}
          onClick={() => navigate(target)}
        >
          <Icon size={17} strokeWidth={1.9} />
          <span>{label}</span>
          {id === "library" && vms.length > 0 && <span className="count">{vms.length}</span>}
        </button>
      ))}

      <div className="sidebar-foot">
        <div className="qemu-chip" title={qemu?.path ?? "QEMU not found"}>
          <span className={`dot ${qemu?.found ? "ok" : "bad"}`} />
          <Cpu size={13} style={{ opacity: 0.6 }} />
          <span style={{ overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
            {qemu?.found ? (qemu.whpx ? "QEMU · WHPX" : "QEMU · TCG") : "QEMU missing"}
          </span>
        </div>
      </div>
    </aside>
  );
}
