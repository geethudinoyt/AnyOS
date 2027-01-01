import { LayoutGrid, Compass, Cpu, GraduationCap, PackageOpen, Boxes, Settings, Plus, LifeBuoy, Search, BookOpen } from "lucide-react";
import { useStore } from "../lib/store";
import { navigate, useRoute, type Route } from "../lib/router";

export function Sidebar({ onNew }: { onNew: () => void }) {
  const route = useRoute();
  const vms = useStore((s) => s.vms);
  const qemu = useStore((s) => s.qemu);
  // The headless AnyOS Builder is not one of the person's machines.
  const machineCount = vms.filter((v) => !v.builder).length;

  const items: { id: Route["name"]; label: string; icon: typeof LayoutGrid; route: Route }[] = [
    { id: "library", label: "Library", icon: LayoutGrid, route: { name: "library" } },
    { id: "distros", label: "Distros", icon: Compass, route: { name: "distros" } },
    { id: "apps", label: "Apps", icon: PackageOpen, route: { name: "apps" } },
    { id: "packs", label: "Packs", icon: Boxes, route: { name: "packs" } },
    { id: "gpu", label: "GPU & CUDA", icon: Cpu, route: { name: "gpu" } },
    { id: "learn", label: "Learn", icon: GraduationCap, route: { name: "learn" } },
    { id: "coach", label: "Linux Coach", icon: LifeBuoy, route: { name: "coach" } },
    { id: "settings", label: "Settings", icon: Settings, route: { name: "settings" } },
  ];

  // A distro page still belongs to "Distros".
  const active = route.name === "distro" ? "distros" : route.name;

  return (
    <aside className="sidebar" aria-label="Workspace">
      <button className="btn primary" style={{ width: "100%", marginBottom: 10 }} onClick={onNew}>
        <Plus size={16} /> New virtual machine
      </button>

      <div className="nav-group-label">Workspace</div>
      {items.map(({ id, label, icon: Icon, route: target }) => (
        <button
          key={id}
          className={`nav-item ${active === id ? "active" : ""}`}
          aria-current={active === id ? "page" : undefined}
          onClick={() => navigate(target)}
        >
          <Icon size={17} strokeWidth={1.9} />
          <span>{label}</span>
          {id === "library" && machineCount > 0 && <span className="count">{machineCount}</span>}
        </button>
      ))}

      <div className="sidebar-foot">
        <button
          type="button"
          className="palette-trigger"
          onClick={() => window.dispatchEvent(new Event("anyos:help-center"))}
          title="Open the offline Help Center"
          aria-label="Open Help Center"
        >
          <BookOpen size={13} /> Help Center
        </button>
        <button
          type="button"
          className="palette-trigger"
          onClick={() => window.dispatchEvent(new Event("anyos:open-palette"))}
          title="Open the command palette (Ctrl+K)"
          aria-label="Open command palette"
        >
          <Search size={13} /> Quick actions <kbd>Ctrl K</kbd>
        </button>
        <button
          className="qemu-chip"
          style={{ width: "100%", textAlign: "left", cursor: "pointer" }}
          onClick={() => navigate({ name: "settings" })}
          title={qemu?.path ?? "QEMU was not found on this PC"}
        >
          <span className={`dot ${qemu?.found ? "ok" : "bad"}`} />
          {qemu?.found
            ? qemu.whpx
              ? "QEMU ready"
              : "QEMU ready · slow"
            : "QEMU missing"}
        </button>
      </div>
    </aside>
  );
}
