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
  sha512?: string;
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
  guest_user?: string;
  share_dir?: string;
  ws_port: number | null;
  use_gl?: boolean;
  port_forwards: PortForward[];
  auto_tuned: boolean;
  disk_grow_pending: boolean;
  welcome_done?: boolean;
  role?: string | null;
  gpu_mode?: string;
  gpu_fallback?: boolean;
  gpu_note?: string | null;
}

export interface FitResult {
  applied: boolean;
  supported: boolean;
  width: number;
  height: number;
  message: string;
}

export interface RoleResult {
  role: string;
  name: string;
  share_dir: string;
  created: string[];
  message: string;
}

export interface PortForward {
  guest_port: number;
  host_port: number;
  protocol: string;
}

export interface VncBridge {
  port: number;
  token: string;
}

export interface BootstrapComponent {
  id: string;
  name: string;
  description: string;
  version: string;
  kind: string;
  installed: boolean;
  required: boolean;
  size_bytes: number;
  extract_bytes: number;
}

export interface BootstrapStatus {
  ready: boolean;
  version: string;
  manifest_version: string;
  components: BootstrapComponent[];
  total_download_bytes: number;
  total_required_bytes: number;
  disk_free_bytes: number;
  data_dir: string;
  message: string | null;
}

export interface ComponentUpdate {
  id: string;
  name: string;
  current_version: string;
  new_version: string;
  size_bytes: number;
  action: "install" | "update";
}

export interface UpdateCheck {
  available: boolean;
  current_version: string;
  remote_version: string;
  components: ComponentUpdate[];
  total_download_bytes: number;
}

export interface DoctorCheck {
  id: string;
  title: string;
  status: "ok" | "warning" | "error";
  detail: string;
  repairable: boolean;
}

export interface DoctorReport {
  ran_at: string;
  score: number;
  healthy: boolean;
  repairable: boolean;
  checks: DoctorCheck[];
}

export interface SetupEvent {
  phase:
    | "checking"
    | "downloading"
    | "verifying"
    | "installing"
    | "installed"
    | "waiting"
    | "updated"
    | "ready"
    | "error";
  component: string | null;
  title: string;
  message: string;
  downloaded: number;
  total: number;
  overall_downloaded: number;
  overall_total: number;
  speed_bps: number;
  vm_id: string | null;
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

export interface BootEvent {
  filename: string;
  downloaded: number;
  total: number;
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

export interface RecommendedResources {
  memory_mb: number;
  cpus: number;
  disk_gb: number;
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

export interface PackVariant {
  id: string;
  name: string;
  blurb: string;
  packages: string[];
  download_mb: number;
  disk_mb: number;
}

export interface Pack {
  id: string;
  name: string;
  blurb: string;
  category: string;
  packages: string[];
  download_mb: number;
  disk_mb: number;
  variants: PackVariant[];
}

export interface PackEvent {
  line: string;
  done: boolean;
  ok: boolean;
}

export interface RestorePoint {
  exists: boolean;
  when: string | null;
  running: boolean;
}

export interface RestorePointInfo {
  tag: string;
  label: string;
  when: string | null;
}

export interface BackupInfo {
  id: string;
  source_vm_id: string;
  name: string;
  created_at: string;
  distro_id: string;
  distro_name: string;
  source_kind: string;
  guest_user: string;
  guest_password: string;
  memory_mb: number;
  cpus: number;
  disk_gb: number;
  profile: string | null;
  had_seed: boolean;
  size_bytes: number;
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
  auto_fit_resolution: boolean;
  update_channel: string;
  update_check_on_start: boolean;
  update_notify: boolean;
  update_download_install: boolean;
  defaults_version: number;
  auto_extend_storage: boolean;
}

export interface StorageReport {
  vm_id: string;
  vm_name: string;
  running: boolean;
  disk_gb: number;
  total_mb: number;
  free_mb: number;
  used_mb: number;
  host_free_mb: number;
  low: boolean;
  critical: boolean;
  task_label: string | null;
  task_disk_mb: number | null;
  extra_gb: number;
  new_disk_gb: number;
  host_free_needed_mb: number;
  host_can_extend: boolean;
}

export interface StorageExtendResult {
  vm_id: string;
  vm_name: string;
  extra_gb: number;
  old_disk_gb: number;
  new_disk_gb: number;
  applied_live: boolean;
  requires_restart: boolean;
  guest_free_mb: number | null;
  guest_total_mb: number | null;
  message: string;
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

export interface GpuStatus {
  detected: boolean;
  name: string | null;
  memory_mb: number | null;
  free_mb: number | null;
  driver_version: string | null;
  cuda_version: string | null;
  runtime_installed: boolean;
  runtime_python: string | null;
  runtime_size_bytes: number;
  cuda_dir: string;
}

export interface GpuEvent {
  line: string;
  done: boolean;
  ok: boolean;
}

export interface GpuRunResult {
  ok: boolean;
  output: string;
}

export interface GpuScript {
  vm_id: string;
  vm_name: string;
  rel: string;
  size_bytes: number;
}

export interface AppUpdateInfo {
  available: boolean;
  current_version: string;
  version: string | null;
  notes: string | null;
  date: string | null;
  channel: string;
  used_channel: string;
  note: string | null;
}

export interface AppUpdateEvent {
  stage: string;
  downloaded: number;
  total: number | null;
  message: string | null;
}

export interface AuditEntry {
  time: string;
  event: string;
  detail: string;
}

export interface GuestPort {
  port: number;
  process: string;
  addresses: string;
}

export interface HomeBackupInfo {
  path: string;
  filename: string;
  size_bytes: number;
  message: string;
}

export interface CompactResult {
  before_bytes: number;
  after_bytes: number;
  reclaimed_bytes: number;
  message: string;
}

export interface CleanupItem {
  id: string;
  kind: string;
  label: string;
  detail: string;
  path: string;
  bytes: number;
}

export interface CleanupReport {
  items: CleanupItem[];
  total_bytes: number;
  data_dir: string;
}

export interface CleanupResult {
  deleted: number;
  freed_bytes: number;
  errors: string[];
}

export interface DiagnosticsBundle {
  path: string;
  size_bytes: number;
  included: string[];
  summary: string;
  report_markdown: string;
  issue_url: string;
}

export interface ConfigImportResult {
  settings_applied: boolean;
  machines_updated: string[];
  machines_skipped: string[];
  unmatched_machines: string[];
  message: string;
}

export interface PrivacyFile {
  path: string;
  what: string;
  exists: boolean;
  bytes: number;
}

export interface PrivacyReport {
  telemetry: boolean;
  network_destinations: string[];
  local_files: PrivacyFile[];
  notes: string[];
}

export interface Milestone {
  id: string;
  label: string;
  description: string;
  achieved: boolean;
}
