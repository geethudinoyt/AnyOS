import { Channel, invoke } from "@tauri-apps/api/core";
import type {
  AgentHealth,
  AgentNotices,
  AppUpdateEvent,
  AppUpdateInfo,
  AuditEntry,
  BackupInfo,
  BenchmarkResult,
  CleanupReport,
  CleanupResult,
  ClipboardItem,
  CompactResult,
  ConfigImportResult,
  ActionPlan,
  AutomationCall,
  AutomationInfo,
  BackupOutcome,
  EditorInfo,
  MaintenanceStatus,
  PlanResult,
  RemoteSshInfo,
  ConflictEntry,
  ConflictPair,
  GuestFilePreview,
  GuestListing,
  MachineOpResult,
  ProjectCreateResult,
  ProjectTemplateInfo,
  RecipeEvent,
  RecipePreview,
  RolePresetInfo,
  SetupRecipe,
  TrashEntry,
  VmPreset,
  CrashReport,
  ShareFile,
  ShareHealth,
  SyncEvent,
  TransferResult,
  DiagnosticsBundle,
  DiskCheck,
  DoctorCheck,
  GpuGuidance,
  GuestAudio,
  GuestMetrics,
  GuestPort,
  GuestProcess,
  HomeBackupInfo,
  Milestone,
  PowerStatus,
  PrivacyReport,
  SelfTestReport,
  SlowReport,
  StorageDashboard,
  VmHealth,
  VmMetrics,
  BootstrapStatus,
  CreateVmRequest,
  DoctorReport,
  Distro,
  DistroProfile,
  DownloadPreflight,
  ImageCheck,
  ImageLibrary,
  ImageOpResult,
  FitResult,
  GpuEvent,
  GpuRunResult,
  GpuScript,
  GpuStatus,
  HostCapacity,
  QemuStatus,
  AppEntry,
  AppEvent,
  Pack,
  PackEvent,
  RecommendedResources,
  ResetReport,
  RestorePoint,
  RestorePointInfo,
  RoleResult,
  RollbackInfo,
  RollbackResult,
  StorageExtendResult,
  StorageReport,
  Settings,
  SetupChoice,
  UpdateCheck,
  UpdateSigningInfo,
  UpdateHistoryEntry,
  CachedImage,
  ShareDemoResult,
  AppInstallPreview,
  AppCatalogCheck,
  Vm,
  VncBridge,
} from "../types";

export const api = {
  qemuStatus: () => invoke<QemuStatus>("qemu_status"),
  bootstrapStatus: () => invoke<BootstrapStatus>("bootstrap_status"),
  bootstrapRun: () => invoke<void>("bootstrap_run"),
  bootstrapPrepareEngine: () => invoke<void>("bootstrap_prepare_engine"),
  setupChoice: () => invoke<SetupChoice | null>("setup_choice"),
  saveSetupChoice: (mode: "workbench" | "distro", distroId: string, distroName: string) =>
    invoke<SetupChoice>("save_setup_choice", { mode, distroId, distroName }),
  bootstrapCheckUpdates: () => invoke<UpdateCheck>("bootstrap_check_updates"),
  bootstrapInstallUpdate: () => invoke<UpdateCheck>("bootstrap_install_update"),
  bootstrapRollbackInfo: () => invoke<RollbackInfo>("bootstrap_rollback_info"),
  bootstrapRollbackContent: () => invoke<RollbackResult>("bootstrap_rollback_content"),
  checkAppUpdate: (channel?: string) =>
    invoke<AppUpdateInfo>("check_app_update", { channel: channel ?? null }),
  installAppUpdate: (channel: string | undefined, onEvent: Channel<AppUpdateEvent>) =>
    invoke<void>("install_app_update", { channel: channel ?? null, onEvent }),
  updateSigningInfo: () => invoke<UpdateSigningInfo>("update_signing_info"),
  updateHistory: () => invoke<UpdateHistoryEntry[]>("update_history"),
  doctorCheck: () => invoke<DoctorReport>("doctor_check"),
  doctorRepair: () => invoke<DoctorReport>("doctor_repair"),
  doctorCheckOne: (id: string) => invoke<DoctorCheck>("doctor_check_one", { id }),
  doctorFix: (id: string) => invoke<DoctorCheck>("doctor_fix", { id }),
  vmMetrics: (id: string) => invoke<VmMetrics>("vm_metrics", { id }),
  listGuestProcesses: (id: string) => invoke<GuestProcess[]>("list_guest_processes", { id }),
  killGuestProcess: (id: string, pid: number) =>
    invoke<string>("kill_guest_process", { id, pid }),
  storageDashboard: () => invoke<StorageDashboard>("storage_dashboard"),
  diskCheck: (id: string) => invoke<DiskCheck>("disk_check", { id }),
  repairDisk: (id: string) => invoke<DiskCheck>("repair_disk", { id }),
  vmBenchmark: (id: string) => invoke<BenchmarkResult>("vm_benchmark", { id }),
  listVmHealth: () => invoke<VmHealth[]>("list_vm_health"),
  whyIsItSlow: (id: string) => invoke<SlowReport>("why_is_it_slow", { id }),
  runSelfTest: (id: string | null) => invoke<SelfTestReport>("run_self_test", { id }),
  repairComponent: (component: string, vmId: string | null, vmName: string | null) =>
    invoke<string>("repair_component", { component, vmId, vmName }),
  openTarget: (target: string) => invoke<void>("open_target", { target }),
  clipboardReadText: () => invoke<string>("clipboard_read_text"),
  clipboardWriteText: (text: string) => invoke<void>("clipboard_write_text", { text }),
  clipboardHistory: () => invoke<ClipboardItem[]>("clipboard_history"),
  clipboardClearHistory: () => invoke<void>("clipboard_clear_history"),
  guestListDir: (id: string, path?: string | null) =>
    invoke<GuestListing>("guest_list_dir", { id, path: path ?? null }),
  guestReadFile: (id: string, path: string) =>
    invoke<GuestFilePreview>("guest_read_file", { id, path }),
  guestMkdir: (id: string, path: string) => invoke<void>("guest_mkdir", { id, path }),
  guestRename: (id: string, from: string, to: string) =>
    invoke<void>("guest_rename", { id, from, to }),
  guestDelete: (id: string, path: string) => invoke<void>("guest_delete", { id, path }),
  guestUploadFile: (id: string, localPath: string, guestDir: string) =>
    invoke<string>("guest_upload_file", { id, localPath, guestDir }),
  guestDownloadFile: (id: string, guestPath: string, localPath: string) =>
    invoke<number>("guest_download_file", { id, guestPath, localPath }),
  listShareFiles: (id: string) => invoke<ShareFile[]>("list_share_files", { id }),
  transferShareFiles: (fromId: string, toId: string, rels: string[]) =>
    invoke<TransferResult>("transfer_share_files", { fromId, toId, rels }),
  shareHealth: (id: string) => invoke<ShareHealth>("share_health", { id }),
  repairShareFolder: (id: string) => invoke<string>("repair_share_folder", { id }),
  syncActivity: (id: string, limit?: number) =>
    invoke<SyncEvent[]>("sync_activity", { id, limit: limit ?? null }),
  syncNow: (id: string) => invoke<void>("sync_now", { id }),
  setSyncControls: (
    id: string,
    paused?: boolean | null,
    intervalSecs?: number | null,
    excludes?: string[] | null,
  ) =>
    invoke<Vm>("set_sync_controls", {
      id,
      paused: paused ?? null,
      intervalSecs: intervalSecs ?? null,
      excludes: excludes ?? null,
    }),
  setVmOffline: (id: string, offline: boolean) =>
    invoke<Vm>("set_vm_offline", { id, offline }),
  setVmEphemeral: (id: string, ephemeral: boolean) =>
    invoke<Vm>("set_vm_ephemeral", { id, ephemeral }),
  resetVmNow: (id: string) => invoke<string>("reset_vm_now", { id }),
  restorePoint: (id: string) => invoke<RestorePoint>("restore_point", { id }),
  saveRestorePoint: (id: string) => invoke<RestorePoint>("save_restore_point", { id }),
  goBack: (id: string) => invoke<RestorePoint>("go_back", { id }),
  listRestorePoints: (id: string) => invoke<RestorePointInfo[]>("list_restore_points", { id }),
  createRestorePoint: (id: string, label?: string) =>
    invoke<RestorePointInfo[]>("create_restore_point", { id, label: label || null }),
  restoreToPoint: (id: string, tag: string) =>
    invoke<RestorePointInfo[]>("restore_to_point", { id, tag }),
  deleteRestorePoint: (id: string, tag: string) =>
    invoke<RestorePointInfo[]>("delete_restore_point", { id, tag }),
  listBackups: () => invoke<BackupInfo[]>("list_vm_backups"),
  createBackup: (id: string) => invoke<BackupInfo>("create_vm_backup", { id }),
  restoreBackup: (backupId: string) => invoke<string>("restore_vm_backup", { backupId }),
  deleteBackup: (backupId: string) => invoke<void>("delete_vm_backup", { backupId }),
  backupsFolder: () => invoke<string>("backups_folder"),
  resetAll: (machines: boolean) => invoke<ResetReport>("reset_all", { machines }),
  listApps: () => invoke<AppEntry[]>("list_apps"),
  listInstalledApps: (id: string) => invoke<string[]>("list_installed_apps", { id }),
  installApp: (id: string, appId: string, onEvent: Channel<AppEvent>) =>
    invoke<void>("install_app", { id, appId, onEvent }),
  updateApp: (id: string, appId: string, onEvent: Channel<AppEvent>) =>
    invoke<void>("update_app", { id, appId, onEvent }),
  uninstallApp: (id: string, appId: string, onEvent: Channel<AppEvent>) =>
    invoke<void>("uninstall_app", { id, appId, onEvent }),
  flatpakStatus: (id: string) => invoke<boolean>("flatpak_status", { id }),
  setupFlatpak: (id: string, onEvent: Channel<AppEvent>) =>
    invoke<void>("setup_flatpak", { id, onEvent }),
  launchApp: (id: string, appId: string) => invoke<string>("launch_app", { id, appId }),
  previewAppInstall: (id: string, appId: string) =>
    invoke<AppInstallPreview>("preview_app_install", { id, appId }),
  checkAppCatalog: (id: string) => invoke<AppCatalogCheck>("check_app_catalog", { id }),
  listPacks: () => invoke<Pack[]>("list_packs"),
  listInstalledPacks: (id: string) => invoke<string[]>("list_installed_packs", { id }),
  installPack: (
    id: string,
    packId: string,
    variantId: string | null,
    onEvent: Channel<PackEvent>,
  ) => invoke<void>("install_pack", { id, packId, variantId, onEvent }),
  updatePack: (id: string, packId: string, onEvent: Channel<PackEvent>) =>
    invoke<void>("update_pack", { id, packId, onEvent }),
  uninstallPack: (id: string, packId: string, deepClean: boolean, onEvent: Channel<PackEvent>) =>
    invoke<void>("uninstall_pack", { id, packId, deepClean, onEvent }),
  hostCapacity: () => invoke<HostCapacity>("host_capacity"),
  recommendedResources: () => invoke<RecommendedResources>("recommended_resources"),
  perfPreset: (mode: string) => invoke<RecommendedResources>("perf_preset", { mode }),
  powerStatus: () => invoke<PowerStatus>("power_status"),
  guestAudioStatus: (id: string) => invoke<GuestAudio>("guest_audio_status", { id }),
  setGuestAudio: (id: string, volume: number | null, muted: boolean | null) =>
    invoke<GuestAudio>("set_guest_audio", { id, volume, muted }),
  gpuAppGuidance: () => invoke<GpuGuidance>("gpu_app_guidance"),
  catalog: () => invoke<Distro[]>("get_catalog"),
  cachedImages: () => invoke<CachedImage[]>("cached_images"),
  listVms: () => invoke<Vm[]>("list_vms"),
  getVm: (id: string) => invoke<Vm>("get_vm", { id }),
  vmStatus: (id: string) => invoke<Vm>("vm_status", { id }),
  createVm: (req: CreateVmRequest) => invoke<Vm>("create_vm", { req }),
  createWorkbenchVm: () => invoke<string>("create_workbench_vm"),
  startVm: (id: string, width?: number, height?: number, safeMode?: boolean) =>
    invoke<Vm>("start_vm", { id, width, height, safeMode: safeMode ?? null }),
  stopVm: (id: string) => invoke<void>("stop_vm", { id }),
  crashReport: (id: string) => invoke<CrashReport>("crash_report", { id }),
  dismissCrash: (id: string) => invoke<Vm>("dismiss_crash", { id }),
  deleteVm: (id: string, shred?: boolean) =>
    invoke<void>("delete_vm", { id, shred: shred ?? null }),
  vncWsPort: (id: string) => invoke<VncBridge>("vnc_ws_port", { id }),
  prepareImage: (url: string, filename: string, sha256: string, sha512: string) =>
    invoke<string>("prepare_image", { url, filename, sha256, sha512 }),
  getSettings: () => invoke<Settings>("get_settings"),
  saveSettings: (settings: Settings) => invoke<Settings>("save_settings", { settings }),
  shareRoot: () => invoke<string>("share_root"),
  vmShareDir: (id: string) => invoke<string>("vm_share_dir", { id }),
  dataDir: () => invoke<string>("data_dir"),
  provisionDesktop: (id: string) => invoke<void>("provision_desktop", { id }),
  updateVmResources: (
    id: string,
    memoryMb: number,
    cpus: number,
    diskGb: number,
    perfMode?: string,
    networkModel?: string | null,
    usbEnabled?: boolean | null,
  ) =>
    invoke<Vm>("update_vm_resources", {
      id,
      memoryMb,
      cpus,
      diskGb,
      perfMode: perfMode ?? null,
      networkModel: networkModel ?? null,
      usbEnabled: usbEnabled ?? null,
    }),
  setVmGpuMode: (id: string, mode: string) =>
    invoke<Vm>("set_vm_gpu_mode", { id, mode }),
  fitGuestDisplay: (id: string, width: number, height: number) =>
    invoke<FitResult>("fit_guest_display", { id, width, height }),
  syncShare: (id: string, direction: "pull" | "push") =>
    invoke<number>("sync_share", { id, direction }),
  shareDemoPush: (id: string) => invoke<ShareDemoResult>("share_demo_push", { id }),
  shareDemoPull: (id: string) => invoke<ShareDemoResult>("share_demo_pull", { id }),
  storageReport: (id: string) => invoke<StorageReport>("storage_report", { id }),
  extendVmStorage: (id: string, extraGb: number | null) =>
    invoke<StorageExtendResult>("extend_vm_storage", { id, extraGb }),
  snoozeStorageAlert: (vmId: string, minutes?: number) =>
    invoke<void>("snooze_storage_alert", { vmId, minutes: minutes ?? null }),
  addPortForward: (id: string, guestPort: number, hostPort: number | undefined, protocol: string) =>
    invoke<Vm>("add_port_forward", { id, guestPort, hostPort: hostPort ?? null, protocol }),
  removePortForward: (id: string, hostPort: number, protocol: string) =>
    invoke<Vm>("remove_port_forward", { id, hostPort, protocol }),
  suspendVm: (id: string) => invoke<void>("suspend_vm", { id }),
  resumeVm: (id: string) => invoke<void>("resume_vm", { id }),
  agentHealth: (id: string) => invoke<AgentHealth | null>("agent_health", { id }),
  agentNotices: (id: string) => invoke<AgentNotices | null>("agent_notices", { id }),
  agentReinstall: (id: string) => invoke<void>("agent_reinstall", { id }),
  rotateAgentToken: (id: string) => invoke<string>("rotate_agent_token", { id }),
  listAudit: (limit?: number) => invoke<AuditEntry[]>("list_audit", { limit: limit ?? null }),
  clearAudit: () => invoke<void>("clear_audit"),
  listGuestPorts: (id: string) => invoke<GuestPort[]>("list_guest_ports", { id }),
  backupHome: (id: string) => invoke<HomeBackupInfo>("backup_home", { id }),
  compactVmDisk: (id: string) => invoke<CompactResult>("compact_vm_disk", { id }),
  cleanupScan: () => invoke<CleanupReport>("cleanup_scan"),
  cleanupDelete: (ids: string[]) => invoke<CleanupResult>("cleanup_delete", { ids }),
  imageLibrary: () => invoke<ImageLibrary>("list_image_library"),
  verifyCachedImage: (filename: string) => invoke<ImageCheck>("verify_cached_image", { filename }),
  renameCachedImage: (oldName: string, newName: string) =>
    invoke<ImageOpResult>("rename_cached_image", { oldName, newName }),
  deleteCachedImage: (filename: string) =>
    invoke<ImageOpResult>("delete_cached_image", { filename }),
  downloadPreflight: (sizeBytes: number) =>
    invoke<DownloadPreflight>("download_preflight", { sizeBytes }),
  createDiagnostics: () => invoke<DiagnosticsBundle>("create_diagnostics"),
  exportConfig: (path: string) => invoke<string>("export_config", { path }),
  importConfig: (path: string) => invoke<ConfigImportResult>("import_config", { path }),
  privacyReport: () => invoke<PrivacyReport>("privacy_report"),
  learningMilestones: () => invoke<Milestone[]>("learning_milestones"),
  glAttach: (id: string, x: number, y: number, w: number, h: number) =>
    invoke<string>("gl_attach", { id, x, y, w, h }),
  glDetach: (id: string) => invoke<void>("gl_detach", { id }),
  glResize: (id: string, x: number, y: number, w: number, h: number) =>
    invoke<void>("gl_resize", { id, x, y, w, h }),
  glFit: (id: string, x: number, y: number, w: number, h: number) =>
    invoke<boolean>("gl_fit", { id, x, y, w, h }),
  gpuStatus: () => invoke<GpuStatus>("gpu_status"),
  gpuInstallRuntime: (onEvent: Channel<GpuEvent>) =>
    invoke<void>("gpu_install_runtime", { onEvent }),
  gpuTest: () => invoke<GpuRunResult>("gpu_test"),
  gpuListScripts: () => invoke<GpuScript[]>("gpu_list_scripts"),
  gpuRunScript: (vmId: string, rel: string) =>
    invoke<GpuRunResult>("gpu_run_script", { vmId, rel }),
  gpuAddExample: () => invoke<GpuScript[]>("gpu_add_example"),
  applyRolePreset: (id: string, role: string) =>
    invoke<RoleResult>("apply_role_preset", { id, role }),
  listRolePresets: () => invoke<RolePresetInfo[]>("list_role_presets"),
  createTutorialVm: () => invoke<Vm>("create_tutorial_vm"),
  setSharePermissions: (id: string, mode: string) =>
    invoke<Vm>("set_share_permissions", { id, mode }),
  maintenanceStatus: () => invoke<MaintenanceStatus>("maintenance_status"),
  runScheduledSnapshotNow: () => invoke<string>("run_scheduled_snapshot_now"),
  runScheduledBackupNow: () => invoke<BackupOutcome>("run_scheduled_backup_now"),
  exportScreenshotsNow: (vmId: string) =>
    invoke<string>("export_screenshots_now", { vmId }),
  screenshotsFolder: () => invoke<string>("screenshots_folder"),
  editorStatus: () => invoke<EditorInfo[]>("editor_status"),
  remoteSshInfo: () => invoke<RemoteSshInfo>("remote_ssh_info"),
  writeRemoteSshConfig: () => invoke<RemoteSshInfo>("write_remote_ssh_config"),
  installEditorRemoteExtension: (editorId: string) =>
    invoke<string>("install_editor_remote_extension", { editorId }),
  openInEditor: (vmId: string, editorId: string, target?: string | null) =>
    invoke<string>("open_in_editor", { vmId, editorId, target: target ?? null }),
  planRequest: (text: string) => invoke<ActionPlan>("plan_request", { text }),
  executeActionPlan: (plan: ActionPlan) => invoke<PlanResult>("execute_action_plan", { plan }),
  skipWelcome: (id: string) => invoke<void>("skip_welcome", { id }),
  profiles: () => invoke<DistroProfile[]>("get_profiles"),
  addCustomDistro: (distro: Distro) =>
    invoke<Distro>("add_custom_distro", { distro }),
  removeCustomDistro: (id: string) =>
    invoke<void>("remove_custom_distro", { id }),
  renameVm: (id: string, name: string) =>
    invoke<MachineOpResult>("rename_vm", { id, name }),
  cloneVm: (id: string, name: string) =>
    invoke<MachineOpResult>("clone_vm", { id, name }),
  exportVmArchive: (id: string, destPath: string) =>
    invoke<MachineOpResult>("export_vm_archive", { id, destPath }),
  importVmArchive: (srcPath: string, name?: string | null) =>
    invoke<MachineOpResult>("import_vm_archive", { srcPath, name: name ?? null }),
  exportVmOva: (id: string, destPath: string) =>
    invoke<MachineOpResult>("export_vm_ova", { id, destPath }),
  exportVmPreset: (id: string, destPath: string) =>
    invoke<MachineOpResult>("export_vm_preset", { id, destPath }),
  readVmPreset: (path: string) => invoke<VmPreset>("read_vm_preset", { path }),
  createVmFromPreset: (preset: VmPreset, name?: string | null) =>
    invoke<MachineOpResult>("create_vm_from_preset", { preset, name: name ?? null }),
  listProjectTemplates: () => invoke<ProjectTemplateInfo[]>("list_project_templates"),
  createVmProject: (vmId: string, templateId: string, folderName: string) =>
    invoke<ProjectCreateResult>("create_vm_project", { vmId, templateId, folderName }),
  exportSetupRecipe: (id: string, destPath: string) =>
    invoke<string>("export_setup_recipe", { id, destPath }),
  readSetupRecipeFile: (path: string) =>
    invoke<RecipePreview>("read_setup_recipe_file", { path }),
  fetchSetupRecipe: (url: string) => invoke<RecipePreview>("fetch_setup_recipe", { url }),
  applySetupRecipe: (
    id: string,
    recipe: SetupRecipe,
    packs: string[],
    apps: string[],
    applyRole: boolean,
    onEvent: Channel<RecipeEvent>,
  ) =>
    invoke<void>("apply_setup_recipe", {
      id,
      recipe,
      packsToInstall: packs,
      appsToInstall: apps,
      applyRole,
      onEvent,
    }),
  listShareTrash: (vmId: string) => invoke<TrashEntry[]>("list_share_trash", { vmId }),
  restoreShareTrash: (vmId: string, entryId: string) =>
    invoke<string>("restore_share_trash", { vmId, entryId }),
  deleteShareTrashEntry: (vmId: string, entryId: string) =>
    invoke<void>("delete_share_trash_entry", { vmId, entryId }),
  clearShareTrash: (vmId: string) => invoke<number>("clear_share_trash", { vmId }),
  listShareConflicts: (vmId: string) => invoke<ConflictEntry[]>("list_share_conflicts", { vmId }),
  readConflictPair: (vmId: string, conflictId: string) =>
    invoke<ConflictPair>("read_conflict_pair", { vmId, conflictId }),
  resolveConflict: (vmId: string, conflictId: string, action: string) =>
    invoke<string>("resolve_conflict", { vmId, conflictId, action }),
  automationStatus: () => invoke<AutomationInfo>("automation_status"),
  automationRecent: () => invoke<AutomationCall[]>("automation_recent"),
  setAutomationEnabled: (enabled: boolean) =>
    invoke<AutomationInfo>("set_automation_enabled", { enabled }),
  regenerateAutomationToken: () => invoke<AutomationInfo>("regenerate_automation_token"),
};
