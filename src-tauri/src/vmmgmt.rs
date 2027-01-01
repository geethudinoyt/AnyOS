//! Machine management beyond create/delete (items 43 and 134).
//!
//! * Rename and clone a stopped machine (disk, seed and shared folder).
//! * Export/import a complete portable machine archive (`.anyosvm` zip) or an
//!   OVA package (OVF + VMDK tar, converted with the bundled qemu-img).
//! * Export/import a lightweight shareable machine preset (JSON, no disk,
//!   no passwords, no tokens, no machine-specific MAC/ports/paths).

use crate::{audit, catalog, clock, qemu, settings, store, vm};
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Serialize, Clone, Debug)]
pub struct MachineOpResult {
    pub id: String,
    pub name: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bytes: Option<u64>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ArchiveManifest {
    pub schema: u32,
    pub kind: String,
    pub name: String,
    pub created_at: String,
    pub app_version: String,
    pub disk_bytes: u64,
    #[serde(default)]
    pub has_seed: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct VmPreset {
    pub schema: u32,
    pub kind: String,
    pub name: String,
    pub description: String,
    pub distro_id: String,
    pub distro_name: String,
    pub source_kind: String,
    pub memory_mb: u32,
    pub cpus: u32,
    pub disk_gb: u32,
    #[serde(default)]
    pub firmware: String,
    #[serde(default)]
    pub network_model: String,
    #[serde(default = "default_true")]
    pub usb_enabled: bool,
    #[serde(default)]
    pub perf_mode: String,
    #[serde(default)]
    pub role: Option<String>,
    #[serde(default)]
    pub port_forwards: Vec<store::PortForward>,
}

fn default_true() -> bool {
    true
}

fn valid_name(raw: &str) -> Result<String, String> {
    let name = raw.trim();
    if name.is_empty() || name.chars().count() > 64 {
        return Err("Give the machine a name between 1 and 64 characters.".into());
    }
    if name.chars().any(|c| c.is_control()) {
        return Err("That machine name contains control characters.".into());
    }
    Ok(name.to_string())
}

fn unique_share_dir(name: &str, id: &str) -> PathBuf {
    let settings = settings::Settings::load();
    let base = settings.share_dir_for(name);
    let existing: Vec<String> = store::list()
        .iter()
        .map(|r| r.share_dir().to_string_lossy().to_lowercase())
        .collect();
    if !existing.contains(&base.to_string_lossy().to_lowercase()) && !base.exists() {
        return base;
    }
    let short = &id[..8.min(id.len())];
    let candidate = base.with_file_name(format!(
        "{}-{}",
        base.file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("Machine"),
        short
    ));
    candidate
}

fn safe_export_path(path: &str, extension: &str) -> Result<PathBuf, String> {
    let raw = path.trim();
    if raw.is_empty() {
        return Err("Choose where to save the file.".into());
    }
    let mut p = PathBuf::from(raw);
    if p.extension().is_none() {
        p.set_extension(extension);
    }
    if let Some(parent) = p.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(|e| format!("Could not create folder: {e}"))?;
        }
    }
    Ok(p)
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<u64, String> {
    std::fs::create_dir_all(dst).map_err(|e| e.to_string())?;
    let mut bytes = 0u64;
    let entries = std::fs::read_dir(src).map_err(|e| e.to_string())?;
    for entry in entries.flatten() {
        let path = entry.path();
        let meta = std::fs::metadata(&path).map_err(|e| e.to_string())?;
        let target = dst.join(entry.file_name());
        if meta.is_dir() {
            bytes += copy_dir_recursive(&path, &target)?;
        } else if meta.is_file() {
            std::fs::copy(&path, &target).map_err(|e| e.to_string())?;
            bytes += meta.len();
        }
    }
    Ok(bytes)
}

fn run_qemu_img(qemu_img: &Path, args: &[String]) -> Result<(), String> {
    let out = qemu::hidden_command(&qemu_img.to_path_buf())
        .args(args)
        .output()
        .map_err(|e| format!("Could not start qemu-img: {e}"))?;
    if out.status.success() {
        return Ok(());
    }
    Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
}

fn convert_disk(qemu_img: &Path, src: &Path, dst: &Path, format: &str) -> Result<(), String> {
    let src_s = src.display().to_string();
    let dst_s = dst.display().to_string();
    if format == "qcow2" {
        // A clone or archive must be standalone (no backing-file reference to
        // the local image cache) and compressed to keep portable files small.
        let _ = std::fs::remove_file(dst);
        let zstd = [
            "convert".to_string(),
            "-c".into(),
            "-O".into(),
            "qcow2".into(),
            "-o".into(),
            "compression_type=zstd".into(),
            src_s.clone(),
            dst_s.clone(),
        ];
        if run_qemu_img(qemu_img, &zstd).is_ok() {
            return Ok(());
        }
        let _ = std::fs::remove_file(dst);
        let plain = [
            "convert".to_string(),
            "-c".into(),
            "-O".into(),
            "qcow2".into(),
            src_s.clone(),
            dst_s.clone(),
        ];
        if run_qemu_img(qemu_img, &plain).is_ok() {
            return Ok(());
        }
        let _ = std::fs::remove_file(dst);
        let uncompressed = [
            "convert".to_string(),
            "-O".into(),
            "qcow2".into(),
            src_s,
            dst_s,
        ];
        return run_qemu_img(qemu_img, &uncompressed)
            .map_err(|err| format!("Could not convert the disk: {err}"));
    }
    if format == "vmdk" {
        let _ = std::fs::remove_file(dst);
        let stream = [
            "convert".to_string(),
            "-O".into(),
            "vmdk".into(),
            "-o".into(),
            "subformat=streamOptimized".into(),
            src_s.clone(),
            dst_s.clone(),
        ];
        if run_qemu_img(qemu_img, &stream).is_ok() {
            return Ok(());
        }
        let _ = std::fs::remove_file(dst);
        let plain = [
            "convert".to_string(),
            "-O".into(),
            "vmdk".into(),
            src_s,
            dst_s,
        ];
        return run_qemu_img(qemu_img, &plain)
            .map_err(|err| format!("Could not convert the disk: {err}"));
    }
    Err(format!("Unsupported image format: {format}"))
}

fn runtime_record(rec: &store::VmRecord) -> store::VmRecord {
    let mut out = rec.clone();
    out.pid = 0;
    out.pid_start = 0;
    out.suspended = false;
    out.safe_mode = false;
    out.suspend_reason = None;
    out.disk_grow_pending = false;
    out.gpu_fallback = false;
    out.gpu_note = None;
    out
}

fn prepare_clone_record(source: &store::VmRecord, name: &str, id: &str) -> store::VmRecord {
    let mut rec = runtime_record(source);
    rec.id = id.to_string();
    rec.name = name.to_string();
    rec.created_at = clock::utc_rfc3339();
    rec.builder = false;
    rec.vnc_display = qemu::free_vnc_display();
    rec.ssh_port = qemu::free_port();
    rec.monitor_port = qemu::free_port();
    rec.agent_port = qemu::free_port();
    rec.agent_token = uuid::Uuid::new_v4().simple().to_string();
    rec.use_gl = false;
    rec.ephemeral = false;
    rec.share_dir = unique_share_dir(name, id).display().to_string();
    rec.mac_address = vm::new_mac_address();
    rec
}

fn copy_share_to_clone(source: &store::VmRecord, dest: &str) -> Result<u64, String> {
    let src = source.share_dir();
    if !src.is_dir() {
        return Ok(0);
    }
    copy_dir_recursive(&src, Path::new(dest))
}

#[tauri::command]
pub fn rename_vm(id: String, name: String) -> Result<MachineOpResult, String> {
    let mut rec = store::load(&id).map_err(|e| e.to_string())?;
    let name = valid_name(&name)?;
    let old = rec.name.clone();
    if old == name {
        return Ok(MachineOpResult {
            id,
            name,
            message: "The machine already has that name.".into(),
            bytes: None,
        });
    }
    rec.name = name.clone();
    store::save(&rec).map_err(|e| e.to_string())?;
    audit::record("vm.rename", &format!("Renamed machine {old} to {name}"));
    Ok(MachineOpResult {
        id,
        name: name.clone(),
        message: format!(
            "Renamed to {name}. Its shared folder stayed in place, so files keep syncing."
        ),
        bytes: None,
    })
}

#[tauri::command]
pub fn clone_vm(id: String, name: String) -> Result<MachineOpResult, String> {
    let source = store::load(&id).map_err(|e| e.to_string())?;
    if vm::record_alive(&source) {
        return Err(
            "Power the machine off first - a clone copies its disk safely while it is stopped."
                .into(),
        );
    }
    if source.builder {
        return Err(
            "The AnyOS Builder machine is managed by anyos-build and cannot be cloned here.".into(),
        );
    }
    let name = valid_name(&name)?;
    let src_disk = store::vm_dir(&id).join("disk.qcow2");
    if !src_disk.is_file() {
        return Err("This machine's disk image is missing, so it cannot be cloned.".into());
    }
    let qemu_img =
        qemu::find_qemu_img().ok_or("The AnyOS engine is not ready. Finish setup first.")?;
    let new_id = uuid::Uuid::new_v4().to_string();
    let dir = store::vm_dir(&new_id);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let result: Result<MachineOpResult, String> = (|| {
        convert_disk(&qemu_img, &src_disk, &dir.join("disk.qcow2"), "qcow2")?;
        let mut rec = prepare_clone_record(&source, &name, &new_id);
        if let Some(seed) = source.seed_path.as_ref() {
            let src_seed = Path::new(seed);
            if src_seed.is_file() {
                let dst_seed = dir.join("seed.img");
                std::fs::copy(src_seed, &dst_seed)
                    .map_err(|e| format!("Could not copy the machine seed: {e}"))?;
                rec.seed_path = Some(dst_seed.display().to_string());
            } else {
                rec.seed_path = None;
            }
        }
        if rec.source_kind == "workbench" {
            rec.cloud_image = Some(store::workbench_image().display().to_string());
        }
        let share_bytes = copy_share_to_clone(&source, &rec.share_dir)?;
        rec.welcome_done = true;
        store::save(&rec).map_err(|e| e.to_string())?;
        let disk_bytes = std::fs::metadata(dir.join("disk.qcow2"))
            .map(|m| m.len())
            .unwrap_or(0);
        let message = format!(
            "Cloned {name} - disk, seed and {} of shared files copied. Start it when ready.",
            format_bytes(share_bytes)
        );
        audit::record("vm.clone", &format!("Cloned {} as {name}", source.name));
        Ok(MachineOpResult {
            id: new_id.clone(),
            name: name.clone(),
            message,
            bytes: Some(disk_bytes),
        })
    })();
    if result.is_err() {
        let _ = std::fs::remove_dir_all(&dir);
    }
    result
}

fn format_bytes(bytes: u64) -> String {
    if bytes >= 1024 * 1024 * 1024 {
        format!("{:.1} GB", bytes as f64 / 1024.0 / 1024.0 / 1024.0)
    } else if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / 1024.0 / 1024.0)
    } else if bytes >= 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{bytes} B")
    }
}

fn manifest_for(rec: &store::VmRecord, disk_bytes: u64, has_seed: bool) -> ArchiveManifest {
    ArchiveManifest {
        schema: 1,
        kind: "anyos-machine-archive".into(),
        name: rec.name.clone(),
        created_at: clock::utc_rfc3339(),
        app_version: env!("CARGO_PKG_VERSION").into(),
        disk_bytes,
        has_seed,
    }
}

/// Export a stopped machine into a single portable `.anyosvm` zip (vm.json,
/// disk.qcow2 and seed.img when present).
#[tauri::command]
pub async fn export_vm_archive(id: String, dest_path: String) -> Result<MachineOpResult, String> {
    let rec = store::load(&id).map_err(|e| e.to_string())?;
    if vm::record_alive(&rec) {
        return Err("Power the machine off first - export needs a consistent disk.".into());
    }
    let dest = safe_export_path(&dest_path, "anyosvm")?;
    let disk = store::vm_dir(&id).join("disk.qcow2");
    if !disk.is_file() {
        return Err("This machine's disk image is missing, so it cannot be exported.".into());
    }
    let qemu_img =
        qemu::find_qemu_img().ok_or("The AnyOS engine is not ready. Finish setup first.")?;
    let rec_clean = runtime_record(&rec);
    let seed = rec_clean
        .seed_path
        .as_ref()
        .map(PathBuf::from)
        .filter(|p| p.is_file());
    let staging = store::downloads_dir().join(format!("archive-{}", uuid::Uuid::new_v4().simple()));
    std::fs::create_dir_all(&staging).map_err(|e| e.to_string())?;
    let tmp = dest.with_extension("anyosvm.part");
    let result: Result<u64, String> = (|| {
        // Flatten and compress into a standalone disk before packing: the
        // machine's normal overlay points at this PC's Workbench base image,
        // which would not exist on another PC.
        let standalone = staging.join("disk.qcow2");
        convert_disk(&qemu_img, &disk, &standalone, "qcow2")?;
        let disk_bytes = std::fs::metadata(&standalone).map(|m| m.len()).unwrap_or(0);
        let manifest = manifest_for(&rec_clean, disk_bytes, seed.is_some());
        let file = std::fs::File::create(&tmp).map_err(|e| e.to_string())?;
        let mut zip = zip::ZipWriter::new(file);
        let json_opts = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        let disk_opts = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored)
            .large_file(true);
        zip.start_file("manifest.json", json_opts)
            .map_err(|e| e.to_string())?;
        zip.write_all(
            serde_json::to_string_pretty(&manifest)
                .map_err(|e| e.to_string())?
                .as_bytes(),
        )
        .map_err(|e| e.to_string())?;
        zip.start_file("vm.json", json_opts)
            .map_err(|e| e.to_string())?;
        zip.write_all(
            serde_json::to_string_pretty(&rec_clean)
                .map_err(|e| e.to_string())?
                .as_bytes(),
        )
        .map_err(|e| e.to_string())?;
        zip.start_file("disk.qcow2", disk_opts)
            .map_err(|e| e.to_string())?;
        let mut disk_file = std::fs::File::open(&standalone).map_err(|e| e.to_string())?;
        std::io::copy(&mut disk_file, &mut zip).map_err(|e| e.to_string())?;
        if let Some(seed_path) = &seed {
            zip.start_file("seed.img", disk_opts)
                .map_err(|e| e.to_string())?;
            let mut seed_file = std::fs::File::open(seed_path).map_err(|e| e.to_string())?;
            std::io::copy(&mut seed_file, &mut zip).map_err(|e| e.to_string())?;
        }
        zip.finish().map_err(|e| e.to_string())?;
        let total = std::fs::metadata(&tmp).map(|m| m.len()).unwrap_or(0);
        if dest.exists() {
            std::fs::remove_file(&dest).map_err(|e| e.to_string())?;
        }
        std::fs::rename(&tmp, &dest).map_err(|e| e.to_string())?;
        Ok(total)
    })();
    let _ = std::fs::remove_dir_all(&staging);
    let bytes = match result {
        Ok(bytes) => bytes,
        Err(e) => {
            let _ = std::fs::remove_file(&tmp);
            return Err(e);
        }
    };
    audit::record(
        "vm.export_archive",
        &format!(
            "Exported {} as {} ({} bytes)",
            rec.name,
            dest.display(),
            bytes
        ),
    );
    Ok(MachineOpResult {
        id,
        name: rec.name,
        message: format!("Exported portable archive ({}). Keep it private: it contains the disk and login details.", format_bytes(bytes)),
        bytes: Some(bytes),
    })
}

fn read_zip_json(zip: &mut zip::ZipArchive<std::fs::File>, name: &str) -> Result<String, String> {
    let mut entry = zip.by_name(name).map_err(|_| {
        format!("The archive is missing {name} - this is not an AnyOS machine archive.")
    })?;
    let mut text = String::new();
    entry
        .read_to_string(&mut text)
        .map_err(|e| format!("Could not read {name}: {e}"))?;
    Ok(text)
}

fn import_from_parts(
    loaded: store::VmRecord,
    disk_source: PathBuf,
    seed_source: Option<PathBuf>,
    name_override: Option<String>,
) -> Result<MachineOpResult, String> {
    let requested = match name_override {
        Some(n) if !n.trim().is_empty() => valid_name(&n)?,
        _ => loaded.name.clone(),
    };
    let new_id = uuid::Uuid::new_v4().to_string();
    let dir = store::vm_dir(&new_id);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let result: Result<MachineOpResult, String> = (|| {
        let dst_disk = dir.join("disk.qcow2");
        std::fs::copy(&disk_source, &dst_disk)
            .map_err(|e| format!("Could not write the imported disk: {e}"))?;
        let mut rec = prepare_clone_record(&loaded, &requested, &new_id);
        rec.builder = false;
        rec.welcome_done = true;
        if let Some(seed_src) = seed_source.filter(|p| p.is_file()) {
            let dst_seed = dir.join("seed.img");
            std::fs::copy(&seed_src, &dst_seed)
                .map_err(|e| format!("Could not write the imported seed: {e}"))?;
            rec.seed_path = Some(dst_seed.display().to_string());
        } else {
            rec.seed_path = None;
        }
        if rec.source_kind == "workbench" {
            rec.cloud_image = Some(store::workbench_image().display().to_string());
        } else if rec.source_kind == "cloud" {
            let still_there = rec
                .cloud_image
                .as_ref()
                .map(|p| Path::new(p).is_file())
                .unwrap_or(false);
            if !still_there {
                rec.cloud_image = None;
            }
        }
        rec.iso_path = rec.iso_path.filter(|p| Path::new(p).is_file());
        std::fs::create_dir_all(&rec.share_dir).map_err(|e| e.to_string())?;
        store::save(&rec).map_err(|e| e.to_string())?;
        let disk_bytes = std::fs::metadata(&dst_disk).map(|m| m.len()).unwrap_or(0);
        audit::record("vm.import", &format!("Imported machine {requested}"));
        Ok(MachineOpResult {
            id: new_id.clone(),
            name: requested.clone(),
            message: format!("Imported {requested} with its disk ready to start."),
            bytes: Some(disk_bytes),
        })
    })();
    if result.is_err() {
        let _ = std::fs::remove_dir_all(&dir);
    }
    result
}

/// Import an AnyOS `.anyosvm` archive (zip) or `.ova` package (tar with
/// `anyos-vm.json` + `machine.vmdk`) as a new stopped machine.
#[tauri::command]
pub async fn import_vm_archive(
    src_path: String,
    name: Option<String>,
) -> Result<MachineOpResult, String> {
    let src = PathBuf::from(src_path.trim());
    if !src.is_file() {
        return Err("That file does not exist.".into());
    }
    let ext = src
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if ext == "ova" {
        return import_ova(&src, name);
    }
    if ext != "anyosvm" && ext != "zip" {
        return Err("Choose an AnyOS machine archive (.anyosvm) or an OVA package (.ova).".into());
    }
    let file = std::fs::File::open(&src).map_err(|e| format!("Could not open the archive: {e}"))?;
    let mut zip = zip::ZipArchive::new(file)
        .map_err(|e| format!("That file is not a readable AnyOS machine archive: {e}"))?;
    let manifest_text = read_zip_json(&mut zip, "manifest.json")?;
    let manifest: ArchiveManifest = serde_json::from_str(&manifest_text)
        .map_err(|e| format!("The archive manifest is invalid: {e}"))?;
    if manifest.schema != 1 || manifest.kind != "anyos-machine-archive" {
        return Err("That archive was made by a newer or different AnyOS version.".into());
    }
    let vm_text = read_zip_json(&mut zip, "vm.json")?;
    let loaded: store::VmRecord = serde_json::from_str(&vm_text)
        .map_err(|e| format!("The machine record in the archive is invalid: {e}"))?;
    let staging = store::downloads_dir().join(format!("import-{}", uuid::Uuid::new_v4().simple()));
    std::fs::create_dir_all(&staging).map_err(|e| e.to_string())?;
    let result: Result<MachineOpResult, String> = (|| {
        let disk_dst = staging.join("disk.qcow2");
        {
            let mut entry = zip
                .by_name("disk.qcow2")
                .map_err(|_| "The archive has no disk.qcow2.".to_string())?;
            let mut out = std::fs::File::create(&disk_dst).map_err(|e| e.to_string())?;
            std::io::copy(&mut entry, &mut out).map_err(|e| e.to_string())?;
            out.flush().map_err(|e| e.to_string())?;
        }
        let seed_dst = if zip.by_name("seed.img").is_ok() {
            let seed_path = staging.join("seed.img");
            let mut entry = zip.by_name("seed.img").map_err(|e| e.to_string())?;
            let mut out = std::fs::File::create(&seed_path).map_err(|e| e.to_string())?;
            std::io::copy(&mut entry, &mut out).map_err(|e| e.to_string())?;
            Some(seed_path)
        } else {
            None
        };
        import_from_parts(loaded, disk_dst, seed_dst, name)
    })();
    let _ = std::fs::remove_dir_all(&staging);
    result
}

fn tar_exe() -> PathBuf {
    let sys = PathBuf::from(r"C:\Windows\System32\tar.exe");
    if sys.is_file() {
        sys
    } else {
        PathBuf::from("tar")
    }
}

fn ovf_xml(rec: &store::VmRecord, disk_bytes: u64) -> String {
    let memory_mb = rec.memory_mb.max(512);
    let cpus = rec.cpus.max(1);
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<Envelope xmlns="http://schemas.dmtf.org/ovf/envelope/1" xmlns:ovf="http://schemas.dmtf.org/ovf/envelope/1" xmlns:rasd="http://schemas.dmtf.org/wbem/wscim/1/cim-schema/2/CIM_ResourceAllocationSettingData">
  <References>
    <File ovf:id="file1" ovf:href="machine.vmdk" ovf:size="{disk_bytes}"/>
  </References>
  <DiskSection>
    <Info>AnyOS virtual disk</Info>
    <Disk ovf:diskId="vmdisk1" ovf:fileRef="file1" ovf:capacity="{cap}" ovf:capacityAllocationUnits="byte" ovf:format="http://www.vmware.com/interfaces/specifications/vmdk.html#streamOptimized"/>
  </DiskSection>
  <NetworkSection>
    <Info>AnyOS network</Info>
    <Network ovf:name="NAT"><Description>QEMU user networking</Description></Network>
  </NetworkSection>
  <VirtualSystem ovf:id="anyos">
    <Info>AnyOS exported machine: {name}</Info>
    <Name>{name}</Name>
    <VirtualHardwareSection>
      <Info>Virtual hardware</Info>
      <Item><rasd:InstanceID>1</rasd:InstanceID><rasd:ResourceType>3</rasd:ResourceType><rasd:VirtualQuantity>{cpus}</rasd:VirtualQuantity></Item>
      <Item><rasd:InstanceID>2</rasd:InstanceID><rasd:ResourceType>4</rasd:ResourceType><rasd:AllocationUnits>MegaBytes</rasd:AllocationUnits><rasd:VirtualQuantity>{memory_mb}</rasd:VirtualQuantity></Item>
      <Item><rasd:InstanceID>3</rasd:InstanceID><rasd:ResourceType>10</rasd:ResourceType><rasd:HostResource>ovf:/disk/vmdisk1</rasd:HostResource></Item>
      <Item><rasd:InstanceID>4</rasd:InstanceID><rasd:ResourceType>10</rasd:ResourceType><rasd:Connection>NAT</rasd:Connection></Item>
    </VirtualHardwareSection>
  </VirtualSystem>
</Envelope>
"#,
        disk_bytes = disk_bytes,
        cap = u64::from(rec.disk_gb.max(1)) * 1024 * 1024 * 1024,
        name = rec
            .name
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;"),
        cpus = cpus,
        memory_mb = memory_mb,
    )
}

/// Export a stopped machine as an OVA (tar containing an OVF descriptor, a
/// stream-optimized VMDK disk and an `anyos-vm.json` record).
#[tauri::command]
pub async fn export_vm_ova(id: String, dest_path: String) -> Result<MachineOpResult, String> {
    let rec = store::load(&id).map_err(|e| e.to_string())?;
    if vm::record_alive(&rec) {
        return Err("Power the machine off first - OVA export needs a consistent disk.".into());
    }
    let disk = store::vm_dir(&id).join("disk.qcow2");
    if !disk.is_file() {
        return Err("This machine's disk image is missing, so it cannot be exported.".into());
    }
    let qemu_img =
        qemu::find_qemu_img().ok_or("The AnyOS engine is not ready. Finish setup first.")?;
    let dest = safe_export_path(&dest_path, "ova")?;
    let staging = store::downloads_dir().join(format!("ova-{}", uuid::Uuid::new_v4().simple()));
    std::fs::create_dir_all(&staging).map_err(|e| e.to_string())?;
    let result: Result<u64, String> = (|| {
        let vmdk = staging.join("machine.vmdk");
        convert_disk(&qemu_img, &disk, &vmdk, "vmdk")?;
        let disk_bytes = std::fs::metadata(&vmdk).map(|m| m.len()).unwrap_or(0);
        std::fs::write(staging.join("machine.ovf"), ovf_xml(&rec, disk_bytes))
            .map_err(|e| e.to_string())?;
        std::fs::write(
            staging.join("anyos-vm.json"),
            serde_json::to_string_pretty(&runtime_record(&rec)).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        let tmp = dest.with_extension("ova.part");
        let out = Command::new(tar_exe())
            .args(["-cf"])
            .arg(&tmp)
            .args(["-C"])
            .arg(&staging)
            .args(["machine.ovf", "machine.vmdk", "anyos-vm.json"])
            .output()
            .map_err(|e| format!("Could not start tar to write the OVA: {e}"))?;
        if !out.status.success() {
            let _ = std::fs::remove_file(&tmp);
            return Err(format!(
                "Could not write the OVA package: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
        if dest.exists() {
            std::fs::remove_file(&dest).map_err(|e| e.to_string())?;
        }
        std::fs::rename(&tmp, &dest).map_err(|e| e.to_string())?;
        std::fs::metadata(&dest)
            .map(|m| m.len())
            .map_err(|e| e.to_string())
    })();
    let _ = std::fs::remove_dir_all(&staging);
    let bytes = result?;
    audit::record(
        "vm.export_ova",
        &format!(
            "Exported {} as OVA {} ({} bytes)",
            rec.name,
            dest.display(),
            bytes
        ),
    );
    Ok(MachineOpResult {
        id,
        name: rec.name,
        message: format!(
            "Exported OVA package ({}) with an OVF descriptor and VMDK disk.",
            format_bytes(bytes)
        ),
        bytes: Some(bytes),
    })
}

fn import_ova(src: &Path, name: Option<String>) -> Result<MachineOpResult, String> {
    let qemu_img =
        qemu::find_qemu_img().ok_or("The AnyOS engine is not ready. Finish setup first.")?;
    let staging =
        store::downloads_dir().join(format!("ova-import-{}", uuid::Uuid::new_v4().simple()));
    std::fs::create_dir_all(&staging).map_err(|e| e.to_string())?;
    let result: Result<MachineOpResult, String> = (|| {
        let list = Command::new(tar_exe())
            .arg("-tf")
            .arg(src)
            .output()
            .map_err(|e| format!("Could not start tar to read the OVA: {e}"))?;
        if !list.status.success() {
            return Err("That file is not a readable tar/OVA package.".into());
        }
        let names: Vec<String> = String::from_utf8_lossy(&list.stdout)
            .lines()
            .map(|l| l.trim().trim_start_matches("./").to_string())
            .filter(|l| !l.is_empty())
            .collect();
        for n in &names {
            if n.contains("..") || n.starts_with('/') || n.starts_with('\\') || n.contains(':') {
                return Err("That OVA contains an unsafe path and was not imported.".into());
            }
        }
        if !names.iter().any(|n| n == "anyos-vm.json") || !names.iter().any(|n| n == "machine.vmdk")
        {
            return Err("Only OVAs exported by AnyOS (with anyos-vm.json and machine.vmdk) can be imported here.".into());
        }
        let extract = Command::new(tar_exe())
            .arg("-xf")
            .arg(src)
            .arg("-C")
            .arg(&staging)
            .args(["anyos-vm.json", "machine.vmdk"])
            .output()
            .map_err(|e| format!("Could not extract the OVA: {e}"))?;
        if !extract.status.success() {
            return Err(format!(
                "Could not extract the OVA: {}",
                String::from_utf8_lossy(&extract.stderr).trim()
            ));
        }
        let raw = std::fs::read_to_string(staging.join("anyos-vm.json"))
            .map_err(|e| format!("Could not read anyos-vm.json: {e}"))?;
        let loaded: store::VmRecord = serde_json::from_str(&raw)
            .map_err(|e| format!("The machine record inside the OVA is invalid: {e}"))?;
        let disk = staging.join("disk.qcow2");
        convert_disk(&qemu_img, &staging.join("machine.vmdk"), &disk, "qcow2")?;
        import_from_parts(loaded, disk, None, name)
    })();
    let _ = std::fs::remove_dir_all(&staging);
    result
}

/// Export a lightweight shareable machine preset (JSON only: no disk, no
/// passwords, no tokens, no MAC address or local paths).
#[tauri::command]
pub fn export_vm_preset(id: String, dest_path: String) -> Result<MachineOpResult, String> {
    let rec = store::load(&id).map_err(|e| e.to_string())?;
    if rec.builder {
        return Err("The AnyOS Builder machine is managed by anyos-build.".into());
    }
    if rec.source_kind == "iso" {
        return Err(
            "ISO installer machines cannot be recreated from a preset alone because the installer image is needed. Export a machine archive or OVA instead.".into(),
        );
    }
    let dest = safe_export_path(&dest_path, "json")?;
    let preset = VmPreset {
        schema: 1,
        kind: "anyos-vm-preset".into(),
        name: rec.name.clone(),
        description: format!(
            "{} with {} GB RAM, {} vCPU, {} GB disk",
            rec.distro_name,
            rec.memory_mb / 1024,
            rec.cpus,
            rec.disk_gb
        ),
        distro_id: rec.distro_id.clone(),
        distro_name: rec.distro_name.clone(),
        source_kind: rec.source_kind.clone(),
        memory_mb: rec.memory_mb,
        cpus: rec.cpus,
        disk_gb: rec.disk_gb,
        firmware: rec.firmware.clone(),
        network_model: rec.network_model.clone(),
        usb_enabled: rec.usb_enabled,
        perf_mode: rec.perf_mode.clone(),
        role: rec.role.clone(),
        port_forwards: rec.port_forwards.clone(),
    };
    let text = serde_json::to_string_pretty(&preset).map_err(|e| e.to_string())?;
    std::fs::write(&dest, text).map_err(|e| e.to_string())?;
    let bytes = std::fs::metadata(&dest).map(|m| m.len()).unwrap_or(0);
    let message = format!(
        "Exported preset for {} - share it to recreate the machine shape without any disk or personal data.",
        rec.name
    );
    audit::record(
        "vm.export_preset",
        &format!("Exported preset for {} ({} bytes)", rec.name, bytes),
    );
    Ok(MachineOpResult {
        id,
        name: rec.name,
        message,
        bytes: Some(bytes),
    })
}

fn read_preset_file(path: &str) -> Result<VmPreset, String> {
    let raw = std::fs::read_to_string(path.trim())
        .map_err(|e| format!("Could not read the preset file: {e}"))?;
    let preset: VmPreset = serde_json::from_str(&raw)
        .map_err(|e| format!("That file is not an AnyOS machine preset: {e}"))?;
    if preset.schema != 1 || preset.kind != "anyos-vm-preset" {
        return Err("That preset was made by a newer or different AnyOS version.".into());
    }
    if preset.name.trim().is_empty() || preset.distro_id.trim().is_empty() {
        return Err("The preset is missing the machine or distro name.".into());
    }
    if !matches!(preset.source_kind.as_str(), "workbench" | "cloud" | "iso") {
        return Err("The preset has an unknown machine source.".into());
    }
    Ok(preset)
}

/// Read and validate a machine preset before showing it to the person.
#[tauri::command]
pub fn read_vm_preset(path: String) -> Result<VmPreset, String> {
    read_preset_file(&path)
}

/// Create a new machine from a shared preset. Only Workbench and cloud-image
/// presets can be created automatically because their base image lives in the
/// image cache; ISO installers still need the installer ISO.
#[tauri::command]
pub fn create_vm_from_preset(
    preset: VmPreset,
    name: Option<String>,
) -> Result<MachineOpResult, String> {
    if preset.schema != 1 || preset.kind != "anyos-vm-preset" {
        return Err("That preset was made by a newer or different AnyOS version.".into());
    }
    if !matches!(preset.source_kind.as_str(), "workbench" | "cloud") {
        return Err("Only Workbench and cloud-image presets can be created here. ISO installers need their installer image from the Catalog.".into());
    }
    let machine_name = valid_name(name.as_deref().unwrap_or(&preset.name))?;
    let memory_mb = if preset.source_kind == "workbench" {
        preset.memory_mb.clamp(1024, 65_536)
    } else {
        preset.memory_mb.clamp(512, 65_536)
    };
    let disk_gb = preset.disk_gb.clamp(8, 512);
    let cloud_image = if preset.source_kind == "workbench" {
        if !store::workbench_image().is_file() {
            return Err(
                "AnyOS Workbench is not installed yet. Finish setup before using this preset."
                    .into(),
            );
        }
        None
    } else {
        let catalog_list = catalog::get_catalog();
        let Some(distro) = catalog_list
            .iter()
            .find(|d| d.id == preset.distro_id)
            .or_else(|| {
                catalog_list
                    .iter()
                    .find(|d| d.name.eq_ignore_ascii_case(&preset.distro_name))
            })
        else {
            return Err(
                "This preset refers to a distro that is not in the AnyOS catalog on this PC."
                    .into(),
            );
        };
        let cached = store::images_dir().join(&distro.filename);
        if !cached.is_file() {
            return Err(format!(
                "Download {} from the Catalog first - this preset needs its cloud image.",
                distro.name
            ));
        }
        Some(cached.display().to_string())
    };
    let req = vm::CreateVmRequest {
        name: machine_name.clone(),
        distro_id: preset.distro_id.clone(),
        distro_name: preset.distro_name.clone(),
        memory_mb,
        cpus: preset.cpus.clamp(1, 64),
        disk_gb,
        source_kind: preset.source_kind.clone(),
        iso_path: None,
        cloud_image,
        profile: None,
        firmware: Some(preset.firmware.clone()),
    };
    let mut rec = vm::create_vm_inner(req)?;
    rec.network_model = vm::network_model_mode(&preset.network_model).to_string();
    rec.usb_enabled = preset.usb_enabled;
    rec.perf_mode = store::normalized_perf_mode(&preset.perf_mode).to_string();
    rec.role = preset
        .role
        .clone()
        .filter(|r| crate::onboarding::valid_role(r));
    if !preset.port_forwards.is_empty() {
        rec.port_forwards = preset
            .port_forwards
            .iter()
            .filter(|p| p.guest_port != 0 && p.host_port != 0)
            .take(32)
            .cloned()
            .collect();
    }
    store::save(&rec).map_err(|e| e.to_string())?;
    audit::record(
        "vm.create_preset",
        &format!("Created {} from a shared preset", machine_name),
    );
    Ok(MachineOpResult {
        id: rec.id,
        name: machine_name.clone(),
        message: format!("Created {machine_name} from the preset. Start it when ready."),
        bytes: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_record() -> store::VmRecord {
        serde_json::from_str(
            r#"{
              "id":"11111111-1111-1111-1111-111111111111","name":"Demo","distro_id":"anyos-workbench",
              "distro_name":"AnyOS Workbench","memory_mb":2048,"cpus":2,"disk_gb":40,
              "created_at":"2026-01-01T00:00:00Z","source_kind":"workbench","iso_path":null,
              "cloud_image":null,"seed_path":null,"vnc_display":50,"ssh_port":2222,
              "agent_port":7788,"monitor_port":4444,"agent_token":"secret","guest_password":"pw",
              "pid":42,"pid_start":99,"suspended":true,"gpu_note":"hello","disk_grow_pending":true
            }"#,
        )
        .unwrap()
    }

    #[test]
    fn archive_manifest_roundtrips_and_runtime_fields_are_cleared() {
        let rec = sample_record();
        let clean = runtime_record(&rec);
        assert_eq!(clean.pid, 0);
        assert_eq!(clean.pid_start, 0);
        assert!(!clean.suspended);
        assert!(clean.gpu_note.is_none());
        let manifest = manifest_for(&clean, 1234, true);
        let text = serde_json::to_string(&manifest).unwrap();
        let back: ArchiveManifest = serde_json::from_str(&text).unwrap();
        assert_eq!(back.schema, 1);
        assert_eq!(back.kind, "anyos-machine-archive");
        assert_eq!(back.disk_bytes, 1234);
        assert!(back.has_seed);
    }

    #[test]
    fn preset_rejects_wrong_schema_and_unsafe_name() {
        let raw = r#"{"schema":2,"kind":"anyos-vm-preset","name":"x","description":"","distro_id":"anyos-workbench","distro_name":"AnyOS Workbench","source_kind":"workbench","memory_mb":2048,"cpus":2,"disk_gb":40}"#;
        let p: VmPreset = serde_json::from_str(raw).unwrap();
        assert_ne!(p.schema, 1);
        assert!(valid_name("").is_err());
        assert!(valid_name("   ").is_err());
        assert!(valid_name("bad\nname").is_err());
        assert_eq!(valid_name("  My PC  ").unwrap(), "My PC");
    }

    #[test]
    fn ovf_escapes_the_machine_name_and_contains_disk_reference() {
        let mut rec = sample_record();
        rec.name = "A & B <PC>".into();
        let xml = ovf_xml(&rec, 2048);
        assert!(xml.contains("A &amp; B &lt;PC&gt;"));
        assert!(xml.contains("machine.vmdk"));
        assert!(xml.contains("streamOptimized"));
        assert!(xml.contains("MegaBytes"));
    }
}
