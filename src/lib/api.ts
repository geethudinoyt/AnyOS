import { Channel, invoke } from "@tauri-apps/api/core";
import type {
  AgentHealth,
  AgentNotices,
  BootstrapStatus,
  CreateVmRequest,
  DoctorReport,
  Distro,
  DistroProfile,
  HostCapacity,
  QemuStatus,
  AppEntry,
  AppEvent,
  Pack,
  PackEvent,
  ResetReport,
  RestorePoint,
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
  doctorCheck: () => invoke<DoctorReport>("doctor_check"),
  doctorRepair: () => invoke<DoctorReport>("doctor_repair"),
  openTarget: (target: string) => invoke<void>("open_target", { target }),
  restorePoint: (id: string) => invoke<RestorePoint>("restore_point", { id }),
  saveRestorePoint: (id: string) => invoke<RestorePoint>("save_restore_point", { id }),
  goBack: (id: string) => invoke<RestorePoint>("go_back", { id }),
  resetAll: (machines: boolean) => invoke<ResetReport>("reset_all", { machines }),
  listApps: () => invoke<AppEntry[]>("list_apps"),
  installApp: (id: string, appId: string, onEvent: Channel<AppEvent>) =>
    invoke<void>("install_app", { id, appId, onEvent }),
  listPacks: () => invoke<Pack[]>("list_packs"),
  listInstalledPacks: (id: string) => invoke<string[]>("list_installed_packs", { id }),
  installPack: (id: string, packId: string, onEvent: Channel<PackEvent>) =>
    invoke<void>("install_pack", { id, packId, onEvent }),
  uninstallPack: (id: string, packId: string, onEvent: Channel<PackEvent>) =>
    invoke<void>("uninstall_pack", { id, packId, onEvent }),
  hostCapacity: () => invoke<HostCapacity>("host_capacity"),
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
  syncShare: (id: string, direction: "pull" | "push") =>
    invoke<number>("sync_share", { id, direction }),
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
  profiles: () => invoke<DistroProfile[]>("get_profiles"),
  addCustomDistro: (distro: Distro) =>
    invoke<Distro>("add_custom_distro", { distro }),
  removeCustomDistro: (id: string) =>
    invoke<void>("remove_custom_distro", { id }),
};
