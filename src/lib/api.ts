import { Channel, invoke } from "@tauri-apps/api/core";
import type {
  AgentHealth,
  AgentNotices,
  AppUpdateEvent,
  AppUpdateInfo,
  BackupInfo,
  BootstrapStatus,
  CreateVmRequest,
  DoctorReport,
  Distro,
  DistroProfile,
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
  StorageExtendResult,
  StorageReport,
  Settings,
  UpdateCheck,
  Vm,
  VncBridge,
} from "../types";

export const api = {
  qemuStatus: () => invoke<QemuStatus>("qemu_status"),
  bootstrapStatus: () => invoke<BootstrapStatus>("bootstrap_status"),
  bootstrapRun: () => invoke<void>("bootstrap_run"),
  bootstrapCheckUpdates: () => invoke<UpdateCheck>("bootstrap_check_updates"),
  bootstrapInstallUpdate: () => invoke<UpdateCheck>("bootstrap_install_update"),
  checkAppUpdate: (channel?: string) =>
    invoke<AppUpdateInfo>("check_app_update", { channel: channel ?? null }),
  installAppUpdate: (channel: string | undefined, onEvent: Channel<AppUpdateEvent>) =>
    invoke<void>("install_app_update", { channel: channel ?? null, onEvent }),
  doctorCheck: () => invoke<DoctorReport>("doctor_check"),
  doctorRepair: () => invoke<DoctorReport>("doctor_repair"),
  openTarget: (target: string) => invoke<void>("open_target", { target }),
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
  listPacks: () => invoke<Pack[]>("list_packs"),
  listInstalledPacks: (id: string) => invoke<string[]>("list_installed_packs", { id }),
  installPack: (
    id: string,
    packId: string,
    variantId: string | null,
    onEvent: Channel<PackEvent>,
  ) => invoke<void>("install_pack", { id, packId, variantId, onEvent }),
  uninstallPack: (id: string, packId: string, onEvent: Channel<PackEvent>) =>
    invoke<void>("uninstall_pack", { id, packId, onEvent }),
  hostCapacity: () => invoke<HostCapacity>("host_capacity"),
  recommendedResources: () => invoke<RecommendedResources>("recommended_resources"),
  catalog: () => invoke<Distro[]>("get_catalog"),
  listVms: () => invoke<Vm[]>("list_vms"),
  getVm: (id: string) => invoke<Vm>("get_vm", { id }),
  vmStatus: (id: string) => invoke<Vm>("vm_status", { id }),
  createVm: (req: CreateVmRequest) => invoke<Vm>("create_vm", { req }),
  createWorkbenchVm: () => invoke<string>("create_workbench_vm"),
  startVm: (id: string, width?: number, height?: number) =>
    invoke<Vm>("start_vm", { id, width, height }),
  stopVm: (id: string) => invoke<void>("stop_vm", { id }),
  deleteVm: (id: string) => invoke<void>("delete_vm", { id }),
  vncWsPort: (id: string) => invoke<VncBridge>("vnc_ws_port", { id }),
  prepareImage: (url: string, filename: string, sha256: string, sha512: string) =>
    invoke<string>("prepare_image", { url, filename, sha256, sha512 }),
  getSettings: () => invoke<Settings>("get_settings"),
  saveSettings: (settings: Settings) => invoke<Settings>("save_settings", { settings }),
  shareRoot: () => invoke<string>("share_root"),
  vmShareDir: (id: string) => invoke<string>("vm_share_dir", { id }),
  dataDir: () => invoke<string>("data_dir"),
  provisionDesktop: (id: string) => invoke<void>("provision_desktop", { id }),
  updateVmResources: (id: string, memoryMb: number, cpus: number, diskGb: number) =>
    invoke<Vm>("update_vm_resources", { id, memoryMb, cpus, diskGb }),
  setVmGpuMode: (id: string, mode: string) =>
    invoke<Vm>("set_vm_gpu_mode", { id, mode }),
  fitGuestDisplay: (id: string, width: number, height: number) =>
    invoke<FitResult>("fit_guest_display", { id, width, height }),
  syncShare: (id: string, direction: "pull" | "push") =>
    invoke<number>("sync_share", { id, direction }),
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
  glAttach: (id: string, x: number, y: number, w: number, h: number) =>
    invoke<string>("gl_attach", { id, x, y, w, h }),
  glDetach: (id: string) => invoke<void>("gl_detach", { id }),
  glResize: (id: string, x: number, y: number, w: number, h: number) =>
    invoke<void>("gl_resize", { id, x, y, w, h }),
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
  skipWelcome: (id: string) => invoke<void>("skip_welcome", { id }),
  profiles: () => invoke<DistroProfile[]>("get_profiles"),
  addCustomDistro: (distro: Distro) =>
    invoke<Distro>("add_custom_distro", { distro }),
  removeCustomDistro: (id: string) =>
    invoke<void>("remove_custom_distro", { id }),
};
