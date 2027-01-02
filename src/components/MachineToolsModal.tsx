import { useEffect, useState } from "react";
import { open, save } from "@tauri-apps/plugin-dialog";
import {
  Archive,
  Code2,
  Copy,
  ExternalLink,
  FileJson,
  FolderPlus,
  HardDriveDownload,
  KeyRound,
  Loader2,
  Pencil,
  RefreshCw,
  X,
} from "lucide-react";
import { api } from "../lib/api";
import { useStore } from "../lib/store";
import { useEscapeKey } from "../lib/useEscape";
import { RolePresetGrid } from "./RolePresets";
import type {
  EditorInfo,
  ProjectCreateResult,
  ProjectTemplateInfo,
  RemoteSshInfo,
  Vm,
} from "../types";

function slug(text: string): string {
  const s = text
    .trim()
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "");
  return s || "machine";
}

type Tab = "machine" | "role" | "project" | "editors";

/**
 * Per-machine tools (items 43, 131, 134, 33, 3): rename, clone, export as
 * portable archive / OVA / shareable preset, save a setup recipe, change the
 * role preset and create a starter project in the shared folder.
 */
export function MachineToolsModal({ vm, onClose }: { vm: Vm; onClose: () => void }) {
  const toast = useStore((s) => s.toast);
  const refreshVms = useStore((s) => s.refreshVms);
  const [tab, setTab] = useState<Tab>("machine");
  const [busy, setBusy] = useState<string | null>(null);
  const [currentName, setCurrentName] = useState(vm.name);
  const [renameText, setRenameText] = useState(vm.name);
  const [cloneName, setCloneName] = useState(`${vm.name} (copy)`);
  const [templates, setTemplates] = useState<ProjectTemplateInfo[]>([]);
  const [templateId, setTemplateId] = useState("");
  const [folderName, setFolderName] = useState("my-project");
  const [projectResult, setProjectResult] = useState<ProjectCreateResult | null>(null);
  const [editors, setEditors] = useState<EditorInfo[]>([]);
  const [sshInfo, setSshInfo] = useState<RemoteSshInfo | null>(null);
  const [editorTarget, setEditorTarget] = useState<"anyos" | "home" | "projects">("anyos");
  const running = Boolean(vm.running);
  useEscapeKey(() => !busy && onClose(), !busy);

  useEffect(() => {
    api
      .listProjectTemplates()
      .then((list) => {
        setTemplates(list);
        if (list.length > 0) {
          setTemplateId((prev) => prev || list[0].id);
        }
      })
      .catch(() => {});
  }, []);

  useEffect(() => {
    if (templateId) setFolderName(`my-${templateId}`);
  }, [templateId]);

  useEffect(() => {
    if (tab !== "editors") return;
    api.editorStatus().then(setEditors).catch(() => {});
    api.remoteSshInfo().then(setSshInfo).catch(() => {});
  }, [tab]);

  const writeSshConfig = async () => {
    if (busy) return;
    setBusy("ssh");
    try {
      const info = await api.writeRemoteSshConfig();
      setSshInfo(info);
      toast(`SSH config updated for ${info.hosts.length} machine(s): ${info.config_path}`, "success");
    } catch (e) {
      toast(String(e), "error");
    } finally {
      setBusy(null);
    }
  };

  const installRemoteExtension = async (editorId: string) => {
    if (busy) return;
    setBusy(`ext-${editorId}`);
    try {
      const msg = await api.installEditorRemoteExtension(editorId);
      toast(msg, "success");
    } catch (e) {
      toast(String(e), "error");
    } finally {
      setBusy(null);
    }
  };

  const openEditor = async (editorId: string) => {
    if (busy) return;
    setBusy(`open-${editorId}`);
    try {
      const msg = await api.openInEditor(vm.id, editorId, editorTarget);
      toast(msg, "success");
      api.remoteSshInfo().then(setSshInfo).catch(() => {});
    } catch (e) {
      toast(String(e), "error");
    } finally {
      setBusy(null);
    }
  };

  const doRename = async () => {
    if (busy) return;
    setBusy("rename");
    try {
      const res = await api.renameVm(vm.id, renameText);
      setCurrentName(res.name);
      setCloneName(`${res.name} (copy)`);
      await refreshVms();
      toast(res.message, "success");
    } catch (e) {
      toast(String(e), "error");
    } finally {
      setBusy(null);
    }
  };

  const doClone = async () => {
    if (busy) return;
    setBusy("clone");
    try {
      const res = await api.cloneVm(vm.id, cloneName);
      await refreshVms();
      toast(res.message, "success");
      onClose();
    } catch (e) {
      toast(String(e), "error");
    } finally {
      setBusy(null);
    }
  };

  const exportFile = async (kind: "archive" | "ova" | "preset") => {
    if (busy) return;
    const base = slug(currentName);
    const ext = kind === "archive" ? "anyosvm" : kind;
    const label =
      kind === "archive"
        ? "Portable AnyOS machine archive"
        : kind === "ova"
          ? "OVA package"
          : "AnyOS machine preset";
    const dest = await save({
      title: label,
      defaultPath: `${base}.${ext}`,
      filters: [{ name: label, extensions: [ext] }],
    });
    if (!dest) return;
    setBusy(kind);
    try {
      const res =
        kind === "archive"
          ? await api.exportVmArchive(vm.id, dest)
          : kind === "ova"
            ? await api.exportVmOva(vm.id, dest)
            : await api.exportVmPreset(vm.id, dest);
      toast(res.message, "success");
    } catch (e) {
      toast(String(e), "error");
    } finally {
      setBusy(null);
    }
  };

  const saveRecipe = async () => {
    if (busy) return;
    const dest = await save({
      title: "Save setup recipe",
      defaultPath: `${slug(currentName)}-setup.json`,
      filters: [{ name: "AnyOS setup recipe", extensions: ["json"] }],
    });
    if (!dest) return;
    setBusy("recipe");
    try {
      const msg = await api.exportSetupRecipe(vm.id, dest);
      toast(msg, "success");
    } catch (e) {
      toast(String(e), "error");
    } finally {
      setBusy(null);
    }
  };

  const createProject = async () => {
    if (busy || !templateId) return;
    setBusy("project");
    setProjectResult(null);
    try {
      const res = await api.createVmProject(vm.id, templateId, folderName);
      setProjectResult(res);
      toast(res.message, "success");
    } catch (e) {
      toast(String(e), "error");
    } finally {
      setBusy(null);
    }
  };

  return (
    <div
      className="overlay"
      onMouseDown={(e) => e.target === e.currentTarget && !busy && onClose()}
    >
      <div
        className="modal fade-in"
        role="dialog"
        aria-modal="true"
        aria-label={`Tools for ${currentName}`}
        style={{ maxWidth: 760 }}
      >
        <div className="modal-head">
          <div
            style={{
              display: "flex",
              alignItems: "flex-start",
              justifyContent: "space-between",
              gap: 12,
            }}
          >
            <div>
              <div className="modal-title">Machine tools</div>
              <div className="modal-sub">
                Rename, clone, export, save a setup recipe or add a starter project for{" "}
                <b>{currentName}</b>.
              </div>
            </div>
            <button
              className="btn sm ghost"
              onClick={onClose}
              aria-label="Close machine tools"
              disabled={!!busy}
            >
              <X size={14} />
            </button>
          </div>
        </div>

        <div className="modal-body">
          <div
            className="segmented"
            role="tablist"
            aria-label="Machine tool sections"
            style={{ marginBottom: 16 }}
          >
            {(
              [
                ["machine", "Machine"],
                ["role", "Role & starter kit"],
                ["project", "Starter project"],
                ["editors", "Editors"],
              ] as const
            ).map(([id, label]) => (
              <button
                key={id}
                type="button"
                role="tab"
                aria-selected={tab === id}
                className={`segmented-btn ${tab === id ? "active" : ""}`}
                onClick={() => setTab(id)}
                disabled={!!busy}
              >
                {label}
              </button>
            ))}
          </div>

          {tab === "machine" && (
            <div>
              <div className="field">
                <label htmlFor="manage-rename">Rename machine</label>
                <div style={{ display: "flex", gap: 8 }}>
                  <input
                    id="manage-rename"
                    className="input"
                    value={renameText}
                    maxLength={64}
                    onChange={(e) => setRenameText(e.target.value)}
                    disabled={!!busy}
                  />
                  <button
                    className="btn"
                    onClick={() => void doRename()}
                    disabled={!!busy || !renameText.trim() || renameText.trim() === currentName}
                  >
                    {busy === "rename" ? (
                      <Loader2 size={13} className="spin" />
                    ) : (
                      <Pencil size={13} />
                    )}
                    Rename
                  </button>
                </div>
                <div style={{ fontSize: 11.5, color: "var(--text-3)", marginTop: 4 }}>
                  The shared folder keeps syncing to the same place; the new name is used everywhere
                  from now on.
                </div>
              </div>

              <div className="field" style={{ marginTop: 16 }}>
                <label htmlFor="manage-clone">Clone this machine</label>
                <div style={{ display: "flex", gap: 8 }}>
                  <input
                    id="manage-clone"
                    className="input"
                    value={cloneName}
                    maxLength={64}
                    onChange={(e) => setCloneName(e.target.value)}
                    disabled={!!busy || running}
                  />
                  <button
                    className="btn"
                    onClick={() => void doClone()}
                    disabled={!!busy || running || !cloneName.trim()}
                    title={running ? "Power off the machine first to clone its disk" : undefined}
                  >
                    {busy === "clone" ? (
                      <Loader2 size={13} className="spin" />
                    ) : (
                      <Copy size={13} />
                    )}
                    Clone
                  </button>
                </div>
                <div style={{ fontSize: 11.5, color: "var(--text-3)", marginTop: 4 }}>
                  {running
                    ? "Stop the machine first - cloning copies its disk safely while it is powered off."
                    : "Copies the disk, seed and shared files into a separate machine with new network addresses."}
                </div>
              </div>

              <div className="field" style={{ marginTop: 18 }}>
                <label>
                  <HardDriveDownload size={13} style={{ verticalAlign: -2, marginRight: 5 }} />
                  Export
                </label>
                <div style={{ display: "flex", flexWrap: "wrap", gap: 8 }}>
                  <button
                    className="btn"
                    onClick={() => void exportFile("archive")}
                    disabled={!!busy || running}
                    title={running ? "Power off the machine first" : undefined}
                  >
                    {busy === "archive" ? (
                      <Loader2 size={13} className="spin" />
                    ) : (
                      <Archive size={13} />
                    )}
                    Archive (.anyosvm)
                  </button>
                  <button
                    className="btn"
                    onClick={() => void exportFile("ova")}
                    disabled={!!busy || running}
                    title={running ? "Power off the machine first" : undefined}
                  >
                    {busy === "ova" ? (
                      <Loader2 size={13} className="spin" />
                    ) : (
                      <Archive size={13} />
                    )}
                    OVA package (.ova)
                  </button>
                  <button
                    className="btn"
                    onClick={() => void exportFile("preset")}
                    disabled={!!busy}
                    title="Shareable machine shape JSON - no disk, passwords or tokens"
                  >
                    {busy === "preset" ? (
                      <Loader2 size={13} className="spin" />
                    ) : (
                      <FileJson size={13} />
                    )}
                    Preset (.json)
                  </button>
                </div>
                <div style={{ fontSize: 11.5, color: "var(--text-3)", marginTop: 6 }}>
                  {running
                    ? "Archives and OVAs need the machine stopped. Presets can be exported while it runs."
                    : "An archive keeps the disk, seed and login so it can be imported on another PC; an OVA is an OVF + VMDK tar. A preset shares only the machine shape (distro, RAM, CPU, disk, settings) with no disk or personal data."}
                </div>
              </div>

              <div className="field" style={{ marginTop: 16 }}>
                <label>Setup recipe</label>
                <div style={{ display: "flex", alignItems: "center", gap: 10, flexWrap: "wrap" }}>
                  <button
                    className="btn"
                    onClick={() => void saveRecipe()}
                    disabled={!!busy || !running}
                    title={
                      running
                        ? "Save installed packs, apps and role as a shareable recipe"
                        : "Start the machine first so AnyOS can read its installed packs and apps"
                    }
                  >
                    {busy === "recipe" ? (
                      <Loader2 size={13} className="spin" />
                    ) : (
                      <FileJson size={13} />
                    )}
                    Save setup recipe (.json)
                  </button>
                  <span style={{ fontSize: 11.5, color: "var(--text-3)" }}>
                    {running
                      ? "Records installed packs, apps and role preset (no credentials or files)."
                      : "Start the machine first to read its installed packs and apps."}
                  </span>
                </div>
              </div>
            </div>
          )}

          {tab === "role" && (
            <div>
              <div className="settings-note" style={{ paddingTop: 0, marginTop: 0 }}>
                Current role: <b>{vm.role || "none chosen yet"}</b>. Picking a preset creates starter
                files and wallpaper in the shared folder, applies the Xfce wallpaper while the machine
                runs, and highlights matching packs in <b>Packs</b>. Existing files are never overwritten.
              </div>
              <RolePresetGrid
                vmId={vm.id}
                onApplied={async () => {
                  await refreshVms();
                }}
              />
            </div>
          )}

          {tab === "project" && (
            <div>
              <div className="settings-note" style={{ paddingTop: 0, marginTop: 0 }}>
                Creates a starter folder in <b>Projects</b> inside this machine's shared folder. It
                appears in Linux at <code>~/AnyOS/Projects</code> and on Windows at{" "}
                <code>{vm.share_dir || "the shared folder"}</code>.
              </div>
              <div className="field">
                <label>Template</label>
                <div style={{ display: "grid", gap: 8 }}>
                  {templates.map((t) => (
                    <button
                      key={t.id}
                      type="button"
                      className={`role-card ${templateId === t.id ? "active" : ""}`}
                      onClick={() => setTemplateId(t.id)}
                      disabled={!!busy}
                      aria-pressed={templateId === t.id}
                      data-template={t.id}
                      style={{
                        borderColor:
                          templateId === t.id ? "var(--accent)" : "var(--border)",
                      }}
                    >
                      <span className="role-copy" style={{ textAlign: "left" }}>
                        <b>{t.name}</b>
                        <span>{t.description}</span>
                        <em>
                          {t.files.slice(0, 4).join(", ")}
                          {t.files.length > 4 ? ` +${t.files.length - 4} more` : ""} - {t.run_hint}
                        </em>
                      </span>
                    </button>
                  ))}
                </div>
              </div>
              <div className="field" style={{ marginTop: 14 }}>
                <label htmlFor="project-folder">Project folder name</label>
                <div style={{ display: "flex", gap: 8 }}>
                  <input
                    id="project-folder"
                    className="input"
                    value={folderName}
                    maxLength={64}
                    onChange={(e) => setFolderName(e.target.value)}
                    disabled={!!busy}
                  />
                  <button
                    className="btn primary"
                    onClick={() => void createProject()}
                    disabled={!!busy || !templateId || !folderName.trim()}
                  >
                    {busy === "project" ? (
                      <Loader2 size={13} className="spin" />
                    ) : (
                      <FolderPlus size={13} />
                    )}
                    Create project
                  </button>
                </div>
              </div>
              {projectResult && (
                <div className="settings-note" style={{ marginTop: 12, paddingBottom: 0 }}>
                  <b>Created:</b> {projectResult.message}
                  <div className="path-line" style={{ marginTop: 6 }}>
                    {projectResult.path}
                  </div>
                </div>
              )}
              <div className="settings-note" style={{ marginTop: 12, paddingBottom: 0 }}>
                Want a whole machine set up like another? Save a <b>setup recipe</b> from the Machine
                tab and apply it from <b>Recipes</b> in the Library.
              </div>
            </div>
          )}

          {tab === "editors" && (
            <div>
              <div className="settings-note" style={{ paddingTop: 0, marginTop: 0 }}>
                Open this machine's Linux files in an editor on Windows with Remote-SSH. AnyOS
                writes a managed block to <code>~/.ssh/config</code> (other hosts are kept, with a
                one-time <code>config.anyos.bak</code> backup) and uses the AnyOS SSH key.
              </div>
              <div className="field">
                <label htmlFor="editor-target">Folder to open</label>
                <select
                  id="editor-target"
                  className="input"
                  value={editorTarget}
                  onChange={(e) =>
                    setEditorTarget(e.target.value as "anyos" | "home" | "projects")
                  }
                  disabled={!!busy}
                >
                  <option value="anyos">~/AnyOS (shared folder)</option>
                  <option value="projects">~/AnyOS/Projects</option>
                  <option value="home">Linux home (~)</option>
                </select>
              </div>

              <div className="field" style={{ marginTop: 14 }}>
                <label>
                  <Code2 size={13} style={{ verticalAlign: -2, marginRight: 5 }} />
                  Editors on this PC
                </label>
                <div style={{ display: "grid", gap: 8 }}>
                  {editors.map((ed) => (
                    <div
                      key={ed.id}
                      className="role-card"
                      data-editor={ed.id}
                      style={{ cursor: "default", alignItems: "center" }}
                    >
                      <span className="role-copy" style={{ textAlign: "left", flex: 1 }}>
                        <b>
                          {ed.name}{" "}
                          <span
                            className="status-pill"
                            style={{ marginLeft: 6, fontSize: 10.5 }}
                          >
                            {ed.installed ? "Installed" : "Not found"}
                          </span>
                        </b>
                        <span style={{ wordBreak: "break-all" }}>
                          {ed.installed
                            ? ed.cli_path || ed.app_path || "Installed"
                            : "Install it on Windows to use this shortcut."}
                        </span>
                        <em>
                          {ed.supports_extension
                            ? "Remote-SSH extension + managed SSH config"
                            : "Built-in SSH remotes; managed SSH config can be used"}
                        </em>
                      </span>
                      {ed.installed && (
                        <span style={{ display: "flex", gap: 6, flexWrap: "wrap" }}>
                          {ed.supports_extension && (
                            <button
                              className="btn sm"
                              onClick={() => void installRemoteExtension(ed.id)}
                              disabled={!!busy}
                              title="Install ms-vscode-remote.remote-ssh using the editor's own command"
                            >
                              {busy === `ext-${ed.id}` ? (
                                <Loader2 size={12} className="spin" />
                              ) : (
                                <KeyRound size={12} />
                              )}
                              Remote-SSH extension
                            </button>
                          )}
                          <button
                            className="btn sm primary"
                            onClick={() => void openEditor(ed.id)}
                            disabled={!!busy}
                          >
                            {busy === `open-${ed.id}` ? (
                              <Loader2 size={12} className="spin" />
                            ) : (
                              <ExternalLink size={12} />
                            )}
                            Open in {ed.name}
                          </button>
                        </span>
                      )}
                    </div>
                  ))}
                </div>
              </div>

              <div className="field" style={{ marginTop: 16 }}>
                <label>
                  <KeyRound size={13} style={{ verticalAlign: -2, marginRight: 5 }} />
                  SSH config
                </label>
                <div style={{ display: "flex", gap: 8, alignItems: "center", flexWrap: "wrap" }}>
                  <button
                    className="btn"
                    onClick={() => void writeSshConfig()}
                    disabled={!!busy}
                  >
                    {busy === "ssh" ? (
                      <Loader2 size={13} className="spin" />
                    ) : (
                      <KeyRound size={13} />
                    )}
                    Write / update SSH config
                  </button>
                  <button
                    className="btn"
                    onClick={() => {
                      const path = sshInfo?.config_path;
                      if (path) void api.openTarget(path).catch((e) => toast(String(e), "error"));
                    }}
                    disabled={!sshInfo}
                    title="Open the SSH config folder"
                  >
                    Open config folder
                  </button>
                </div>
                <div style={{ fontSize: 11.5, color: "var(--text-3)", marginTop: 6 }}>
                  Config file: <code>{sshInfo?.config_path || "~/.ssh/config"}</code>
                  {sshInfo && (
                    <>
                      {" "}- this machine's host alias:{" "}
                      <code data-ssh-alias>
                        {sshInfo.hosts.find((h) => h.vm_id === vm.id)?.alias || "(not found)"}
                      </code>
                    </>
                  )}
                </div>
                {sshInfo && sshInfo.hosts.length > 0 && (
                  <pre
                    aria-label="AnyOS SSH config block"
                    style={{
                      maxHeight: 130,
                      overflow: "auto",
                      background: "var(--bg)",
                      border: "1px solid var(--border)",
                      borderRadius: 8,
                      padding: 10,
                      fontSize: 11.5,
                      marginTop: 8,
                      whiteSpace: "pre-wrap",
                    }}
                  >
                    {sshInfo.block}
                  </pre>
                )}
              </div>
            </div>
          )}
        </div>

        <div className="modal-foot">
          <button className="btn ghost" onClick={onClose} disabled={!!busy}>
            Close
          </button>
          <button
            className="btn"
            onClick={() => {
              void refreshVms();
            }}
            disabled={!!busy}
            title="Refresh machine list"
          >
            <RefreshCw size={13} /> Refresh
          </button>
        </div>
      </div>
    </div>
  );
}

/** Import a machine archive (.anyosvm), an AnyOS OVA or a preset (.json). */
export function ImportMachineModal({ onClose }: { onClose: () => void }) {
  const toast = useStore((s) => s.toast);
  const refreshVms = useStore((s) => s.refreshVms);
  const [tab, setTab] = useState<"archive" | "preset">("archive");
  const [path, setPath] = useState("");
  const [name, setName] = useState("");
  const [preset, setPreset] = useState<Awaited<ReturnType<typeof api.readVmPreset>> | null>(
    null,
  );
  const [busy, setBusy] = useState<string | null>(null);
  useEscapeKey(() => !busy && onClose(), !busy);

  const pick = async (which: "archive" | "preset") => {
    const selected = await open({
      title: which === "archive" ? "Choose a machine archive or OVA" : "Choose a machine preset",
      multiple: false,
      filters: [
        which === "archive"
          ? { name: "AnyOS machine (.anyosvm, .ova)", extensions: ["anyosvm", "ova"] }
          : { name: "AnyOS machine preset (.json)", extensions: ["json"] },
      ],
    });
    if (!selected || Array.isArray(selected)) return;
    setPath(selected);
    if (which === "preset") {
      try {
        const p = await api.readVmPreset(selected);
        setPreset(p);
        setName(p.name);
      } catch (e) {
        setPreset(null);
        toast(String(e), "error");
      }
    } else {
      setName("");
    }
  };

  const loadPresetPath = async () => {
    if (!path.trim() || busy) return;
    setBusy("preview");
    try {
      const p = await api.readVmPreset(path.trim());
      setPreset(p);
      setName(p.name);
    } catch (e) {
      setPreset(null);
      toast(String(e), "error");
    } finally {
      setBusy(null);
    }
  };

  const doImport = async () => {
    if (!path || busy) return;
    setBusy("import");
    try {
      const res = await api.importVmArchive(path, name.trim() || null);
      await refreshVms();
      toast(res.message, "success");
      onClose();
    } catch (e) {
      toast(String(e), "error");
    } finally {
      setBusy(null);
    }
  };

  const doCreatePreset = async () => {
    if (!preset || busy) return;
    setBusy("preset");
    try {
      const res = await api.createVmFromPreset(preset, name.trim() || null);
      await refreshVms();
      toast(res.message, "success");
      onClose();
    } catch (e) {
      toast(String(e), "error");
    } finally {
      setBusy(null);
    }
  };

  return (
    <div
      className="overlay"
      onMouseDown={(e) => e.target === e.currentTarget && !busy && onClose()}
    >
      <div
        className="modal fade-in"
        role="dialog"
        aria-modal="true"
        aria-label="Import a machine"
        style={{ maxWidth: 620 }}
      >
        <div className="modal-head">
          <div
            style={{
              display: "flex",
              alignItems: "flex-start",
              justifyContent: "space-between",
              gap: 12,
            }}
          >
            <div>
              <div className="modal-title">Import a machine</div>
              <div className="modal-sub">
                Bring in an AnyOS archive, an OVA exported by AnyOS, or a shareable machine preset.
              </div>
            </div>
            <button
              className="btn sm ghost"
              onClick={onClose}
              aria-label="Close import"
              disabled={!!busy}
            >
              <X size={14} />
            </button>
          </div>
        </div>
        <div className="modal-body">
          <div className="segmented" style={{ marginBottom: 16 }}>
            <button
              type="button"
              className={`segmented-btn ${tab === "archive" ? "active" : ""}`}
              onClick={() => setTab("archive")}
              disabled={!!busy}
            >
              Archive or OVA
            </button>
            <button
              type="button"
              className={`segmented-btn ${tab === "preset" ? "active" : ""}`}
              onClick={() => setTab("preset")}
              disabled={!!busy}
            >
              Preset JSON
            </button>
          </div>

          {tab === "archive" ? (
            <div>
              <div className="field">
                <label htmlFor="import-archive-path">Machine file</label>
                <div style={{ display: "flex", gap: 8, alignItems: "center" }}>
                  <button className="btn" onClick={() => void pick("archive")} disabled={!!busy}>
                    <Archive size={13} /> Choose file
                  </button>
                  <input
                    id="import-archive-path"
                    className="input"
                    value={path}
                    placeholder="Path to a .anyosvm or .ova file"
                    onChange={(e) => setPath(e.target.value)}
                    disabled={!!busy}
                  />
                </div>
                <div style={{ fontSize: 11.5, color: "var(--text-3)", marginTop: 5 }}>
                  Imports as a new stopped machine with new network addresses and its own shared
                  folder. Archives keep the disk and login; OVAs are unpacked and converted to
                  qcow2 with the bundled engine.
                </div>
              </div>
              <div className="field" style={{ marginTop: 14 }}>
                <label htmlFor="import-name">Name (optional)</label>
                <input
                  id="import-name"
                  className="input"
                  value={name}
                  maxLength={64}
                  placeholder="Leave blank to keep the original name"
                  onChange={(e) => setName(e.target.value)}
                  disabled={!!busy}
                />
              </div>
              <div className="field" style={{ marginTop: 14, display: "flex", gap: 8 }}>
                <button
                  className="btn primary"
                  onClick={() => void doImport()}
                  disabled={!!busy || !path}
                >
                  {busy === "import" ? (
                    <Loader2 size={13} className="spin" />
                  ) : (
                    <HardDriveDownload size={13} />
                  )}
                  Import machine
                </button>
              </div>
            </div>
          ) : (
            <div>
              <div className="field">
                <label htmlFor="import-preset-path">Preset file</label>
                <div style={{ display: "flex", gap: 8, alignItems: "center" }}>
                  <button className="btn" onClick={() => void pick("preset")} disabled={!!busy}>
                    <FileJson size={13} /> Choose preset
                  </button>
                  <input
                    id="import-preset-path"
                    className="input"
                    value={path}
                    placeholder="Path to an AnyOS preset .json"
                    onChange={(e) => setPath(e.target.value)}
                    disabled={!!busy}
                  />
                  <button
                    className="btn"
                    onClick={() => void loadPresetPath()}
                    disabled={!!busy || !path.trim()}
                  >
                    Preview
                  </button>
                </div>
              </div>
              {preset && (
                <div
                  className="card"
                  style={{ padding: 14, marginTop: 12, background: "var(--surface)" }}
                >
                  <b>{preset.name}</b>
                  <div style={{ fontSize: 12, color: "var(--text-2)", marginTop: 4 }}>
                    {preset.description}
                  </div>
                  <div style={{ fontSize: 12, color: "var(--text-3)", marginTop: 6 }}>
                    {preset.distro_name} · {Math.round(preset.memory_mb / 1024)} GB RAM ·{" "}
                    {preset.cpus} vCPU · {preset.disk_gb} GB disk ·{" "}
                    {preset.role ? `role: ${preset.role}` : "no role preset"}
                  </div>
                  {preset.source_kind === "iso" && (
                    <div style={{ fontSize: 12, color: "var(--amber)", marginTop: 6 }}>
                      ISO installer presets cannot be created automatically - download the installer
                      from the Catalog instead.
                    </div>
                  )}
                </div>
              )}
              <div className="field" style={{ marginTop: 14 }}>
                <label htmlFor="preset-name">New machine name</label>
                <input
                  id="preset-name"
                  className="input"
                  value={name}
                  maxLength={64}
                  onChange={(e) => setName(e.target.value)}
                  disabled={!!busy}
                />
              </div>
              <div className="field" style={{ marginTop: 14 }}>
                <button
                  className="btn primary"
                  onClick={() => void doCreatePreset()}
                  disabled={!!busy || !preset || !name.trim()}
                >
                  {busy === "preset" ? (
                    <Loader2 size={13} className="spin" />
                  ) : (
                    <FolderPlus size={13} />
                  )}
                  Create machine from preset
                </button>
              </div>
            </div>
          )}
        </div>
        <div className="modal-foot">
          <button className="btn ghost" onClick={onClose} disabled={!!busy}>
            Cancel
          </button>
        </div>
      </div>
    </div>
  );
}
