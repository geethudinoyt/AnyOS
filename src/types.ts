export interface Distro {
  id: string;
  name: string;
  version: string;
  family: string;
  category: string;
  kind: string;
  desktop: string;
  accent: string;
  description: string;
  homepage: string;
  url: string;
  filename: string;
  sha256: string;
  size_mb: number;
  memory_mb: number;
  disk_gb: number;
  featured: boolean;
  verified: boolean;
}

export interface Vm {
  id: string;
  name: string;
  distro_id: string;
  distro_name: string;
  memory_mb: number;
  cpus: number;
  disk_gb: number;
  created_at: string;
  source_kind: string;
  iso_path: string | null;
  cloud_image: string | null;
  seed_path: string | null;
  vnc_display: number;
  ssh_port: number;
  monitor_port: number;
  running: boolean;
  suspended: boolean;
  profile: string | null;
  profile_done: boolean;
  agent_port: number;
  guest_password: string;
  ws_port: number | null;
  use_gl?: boolean;
}

export interface QemuStatus {
  found: boolean;
  path: string | null;
  version: string | null;
  whpx: boolean;
  accelerators: string[];
  qemu_img: string | null;
  source: string | null;
}

export interface AgentHealth {
  hostname: string;
  os: string;
  kernel: string;
  uptime: number;
  load1: number;
  cpus: number;
  mem_total: number;
  mem_avail: number;
  disk_total: number;
  disk_free: number;
}

export interface HostCapacity {
  cpus: number;
  memory_mb: number;
  disk_free_mb: number;
}

export interface AppEntry {
  id: string;
  name: string;
  category: string;
  description: string;
  packages: string[];
  website?: string;
}

export interface AppEvent {
  line: string;
  done: boolean;
  ok: boolean;
}

export interface RestorePoint {
  exists: boolean;
  when: string | null;
  running: boolean;
}

export interface ResetReport {
  machines: number;
  custom_distros: number;
  images: number;
}

export interface AgentNotices {
  reboot_required: boolean;
  updates: number;
  failed_units: number;
}

export interface DistroProfile {
  id: string;
  name: string;
  blurb: string;
  packages: string[];
}

export interface Settings {
  guest_user: string;
  guest_password: string;
  default_memory_mb: number;
  default_cpus: number;
  default_disk_gb: number;
  share_root: string;
  fullscreen_on_open: boolean;
  use_gl_presenter: boolean;
}

export interface CreateVmRequest {
  name: string;
  distro_id: string;
  distro_name: string;
  memory_mb: number;
  cpus: number;
  disk_gb: number;
  source_kind: string;
  iso_path: string | null;
  cloud_image: string | null;
  profile: string | null;
}
