export interface GlossaryTerm {
  id: string;
  term: string;
  plain: string;
  why: string;
}

/** Plain-language explanations with a "Why this matters" sentence. */
export const GLOSSARY_TERMS: GlossaryTerm[] = [
  {
    id: "memory",
    term: "Memory (RAM)",
    plain:
      "The fast working memory this PC shares between Windows and Linux machines. A virtual machine reserves its memory while it is running.",
    why: "If you give Linux too much, Windows and your browser start swapping and everything slows down. If you give it too little, Linux closes apps or runs out of memory. AnyOS recommends a safe share and keeps headroom for Windows.",
  },
  {
    id: "vcpu",
    term: "Processors (vCPU)",
    plain:
      "Virtual processor threads given to a Linux machine. Each vCPU is scheduled on a real thread of this PC's processor.",
    why: "More vCPUs help builds, software rendering and heavy apps, but leaving too few for Windows makes the whole PC feel sluggish. A balanced count keeps both sides responsive.",
  },
  {
    id: "virtual-disk",
    term: "Virtual disk (qcow2)",
    plain:
      "A disk file that starts small and grows as Linux writes data, up to the maximum size shown. The small overlay sits on top of a read-only base image.",
    why: "The virtual size (for example 64 GB) is the maximum Linux can use, not the space used on Windows today. You can grow a disk later, but a virtual disk never shrinks automatically.",
  },
  {
    id: "performance-mode",
    term: "Performance mode",
    plain:
      "A preset that fills in memory, processor and graphics settings: Low for small or busy PCs, Balanced for everyday use, High for CAD, games and software rendering.",
    why: "Picking a mode is faster than tuning each slider and avoids starving Windows. You can still adjust every value afterwards; changes apply after a stop and start.",
  },
  {
    id: "hardware-3d",
    term: "Hardware 3D (virgl)",
    plain:
      "An optional display path that uses this PC's graphics card through a virtio-gpu + virgl window instead of drawing the desktop in software.",
    why: "It can make 3D and compositing smoother, but it is newer and can fail on some drivers. AnyOS always falls back to the reliable software display (VNC) if it cannot start.",
  },
  {
    id: "vnc",
    term: "Software display (VNC)",
    plain:
      "AnyOS draws the Linux desktop as images streamed into the AnyOS window. It works on every PC and supports the clipboard paste button.",
    why: "VNC is slower for 3D graphics but the most reliable way to see and control Linux, so it is the default and the automatic fallback.",
  },
  {
    id: "offline",
    term: "Offline practice machine",
    plain:
      "An in-guest firewall rule that blocks internet and local-network traffic from inside Linux while keeping SSH, the AnyOS terminal, the guest agent and shared-folder sync working.",
    why: "It lets you practise Linux or run untrusted exercises without risking your network, while you can still type commands and move files from AnyOS.",
  },
  {
    id: "ephemeral",
    term: "Ephemeral machine",
    plain:
      "A machine whose disk is thrown away and recreated from the clean base image every time it shuts down. Your shared folder with Windows is kept.",
    why: "Every session starts fresh, so mistakes or downloads do not pile up. Keep important work in ~/AnyOS or elsewhere outside the machine because everything else is erased on shutdown.",
  },
  {
    id: "restore-point",
    term: "Restore point",
    plain:
      "A named snapshot saved inside the machine's disk while it is stopped. Restoring rewinds the disk to that moment.",
    why: "It is the fastest way to undo a risky change, but it lives on the same disk - use Backups for a full copy that survives deleting the machine or losing the drive.",
  },
  {
    id: "quiet-mode",
    term: "Quiet mode",
    plain:
      "Runs Linux engines at below-normal Windows priority and also engages while Windows Battery Saver is on.",
    why: "The PC stays cooler and quieter and Windows stays responsive; Linux workloads still run, just using spare capacity first.",
  },
  {
    id: "host-load-guard",
    term: "Host-load guard",
    plain:
      "A watcher that notices when other Windows apps hold this PC above 85% CPU for several seconds and lowers Linux engines to below-normal priority until load drops below 65%.",
    why: "It prevents background virtual machines from making Windows, meetings or games stutter when you are busy on the host.",
  },
  {
    id: "auto-extend",
    term: "Automatic storage extension",
    plain:
      "When a running machine gets low on disk and this PC has free space, AnyOS can grow the virtual disk and the Linux filesystem automatically.",
    why: "It avoids failed installs and downloads. Off by default: AnyOS first asks with a clear alert unless you turn this on.",
  },
  {
    id: "whpx",
    term: "WHPX (Windows Hypervisor Platform)",
    plain:
      "A Windows feature that lets QEMU run Linux machines with hardware acceleration instead of slow software emulation.",
    why: "Without WHPX, Linux still runs but can be many times slower. AnyOS can open Windows features for you to enable it (a restart is required).",
  },
  {
    id: "flatpak",
    term: "Flatpak + Flathub",
    plain:
      "Flatpak is an app-packaging system with its own sandboxing; Flathub is the public catalog of Flatpak apps.",
    why: "It gives you thousands of apps on any Linux distro, including newer versions than the distro repository has, without mixing them into the system packages.",
  },
  {
    id: "port-forward",
    term: "Port forwarding",
    plain:
      "A loopback-only rule that maps a port inside Linux to 127.0.0.1 on Windows so your Windows browser or tool can reach a server running in Linux.",
    why: "It lets you test a dev server from Windows without exposing it to your local network. Rules bind to 127.0.0.1 only and can be removed at any time.",
  },
  {
    id: "container",
    term: "Containers (Podman / Docker)",
    plain:
      "Isolated application environments that share the Linux kernel. Podman is rootless; Docker runs a daemon and adds your user to the docker group.",
    why: "They package an app with its dependencies so it runs the same everywhere. Containers do not need nested virtualization, which Windows WHPX cannot provide.",
  },
  {
    id: "cloud-image",
    term: "Cloud image",
    plain:
      "A prebuilt Linux disk image configured automatically on first boot with your account, SSH key and hostname.",
    why: "It starts in seconds without an installer and works smoothly with AnyOS tools; desktop ISOs are larger and use the normal install wizard instead.",
  },
];

export const GLOSSARY_BY_ID: Record<string, GlossaryTerm> = Object.fromEntries(
  GLOSSARY_TERMS.map((t) => [t.id, t]),
);

export function searchGlossary(query: string): GlossaryTerm[] {
  const q = query.trim().toLowerCase();
  if (!q) return GLOSSARY_TERMS;
  return GLOSSARY_TERMS.filter((t) =>
    `${t.term} ${t.plain} ${t.why}`.toLowerCase().includes(q),
  );
}
