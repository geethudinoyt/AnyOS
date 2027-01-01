import { useEffect, useMemo, useRef, useState } from "react";
import {
  Boxes,
  Compass,
  Cpu,
  FolderOpen,
  GraduationCap,
  LayoutGrid,
  Keyboard,
  LifeBuoy,
  Monitor,
  Sparkles,
  PackageOpen,
  Pause,
  Play,
  Power,
  Search,
  Settings as SettingsIcon,
  TerminalSquare,
  type LucideIcon,
} from "lucide-react";
import { api } from "../lib/api";
import { navigate } from "../lib/router";
import { useStore } from "../lib/store";

interface PaletteItem {
  id: string;
  group: string;
  label: string;
  sub?: string;
  hint?: string;
  icon: LucideIcon;
  keywords?: string;
  run: () => void;
}

function matches(text: string, query: string): number {
  const q = query.trim().toLowerCase();
  const t = text.toLowerCase();
  if (!q) return 1;
  const at = t.indexOf(q);
  if (at >= 0) return 200 - Math.min(at, 100);
  let score = 0;
  for (const token of q.split(/\s+/).filter(Boolean)) {
    const idx = t.indexOf(token);
    if (idx < 0) return 0;
    score += 20 - Math.min(idx, 10);
  }
  return score;
}

/**
 * Global command palette (Ctrl+K): jump to any screen or act on a machine
 * without hunting through the sidebar. Fully keyboard driven.
 */
export function CommandPalette({ open, onClose }: { open: boolean; onClose: () => void }) {
  const [query, setQuery] = useState("");
  const [active, setActive] = useState(0);
  const inputRef = useRef<HTMLInputElement>(null);
  const returnFocus = useRef<HTMLElement | null>(null);
  const vms = useStore((s) => s.vms);

  useEffect(() => {
    if (open) {
      // Remember where the person was so closing the palette returns focus
      // there instead of dropping it at the top of the page.
      const focused = document.activeElement;
      returnFocus.current = focused instanceof HTMLElement ? focused : null;
      setQuery("");
      setActive(0);
      // Focus after the overlay is painted.
      const timer = window.setTimeout(() => inputRef.current?.focus(), 0);
      return () => window.clearTimeout(timer);
    }
    const target = returnFocus.current;
    returnFocus.current = null;
    if (target && document.contains(target)) {
      window.setTimeout(() => target.focus(), 0);
    }
  }, [open]);

  const items = useMemo<PaletteItem[]>(() => {
    const go = (route: Parameters<typeof navigate>[0]) => () => {
      onClose();
      navigate(route);
    };
    const screens: PaletteItem[] = [
      { id: "go-library", group: "Go to", label: "Library", sub: "Your virtual machines", icon: LayoutGrid, keywords: "home machines vms", run: go({ name: "library" }) },
      { id: "go-distros", group: "Go to", label: "Distros", sub: "Browse Linux distributions to install", icon: Compass, keywords: "catalog download ubuntu debian", run: go({ name: "distros" }) },
      { id: "go-apps", group: "Go to", label: "Apps", sub: "Install, update or uninstall apps inside a machine", icon: PackageOpen, keywords: "software install uninstall", run: go({ name: "apps" }) },
      { id: "go-packs", group: "Go to", label: "Packs", sub: "Toolkits like Data & AI, Containers, 3D & CAD", icon: Boxes, keywords: "toolkit rust python containers blender", run: go({ name: "packs" }) },
      { id: "go-gpu", group: "Go to", label: "GPU & CUDA", sub: "CUDA runtime and GPU scripts on this PC", icon: Cpu, keywords: "nvidia cuda gpu", run: go({ name: "gpu" }) },
      { id: "go-learn", group: "Go to", label: "Learn", sub: "Guided Linux lessons and glossary", icon: GraduationCap, keywords: "guide tutorial help linux", run: go({ name: "learn" }) },
      { id: "go-coach", group: "Go to", label: "Linux Coach", sub: "Offline explanations for errors and how-to questions", icon: LifeBuoy, keywords: "help error explain troubleshoot offline", run: go({ name: "coach" }) },
      { id: "go-settings", group: "Go to", label: "Settings", sub: "Account, defaults, update channel, storage", icon: SettingsIcon, keywords: "preferences update channel beta stable", run: go({ name: "settings" }) },
      { id: "act-shortcuts", group: "Actions", label: "Keyboard shortcuts", sub: "AnyOS and Linux desktop shortcut sheet (F1)", icon: Keyboard, keywords: "help keys f1 ctrl question", run: () => { onClose(); window.dispatchEvent(new Event("anyos:shortcuts")); } },
      { id: "act-whats-new", group: "Actions", label: "What's new", sub: "Highlights of this AnyOS version", icon: Sparkles, keywords: "update changes release notes tour", run: () => { onClose(); window.dispatchEvent(new Event("anyos:whats-new")); } },
      { id: "act-release-notes", group: "Actions", label: "Release notes & update history", sub: "Every app version plus Engine and Workbench notes", icon: Keyboard, keywords: "changelog history versions content updates signing", run: () => { onClose(); window.dispatchEvent(new Event("anyos:release-notes")); } },
      { id: "act-help-center", group: "Actions", label: "Help Center", sub: "Searchable offline guides for every part of AnyOS", icon: LifeBuoy, keywords: "help docs guide manual troubleshooting offline", run: () => { onClose(); window.dispatchEvent(new Event("anyos:help-center")); } },
      { id: "act-glossary", group: "Actions", label: "What does this mean?", sub: "Plain-language glossary with why each term matters", icon: LifeBuoy, keywords: "glossary terms explain vcpu qcow2 snapshot whpx flatpak", run: () => { onClose(); window.dispatchEvent(new CustomEvent("anyos:what-does-this-mean", { detail: { id: null } })); } },
    ];

    const machineItems: PaletteItem[] = [];
    for (const vm of vms.filter((v) => !v.builder)) {
      const state = vm.running ? (vm.suspended ? "Paused" : "Running") : "Stopped";
      if (vm.running) {
        machineItems.push({
          id: `vm-${vm.id}-display`,
          group: "Machines",
          label: `Open ${vm.name}`,
          sub: `${state} · open the desktop`,
          hint: vm.gpu_mode === "vnc" ? "VNC" : "Open",
          icon: Monitor,
          keywords: "display desktop screen open vnc gl",
          run: () => {
            onClose();
            useStore.getState().openDisplay(vm.id);
          },
        });
        machineItems.push({
          id: `vm-${vm.id}-terminal`,
          group: "Machines",
          label: `Terminal for ${vm.name}`,
          sub: `${state} · tabs and split panes`,
          icon: TerminalSquare,
          keywords: "shell terminal bash console ssh",
          run: () => {
            onClose();
            useStore.getState().openTerminal(vm.id);
          },
        });
        if (!vm.suspended) {
          machineItems.push({
            id: `vm-${vm.id}-suspend`,
            group: "Machines",
            label: `Pause ${vm.name}`,
            sub: "Suspend the machine and free CPU",
            icon: Pause,
            keywords: "pause suspend",
            run: () => {
              onClose();
              useStore.getState().suspendVm(vm.id);
            },
          });
        }
        machineItems.push({
          id: `vm-${vm.id}-stop`,
          group: "Machines",
          label: `Stop ${vm.name}`,
          sub: "Power off the machine",
          icon: Power,
          keywords: "stop shutdown power off",
          run: () => {
            onClose();
            useStore.getState().stopVm(vm.id);
          },
        });
      } else {
        machineItems.push({
          id: `vm-${vm.id}-start`,
          group: "Machines",
          label: `Start ${vm.name}`,
          sub: `${state} · boot this machine`,
          icon: Play,
          keywords: "start boot run",
          run: () => {
            onClose();
            useStore.getState().startVm(vm.id);
          },
        });
      }
      machineItems.push({
        id: `vm-${vm.id}-folder`,
        group: "Machines",
        label: `Open shared folder for ${vm.name}`,
        sub: "Files shared between Windows and Linux",
        icon: FolderOpen,
        keywords: "share folder files open",
        run: () => {
          onClose();
          api
            .vmShareDir(vm.id)
            .then((p) => api.openTarget(p))
            .catch(() => {});
        },
      });
    }
    return [...screens, ...machineItems];
  }, [vms, onClose]);

  const visible = useMemo(() => {
    const scored = items
      .map((item) => ({
        item,
        score: matches(`${item.label} ${item.sub ?? ""} ${item.keywords ?? ""} ${item.group}`, query),
      }))
      .filter((entry) => entry.score > 0);
    // Keep the authored order within equal scores so screens stay predictable.
    return scored
      .map((entry, index) => ({ ...entry, index }))
      .sort((a, b) => b.score - a.score || a.index - b.index)
      .map((entry) => entry.item);
  }, [items, query]);

  useEffect(() => {
    setActive(0);
  }, [query, open]);

  useEffect(() => {
    if (!open) return;
    const el = document.getElementById(`palette-item-${active}`);
    el?.scrollIntoView({ block: "nearest" });
  }, [active, open]);

  if (!open) return null;

  const activate = (index: number) => {
    const item = visible[index];
    if (item) item.run();
  };

  const onKeyDown = (e: React.KeyboardEvent) => {
    if (e.key === "Escape") {
      e.preventDefault();
      onClose();
    } else if (e.key === "ArrowDown") {
      e.preventDefault();
      setActive((i) => (visible.length ? (i + 1) % visible.length : 0));
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      setActive((i) => (visible.length ? (i - 1 + visible.length) % visible.length : 0));
    } else if (e.key === "Enter") {
      e.preventDefault();
      activate(active);
    }
  };

  let lastGroup = "";

  return (
    <div
      className="palette-overlay"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div
        className="palette"
        role="dialog"
        aria-modal="true"
        aria-label="Command palette"
        onKeyDown={onKeyDown}
      >
        <div className="palette-input-row">
          <Search size={17} aria-hidden="true" />
          <input
            ref={inputRef}
            className="palette-input"
            type="text"
            role="combobox"
            aria-label="Search commands"
            aria-expanded="true"
            aria-controls="palette-listbox"
            aria-autocomplete="list"
            aria-activedescendant={visible[active] ? `palette-item-${active}` : undefined}
            placeholder="Type a command or search machines…"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            autoComplete="off"
            spellCheck={false}
          />
          <kbd className="palette-kbd">Esc</kbd>
        </div>
        <div id="palette-listbox" className="palette-list" role="listbox" aria-label="Commands">
          {visible.length === 0 && (
            <div className="palette-empty" role="status">
              No commands match “{query.trim()}”.
            </div>
          )}
          {visible.map((item, index) => {
            const Icon = item.icon;
            const showGroup = item.group !== lastGroup;
            lastGroup = item.group;
            return (
              <div key={item.id} role="presentation">
                {showGroup && (
                  <div className="palette-group" role="presentation">
                    {item.group}
                  </div>
                )}
                <button
                  type="button"
                  id={`palette-item-${index}`}
                  role="option"
                  aria-selected={index === active}
                  className={`palette-item ${index === active ? "active" : ""}`}
                  onMouseMove={() => {
                    if (active !== index) setActive(index);
                  }}
                  onClick={() => activate(index)}
                >
                  <span className="palette-icon">
                    <Icon size={15} />
                  </span>
                  <span className="palette-label">
                    {item.label}
                    {item.sub && <small>{item.sub}</small>}
                  </span>
                  {item.hint && <span className="palette-hint">{item.hint}</span>}
                </button>
              </div>
            );
          })}
        </div>
        <div className="palette-foot">
          <span>
            <kbd className="palette-kbd">↑</kbd>
            <kbd className="palette-kbd">↓</kbd> move
          </span>
          <span>
            <kbd className="palette-kbd">Enter</kbd> run
          </span>
          <span>
            <kbd className="palette-kbd">Esc</kbd> close
          </span>
        </div>
      </div>
    </div>
  );
}
