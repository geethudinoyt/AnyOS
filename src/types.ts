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
  /** "uefi" when the image only boots with UEFI firmware (OVMF). */
  firmware?: string;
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
  builder?: boolean;
  iso_path: string | null;
  cloud_image: string | null;
  seed_path: string | null;
  vnc_display: number;
  ssh_port: number;
  monitor_port: number;
  running: boolean;
  /** The emulator process exited without a normal stop. */
  crashed?: boolean;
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
  safe_mode?: boolean;
  perf_mode?: string;
  suspend_reason?: string | null;
  firmware?: string;
  mac_address?: string;
  network_model?: string;
  usb_enabled?: boolean;
  offline?: boolean;
  ephemeral?: boolean;
  sync_paused?: boolean;
  sync_interval_secs?: number;
  sync_excludes?: string[];
  share_mode?: string;
  tutorial?: boolean;
}

export interface GuestEntry {
  name: string;
  path: string;
  is_dir: boolean;
  is_link: boolean;
  size: number;
  mtime: number;
}

export interface GuestListing {
  path: string;
  parent: string | null;
  entries: GuestEntry[];
  truncated: boolean;
}

export interface GuestFilePreview {
  path: string;
  size: number;
  binary: boolean;
  truncated: boolean;
  text: string | null;
  message: string | null;
}

export interface SyncEvent {
  time: string;
  sent: number;
  received: number;
  deleted: number;
  conflicts: number;
  bytes_sent: number;
  bytes_received: number;
  errors: number;
  duration_ms: number;
}

export interface ShareFile {
  rel: string;
  size: number;
}

export interface TransferResult {
  copied: number;
  bytes: number;
  target_subdir: string;
  message: string;
}

export interface ClipboardItem {
  text: string;
  age_secs: number;
}

export interface ShareHealth {
  ok: boolean;
  share_dir: string;
  share_exists: boolean;
  writable: boolean;
  running: boolean;
  ssh_ok: boolean;
  agent_ok: boolean;
  guest_share_ok: boolean;
  sync_paused: boolean;
  files: number;
  bytes: number;
  last_sync: string | null;
  issues: string[];
  summary: string;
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
  /** Recommended Workbench pack ids for this role. */
  packs: string[];
  wallpaper_applied: boolean;
  message: string;
}

export interface RolePresetInfo {
  id: string;
  name: string;
  tagline: string;
  files: string[];
  packs: string[];
  pack_names: string[];
}

export interface TrashEntry {
  id: string;
  rel: string;
  saved_at: string;
  kind: "delete" | "edit" | string;
  source: "windows" | "linux" | string;
  size: number;
}

export interface ConflictEntry {
  id: string;
  original_rel: string;
  conflict_rel: string;
  created_at: string;
  original_size: number;
  conflict_size: number;
}

export interface ConflictPair {
  entry: ConflictEntry;
  original_binary: boolean;
  conflict_binary: boolean;
  original_text: string | null;
  conflict_text: string | null;
  original_mtime: number;
  conflict_mtime: number;
}

export interface MachineOpResult {
  id: string;
  name: string;
  message: string;
  bytes?: number;
}

export interface VmPreset {
  schema: number;
  kind: string;
  name: string;
  description: string;
  distro_id: string;
  distro_name: string;
  source_kind: string;
  memory_mb: number;
  cpus: number;
  disk_gb: number;
  firmware?: string;
  network_model?: string;
  usb_enabled?: boolean;
  perf_mode?: string;
  role?: string | null;
  port_forwards?: PortForward[];
}

export interface ProjectTemplateInfo {
  id: string;
  name: string;
  description: string;
  run_hint: string;
  files: string[];
}

export interface ProjectCreateResult {
  path: string;
  folder: string;
  files: string[];
  message: string;
}

export interface SetupRecipe {
  schema: number;
  kind: string;
  name: string;
  description?: string;
  created_at?: string;
  packs: string[];
  apps: string[];
  role?: string | null;
  source?: string;
}

export interface RecipeNamedItem {
  id: string;
  name: string;
}

export interface RecipePreview {
  recipe: SetupRecipe;
  pack_items: RecipeNamedItem[];
  app_items: RecipeNamedItem[];
  unknown_packs: string[];
  unknown_apps: string[];
  role_name: string | null;
  summary: string;
  source_url?: string;
}

export interface RecipeEvent {
  stage: string;
  line: string;
  done: boolean;
  ok: boolean;
}

export interface AutomationInfo {
  enabled: boolean;
  running: boolean;
  port: number;
  url: string;
  token: string;
  endpoints: string[];
  note: string;
}

export interface AutomationCall {
  time: string;
  method: string;
  path: string;
  status: number;
  note: string;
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
  setup_mode: "pending" | "engine" | "workbench" | "distro";
  selected_distro_id: string | null;
  selected_distro_name: string | null;
  engine_installed: boolean;
  workbench_installed: boolean;
}

export interface SetupChoice {
  mode: "engine" | "workbench" | "distro";
  distro_id: string;
  distro_name: string;
  created_at: string;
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

export interface ImageEntry {
  filename: string;
  size_bytes: number;
  catalog_id: string | null;
  catalog_name: string | null;
  catalog_version: string | null;
  expected: string | null;
  used_by: string[];
}

export interface ImageLibrary {
  cache_dir: string;
  entries: ImageEntry[];
  total_bytes: number;
  free_bytes: number;
}

export interface ImageCheck {
  filename: string;
  size_bytes: number;
  ok: boolean;
  algorithm: string;
  actual: string;
  expected: string | null;
  message: string;
}

export interface ImageOpResult {
  message: string;
  freed_bytes: number;
}

export interface DownloadPreflight {
  size_bytes: number;
  free_bytes: number;
  required_bytes: number;
  enough: boolean;
  simulated: boolean;
  message: string;
}

export interface RollbackInfo {
  available: boolean;
  engine_available: boolean;
  engine_version: string | null;
  workbench_available: boolean;
  workbench_version: string | null;
  previous_content_version: string | null;
  current_content_version: string;
}

export interface RollbackResult {
  rolled_back: string[];
  content_version: string | null;
  message: string;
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

export interface CrashReport {
  vm_id: string;
  name: string;
  distro_name: string;
  crashed: boolean;
  disk_present: boolean;
  emulator_pid: number;
  start_log_path: string;
  console_log_path: string;
  start_log_tail: string;
  console_log_tail: string;
  summary: string;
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
  exec?: string;
}

export interface UpdateSigningInfo {
  key_id: string;
  comment: string;
  algorithm: string;
  public_key: string;
}

export interface ShareDemoResult {
  filename: string;
  host_path: string;
  guest_path: string;
  message: string;
}

export interface AppInstallPreview {
  known: boolean;
  download_mb: number;
  disk_mb: number;
  already_installed: boolean;
  missing: string[];
  note: string | null;
}

export interface AppCatalogCheck {
  ok: boolean;
  checked_apps: number;
  checked_packages: number;
  missing: string[];
  note: string;
}

export interface UpdateHistoryEntry {
  version: string;
  date: string;
  kind: "app" | "content" | string;
  channel: string;
  signed: boolean;
  notes: string;
}

export interface CachedImage {
  filename: string;
  size_bytes: number;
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
  auto_suspend_idle: boolean;
  idle_suspend_minutes: number;
  keep_running_while_away: boolean;
  pause_on_battery: boolean;
  host_load_guard: boolean;
  quiet_mode: boolean;
  preload_workbench: boolean;
  restore_points_keep: number;
  clipboard_clear_minutes: number;
  automation_enabled: boolean;
  snapshot_schedule_minutes: number;
  backup_schedule_minutes: number;
  backup_keep: number;
  screenshots_auto_export: boolean;
}

export interface MaintenanceStatus {
  snapshot_every_minutes: number;
  backup_every_minutes: number;
  backup_keep: number;
  last_snapshot_at: string | null;
  last_snapshot_note: string;
  last_backup_at: string | null;
  last_backup_note: string;
  last_backup_path: string;
  backup_dir: string;
  scheduled_backup_count: number;
  scheduled_backup_bytes: number;
}

export interface BackupOutcome {
  path: string;
  bytes: number;
  files: number;
  machines: number;
  message: string;
}

export interface EditorInfo {
  id: string;
  name: string;
  installed: boolean;
  cli_path: string | null;
  app_path: string | null;
  supports_extension: boolean;
}

export interface RemoteSshHost {
  vm_id: string;
  name: string;
  alias: string;
  port: number;
  user: string;
}

export interface RemoteSshInfo {
  config_path: string;
  exists: boolean;
  hosts: RemoteSshHost[];
  block: string;
}

export interface PlanStep {
  kind: string;
  label: string;
  detail: string;
  target?: string | null;
  params: Record<string, unknown>;
}

export interface ActionPlan {
  request: string;
  summary: string;
  steps: PlanStep[];
  executable: boolean;
  warnings: string[];
  privacy_note: string;
}

export interface PlanResult {
  ok: boolean;
  messages: string[];
  machine_id: string | null;
  machine_name: string | null;
}

export interface PowerStatus {
  on_ac: boolean;
  has_battery: boolean;
  percent: number | null;
  charging: boolean;
  saver: boolean;
  source: "ac" | "battery" | "unknown" | string;
}

export interface AppGuidance {
  id: string;
  name: string;
  blurb: string;
  verdict: "great" | "good" | "limited" | "not-recommended" | string;
  verdict_label: string;
  where_to_run: string;
  detail: string;
  steps: string[];
}

export interface GpuGuidance {
  gpu_detected: boolean;
  gpu_name: string | null;
  vram_mb: number | null;
  cuda_version: string | null;
  host_cpus: number;
  host_memory_mb: number;
  apps: AppGuidance[];
}

export interface GuestAudio {
  available: boolean;
  volume: number;
  muted: boolean;
  message: string | null;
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
  firmware?: string | null;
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

export interface HostMetrics {
  cpu_percent: number;
  host_cpus: number;
  host_mem_total_mb: number;
  host_mem_avail_mb: number;
  qemu_cpu_percent: number;
  qemu_rss_mb: number;
}

export interface GuestMetrics {
  cpu_percent: number;
  load1: number;
  cpus: number;
  mem_total: number;
  mem_avail: number;
  swap_total: number;
  swap_free: number;
  disk_total: number;
  disk_free: number;
  net_rx_bytes: number;
  net_tx_bytes: number;
  uptime: number;
}

export interface VmMetrics {
  vm_id: string;
  running: boolean;
  sampled_at: string;
  host: HostMetrics;
  guest: GuestMetrics | null;
}

export interface GuestProcess {
  pid: number;
  cpu_percent: number;
  mem_percent: number;
  rss_kb: number;
  elapsed_secs: number;
  command: string;
  args: string;
}

export interface VmStorage {
  id: string;
  name: string;
  running: boolean;
  source_kind: string;
  disk_gb: number;
  virtual_bytes: number;
  actual_bytes: number;
  file_bytes: number;
  backing_file: string | null;
  backing_ok: boolean;
  share_bytes: number;
}

export interface ImageStorage {
  name: string;
  path: string;
  bytes: number;
  virtual_bytes: number;
  current: boolean;
  referenced: boolean;
  referenced_by: string[];
}

export interface CacheStorage {
  id: string;
  label: string;
  detail: string;
  path: string;
  bytes: number;
}

export interface StorageDashboard {
  data_dir: string;
  host_free_bytes: number;
  host_total_bytes: number;
  total_used_bytes: number;
  machines: VmStorage[];
  images: ImageStorage[];
  caches: CacheStorage[];
  backups_bytes: number;
  generated_at: string;
}

export interface DiskCheck {
  vm_id: string;
  name: string;
  running: boolean;
  checked_at: string;
  status: "ok" | "info" | "warning" | "error";
  summary: string;
  virtual_bytes: number;
  actual_bytes: number;
  file_bytes: number;
  backing_file: string | null;
  backing_ok: boolean;
  errors: number;
  leaks: number;
  corruptions: number;
  issues: string[];
  can_repair: boolean;
  repaired: boolean;
}

export interface BenchmarkResult {
  vm_id: string;
  name: string;
  ran_at: string;
  cpu_single_ops: number;
  cpu_multi_ops: number;
  cpu_workers: number;
  disk_write_mb_s: number;
  disk_read_mb_s: number;
  cpu_single_points: number;
  cpu_multi_points: number;
  write_points: number;
  read_points: number;
  total_score: number;
  rating: string;
  recommendations: string[];
  notes: string[];
}

export interface VmHealth {
  vm_id: string;
  name: string;
  status: "ok" | "warning" | "error" | "stopped";
  label: string;
  reasons: string[];
  safe_mode: boolean;
}

export interface SlowFinding {
  area: string;
  severity: "error" | "warning" | "info" | "good";
  title: string;
  detail: string;
  action: string | null;
}

export interface SlowReport {
  vm_id: string;
  name: string;
  running: boolean;
  verdict: string;
  summary: string;
  findings: SlowFinding[];
  sampled_at: string;
}

export interface SelfTestStep {
  id: string;
  title: string;
  status: "pass" | "warn" | "fail" | "skip";
  detail: string;
  ms: number;
}

export interface SelfTestReport {
  ran_at: string;
  vm_id: string | null;
  vm_name: string | null;
  overall: "pass" | "attention" | "failed";
  summary: string;
  passed: number;
  warned: number;
  failed: number;
  skipped: number;
  steps: SelfTestStep[];
}
