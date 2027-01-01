/**
 * Local metadata behind the Distros filters, "Best for beginners" badges and
 * the per-distro compatibility strip. Values reflect what AnyOS can honestly
 * promise for each image (cloud images are automatic; installer ISOs need the
 * normal OS installation first).
 */
export type Difficulty = "Beginner" | "Intermediate" | "Advanced";
export type Compat = "yes" | "partial" | "no";

export interface DistroCompat {
  agent: Compat;
  sharedFolders: Compat;
  clipboard: Compat;
  autoResize: Compat;
  snapshots: Compat;
}

export interface DistroMeta {
  difficulty: Difficulty;
  beginner: boolean;
  purposes: string[];
  compat: DistroCompat;
}

const CLOUD: DistroCompat = {
  agent: "yes",
  sharedFolders: "yes",
  clipboard: "yes",
  autoResize: "partial", // becomes available after a desktop with XRandR is installed
  snapshots: "yes",
};

const ISO: DistroCompat = {
  agent: "partial", // the guest agent is installed once the OS is installed and SSH is available
  sharedFolders: "partial",
  clipboard: "partial",
  autoResize: "yes",
  snapshots: "yes",
};

export const DISTRO_META: Record<string, DistroMeta> = {
  "ubuntu-2404": {
    difficulty: "Beginner",
    beginner: true,
    purposes: ["Everyday", "Development", "Servers", "Learning"],
    compat: CLOUD,
  },
  "ubuntu-2604": {
    difficulty: "Beginner",
    beginner: true,
    purposes: ["Everyday", "Development", "Servers"],
    compat: CLOUD,
  },
  "debian-13": {
    difficulty: "Beginner",
    beginner: true,
    purposes: ["Servers", "Development", "Everyday", "Enterprise"],
    compat: CLOUD,
  },
  "fedora-45": {
    difficulty: "Intermediate",
    beginner: false,
    purposes: ["Development", "Everyday", "Enterprise"],
    compat: CLOUD,
  },
  "alpine-323": {
    difficulty: "Intermediate",
    beginner: false,
    purposes: ["Lightweight", "Servers", "Learning"],
    compat: CLOUD,
  },
  "rocky-9": {
    difficulty: "Intermediate",
    beginner: false,
    purposes: ["Servers", "Enterprise"],
    compat: CLOUD,
  },
  "almalinux-9": {
    difficulty: "Intermediate",
    beginner: false,
    purposes: ["Servers", "Enterprise"],
    compat: CLOUD,
  },
  "ubuntu-desktop-2404": {
    difficulty: "Beginner",
    beginner: true,
    purposes: ["Everyday", "Learning", "Development"],
    compat: ISO,
  },
  "linux-mint-22": {
    difficulty: "Beginner",
    beginner: true,
    purposes: ["Everyday", "Learning"],
    compat: ISO,
  },
  "opensuse-tumbleweed": {
    difficulty: "Intermediate",
    beginner: false,
    purposes: ["Everyday", "Development", "Enterprise"],
    compat: ISO,
  },
  "fedora-workstation-45": {
    difficulty: "Intermediate",
    beginner: false,
    purposes: ["Everyday", "Development", "Learning"],
    compat: ISO,
  },
  "popos-2404": {
    difficulty: "Beginner",
    beginner: true,
    purposes: ["Everyday", "Development", "Learning", "Gaming"],
    compat: ISO,
  },
  cachyos: {
    difficulty: "Advanced",
    beginner: false,
    purposes: ["Gaming", "Development", "Everyday"],
    compat: ISO,
  },
  bazzite: {
    difficulty: "Beginner",
    beginner: true,
    purposes: ["Gaming", "Everyday", "Learning"],
    compat: ISO,
  },
  kali: {
    difficulty: "Advanced",
    beginner: false,
    purposes: ["Security", "Learning", "Development"],
    compat: ISO,
  },
  "zorin-18": {
    difficulty: "Beginner",
    beginner: true,
    purposes: ["Everyday", "Learning", "Development", "Gaming"],
    compat: ISO,
  },
};

const DEFAULT_META: DistroMeta = {
  difficulty: "Intermediate",
  beginner: false,
  purposes: ["Custom"],
  compat: {
    agent: "partial",
    sharedFolders: "partial",
    clipboard: "partial",
    autoResize: "partial",
    snapshots: "yes",
  },
};

export function metaFor(id: string): DistroMeta {
  return DISTRO_META[id] ?? DEFAULT_META;
}

export const COMPAT_LABELS: { key: keyof DistroCompat; label: string; short: string }[] = [
  { key: "agent", label: "Guest agent", short: "Agent" },
  { key: "sharedFolders", label: "Shared folders", short: "Files" },
  { key: "clipboard", label: "Clipboard bridge", short: "Clipboard" },
  { key: "autoResize", label: "Auto-fit display", short: "Resize" },
  { key: "snapshots", label: "Restore points", short: "Snapshots" },
];

export function compatNote(state: Compat, key: keyof DistroCompat): string {
  if (state === "yes") return "Supported in AnyOS";
  if (state === "no") return "Not supported for this image";
  if (key === "autoResize") return "Works after a desktop with XRandR is installed";
  return "Available after the normal Linux installation and SSH setup";
}

export const DIFFICULTY_ORDER: Record<Difficulty, number> = {
  Beginner: 0,
  Intermediate: 1,
  Advanced: 2,
};

export const PURPOSES = [
  "Everyday",
  "Development",
  "Servers",
  "Learning",
  "Lightweight",
  "Enterprise",
  "Gaming",
  "Security",
  "Custom",
];
