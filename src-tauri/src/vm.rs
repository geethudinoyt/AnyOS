use crate::{keys, qemu, seed, settings, store, vnc, AppState};
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use tauri::State;

/// Every machine gets an Intel HDA controller and duplex codec. HDA is driven
/// out of the box by Linux (snd_hda_intel), Windows and BSD guests. DirectSound
/// is QEMU's reliable real-time backend on Windows; if it cannot start, the VM
/// launch loop retries the same acceleration mode without audio instead of
/// leaving the person unable to open their machine.
const QEMU_AUDIO_ARGS: [&str; 6] = [
    "-audiodev",
    "dsound,id=snd0",
    "-device",
    "intel-hda",
    "-device",
    "hda-duplex,audiodev=snd0",
];

/// Runs inside an apt-based desktop guest after boot. Older Workbench images
/// (0.3.0 and earlier) had no sound server because they were built without
/// recommends, so this installs PulseAudio on first use if needed. It then
/// unmutes both layers: QEMU's HDA mixer powers on muted at 0%, and
/// PulseAudio's default sink inherits that mute until set explicitly.
const AUDIO_SETUP_SCRIPT: &str = r#"set -e
need_pkg=0
for b in pulseaudio pactl amixer; do
  if ! command -v "$b" >/dev/null 2>&1; then need_pkg=1; fi
done
if [ "$need_pkg" = 1 ]; then
  if ! command -v apt-get >/dev/null 2>&1; then
    echo ANYOS_AUDIO_DONE
    exit 0
  fi
  sudo -n env DEBIAN_FRONTEND=noninteractive apt-get update -qq >/dev/null 2>&1 || true
  if ! sudo -n env DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends pulseaudio pulseaudio-utils alsa-utils >/dev/null 2>&1; then
    echo ANYOS_AUDIO_DONE
    exit 0
  fi
fi
for c in 0 1 2; do
  if command -v amixer >/dev/null 2>&1; then
    amixer -c "$c" sset Master 75% unmute >/dev/null 2>&1 || true
  fi
done
if command -v pulseaudio >/dev/null 2>&1; then
  uid=$(id -u)
  if [ -d "/run/user/$uid" ]; then
    export XDG_RUNTIME_DIR="/run/user/$uid"
    if command -v systemctl >/dev/null 2>&1; then
      systemctl --user start pulseaudio.socket >/dev/null 2>&1 || true
      systemctl --user start pulseaudio.service >/dev/null 2>&1 || true
    fi
  else
    export XDG_RUNTIME_DIR="/tmp/anyos-runtime-$uid"
    mkdir -p "$XDG_RUNTIME_DIR"
    chmod 700 "$XDG_RUNTIME_DIR"
  fi
  pulseaudio --check >/dev/null 2>&1 || pulseaudio --daemonize=yes --exit-idle-time=-1 >/dev/null 2>&1 || true
  i=0
  while [ "$i" -lt 10 ]; do
    if command -v pactl >/dev/null 2>&1 && pactl info >/dev/null 2>&1; then
      pactl set-sink-mute @DEFAULT_SINK@ 0 >/dev/null 2>&1 || true
      pactl set-sink-volume @DEFAULT_SINK@ 75% >/dev/null 2>&1 || true
      break
    fi
    i=$((i + 1))
    sleep 1
  done
fi
echo ANYOS_AUDIO_READY
"#;

/// Runs inside an apt-based desktop guest after boot. Adds a swap file once so
/// a memory spike (compiling, a browser with many tabs) does not get killed by
/// the OOM killer, which is what happened on the old 3.8 GiB swap-less VM.
const SWAP_SETUP_SCRIPT: &str = r#"set -e
PATH="$PATH:/usr/sbin:/sbin"
if swapon --show --noheadings 2>/dev/null | grep -q .; then
  echo ANYOS_SWAP_OK
  exit 0
fi
sudo -n rm -f /swapfile 2>/dev/null || true
avail_kb=$(df -Pk / | awk 'NR==2 {print $4}')
size_gb=2
if [ "${avail_kb:-0}" -lt 6291456 ]; then size_gb=1; fi
if ! sudo -n fallocate -l "${size_gb}G" /swapfile 2>/dev/null; then
  sudo -n dd if=/dev/zero of=/swapfile bs=1M count=$((size_gb * 1024)) status=none
fi
sudo -n chmod 600 /swapfile
sudo -n mkswap /swapfile >/dev/null
sudo -n swapon /swapfile
grep -q '^/swapfile ' /etc/fstab 2>/dev/null || echo '/swapfile none swap sw 0 0' | sudo -n tee -a /etc/fstab >/dev/null
echo ANYOS_SWAP_OK
"#;

/// Runs after a stopped machine's disk was enlarged with qemu-img resize.
/// Grows the root partition/filesystem so the extra virtual disk is usable.
const DISK_GROW_SCRIPT: &str = r#"set -e
PATH="$PATH:/usr/sbin:/sbin"
src=$(findmnt -n -o SOURCE / 2>/dev/null || true)
fstype=$(findmnt -n -o FSTYPE / 2>/dev/null || true)
if command -v growpart >/dev/null 2>&1 && echo "$src" | grep -qE '^/dev/(vd|sd)[a-z]+[0-9]+$|^/dev/nvme[0-9]+n[0-9]+p[0-9]+$'; then
  case "$src" in
    /dev/nvme*) disk=$(echo "$src" | sed -E 's/p[0-9]+$//') ;;
    *) disk=$(echo "$src" | sed -E 's/[0-9]+$//') ;;
  esac
  part=$(echo "$src" | grep -oE '[0-9]+$')
  sudo -n growpart "$disk" "$part" >/dev/null 2>&1 || true
fi
# LVM roots: make the backing PV(s) use the new space and grow the LV + filesystem.
if command -v pvresize >/dev/null 2>&1 && command -v lvextend >/dev/null 2>&1 && echo "$src" | grep -q '/dev/mapper/'; then
  for pv in $(sudo -n pvs --noheadings -o pv_name 2>/dev/null); do sudo -n pvresize "$pv" >/dev/null 2>&1 || true; done
  sudo -n lvextend -r -l +100%FREE "$src" >/dev/null 2>&1 || true
fi
case "$fstype" in
  ext2|ext3|ext4)
    if command -v resize2fs >/dev/null 2>&1; then sudo -n resize2fs "$src" >/dev/null 2>&1 || true; fi
    ;;
  xfs)
    if command -v xfs_growfs >/dev/null 2>&1; then sudo -n xfs_growfs / >/dev/null 2>&1 || true; fi
    ;;
  btrfs)
    if command -v btrfs >/dev/null 2>&1; then sudo -n btrfs filesystem resize max / >/dev/null 2>&1 || true; fi
    ;;
esac
df -h / | tail -1
df -Pk / | awk 'NR==2 {print "ANYOS_DISK_KB=" $2 " " $3 " " $4}'
echo ANYOS_DISK_OK
"#;

/// The system disk is attached with an explicit QEMU block id so a running
/// machine's virtual disk can be grown live through the monitor with
/// `block_resize disk0 <size>`.
pub(crate) const QEMU_DISK_DEVICE: &str = "virtio-blk-pci,drive=disk0";

pub(crate) fn disk_drive_option(disk_opt: &str) -> String {
    format!(
        "if=none,id=disk0,file={disk_opt},format=qcow2,cache=writeback,discard=unmap,detect-zeroes=unmap"
    )
}

fn wants_apt_helpers(rec: &store::VmRecord) -> bool {
    let hay = format!("{} {}", rec.distro_id, rec.distro_name).to_lowercase();
    [
        "workbench",
        "ubuntu",
        "debian",
        "mint",
        "kali",
        "pop",
        "zorin",
    ]
    .iter()
    .any(|name| hay.contains(name))
}

/// Grow the default Workbench machine's RAM and vCPU once, the first time it
/// starts after upgrading from the old 4 GB / 4 vCPU defaults. Never shrinks
/// and never touches custom machines.
fn auto_tune_workbench_record(rec: &mut store::VmRecord) -> bool {
    if rec.source_kind != "workbench" || rec.auto_tuned {
        return false;
    }
    let recommended = qemu::recommended_resources();
    rec.memory_mb = rec.memory_mb.max(recommended.memory_mb);
    rec.cpus = rec.cpus.max(recommended.cpus);
    rec.auto_tuned = true;
    true
}

#[derive(Serialize, Clone)]
pub struct VmView {
    #[serde(flatten)]
    pub record: store::VmRecord,
    pub running: bool,
    pub ws_port: Option<u16>,
    /// The emulator process disappeared without a normal stop (item #100).
    pub crashed: bool,
}

/// A non-builder machine is crashed when its record still carries an emulator
/// pid but that process is gone. A normal stop clears the pid, so the two
/// states cannot be confused.
pub fn machine_crashed(rec: &store::VmRecord, running: bool) -> bool {
    !running && rec.pid != 0 && !rec.builder
}

#[derive(Serialize, Clone, Debug)]
pub struct CrashReport {
    pub vm_id: String,
    pub name: String,
    pub distro_name: String,
    pub crashed: bool,
    pub disk_present: bool,
    pub emulator_pid: u32,
    pub start_log_path: String,
    pub console_log_path: String,
    pub start_log_tail: String,
    pub console_log_tail: String,
    pub summary: String,
}

/// Is a machine this app spawned still running? `try_wait` reaps the child the
/// moment it exits, so a powered-off guest cannot linger in the map and make
/// the UI (or the display) believe it is alive.
fn child_running(state: &AppState, id: &str) -> bool {
    let mut children = state.children.lock().unwrap();
    if let Some(child) = children.get_mut(id) {
        return match child.try_wait() {
            Ok(Some(_)) => {
                children.remove(id);
                false
            }
            Ok(None) => true,
            Err(_) => false,
        };
    }
    false
}

fn view(rec: store::VmRecord, state: &AppState) -> VmView {
    let running = child_running(state, &rec.id) || record_alive(&rec);
    let crashed = machine_crashed(&rec, running);
    let ws_port = state.ws_ports.lock().unwrap().get(&rec.id).map(|b| b.port);
    VmView {
        record: rec,
        running,
        ws_port,
        crashed,
    }
}

/// Is the QEMU process for this machine still there?
///
/// Checking the pid matters: the HMP socket accepts one client at a time, and
/// the sync loop plus the UI were probing it often enough that a connect could
/// be refused — which made a suspended machine look dead and a resume do
/// nothing. A process handle cannot be raced.
/// The process creation time (Windows FILETIME) for a pid, or None when the
/// process is gone. Used as the identity behind a pid.
#[cfg(target_os = "windows")]
fn process_created(pid: u32) -> Option<u64> {
    #[repr(C)]
    struct FileTime {
        low: u32,
        high: u32,
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut core::ffi::c_void;
        fn GetProcessTimes(
            handle: *mut core::ffi::c_void,
            creation: *mut FileTime,
            exit: *mut FileTime,
            kernel: *mut FileTime,
            user: *mut FileTime,
        ) -> i32;
        fn GetExitCodeProcess(handle: *mut core::ffi::c_void, code: *mut u32) -> i32;
        fn CloseHandle(handle: *mut core::ffi::c_void) -> i32;
    }
    const SYNCHRONIZE: u32 = 0x0010_0000;
    const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
    const STILL_ACTIVE: u32 = 259;
    let handle = unsafe { OpenProcess(SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if handle.is_null() {
        return None;
    }
    let mut created = FileTime { low: 0, high: 0 };
    let mut exit = FileTime { low: 0, high: 0 };
    let mut kernel = FileTime { low: 0, high: 0 };
    let mut user = FileTime { low: 0, high: 0 };
    let ok = unsafe { GetProcessTimes(handle, &mut created, &mut exit, &mut kernel, &mut user) };
    let mut code = 0u32;
    let running = unsafe { GetExitCodeProcess(handle, &mut code) };
    unsafe {
        CloseHandle(handle);
    }
    if ok == 0 || running == 0 || code != STILL_ACTIVE {
        return None;
    }
    Some(((created.high as u64) << 32) | created.low as u64)
}

/// Creation time for the emulator we are about to hand out.
#[cfg(target_os = "windows")]
pub fn process_start_time(child: &std::process::Child) -> u64 {
    process_created(child.id()).unwrap_or(0)
}

#[cfg(not(target_os = "windows"))]
pub fn process_start_time(_child: &std::process::Child) -> u64 {
    0
}

#[cfg(not(target_os = "windows"))]
fn process_created(_pid: u32) -> Option<u64> {
    None
}

/// Creation time for an already-running process id (0 when unavailable).
pub(crate) fn process_start_time_for_pid(pid: u32) -> u64 {
    #[cfg(target_os = "windows")]
    {
        process_created(pid).unwrap_or(0)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = pid;
        0
    }
}

/// True when this machine's emulator is running, by pid when we know it and by
/// monitor port for records written before pids were stored.
pub(crate) fn record_alive(rec: &store::VmRecord) -> bool {
    if rec.pid != 0 && rec.pid_start != 0 {
        return process_created(rec.pid) == Some(rec.pid_start);
    }
    // Older records have a pid but no creation time; a pid alone can be
    // recycled, so fall back to the monitor port instead of trusting it.
    rec.monitor_port != 0 && monitor_alive(rec.monitor_port)
}

/// Liveness for background work that only kept the port and pid.
pub(crate) fn machine_alive(monitor_port: u16, pid: u32, pid_start: u64) -> bool {
    if pid != 0 && pid_start != 0 {
        return process_created(pid) == Some(pid_start);
    }
    monitor_port != 0 && monitor_alive(monitor_port)
}

/// QEMU listens on its HMP monitor port for exactly as long as it lives, so a
/// successful connect is a reliable fallback liveness check.
pub(crate) fn monitor_alive(port: u16) -> bool {
    std::net::TcpStream::connect_timeout(
        &std::net::SocketAddr::from(([127, 0, 0, 1], port)),
        std::time::Duration::from_millis(300),
    )
    .is_ok()
}

/// Send one HMP command. The reply is read so QEMU has actually processed it
/// before the socket closes — writing and closing immediately loses commands.
pub(crate) fn hmp(port: u16, cmd: &str) -> bool {
    !hmp_read(port, cmd).is_empty()
}

/// Run an HMP command and return whatever QEMU answers.
///
/// The monitor prints its banner and prompt the moment you connect, so reading
/// until the first "(qemu) " would return before the command ran. This drains
/// the socket until it goes quiet instead.
pub(crate) fn hmp_read(port: u16, cmd: &str) -> String {
    hmp_read_for(port, cmd, std::time::Duration::from_millis(2500))
}

/// Same, for commands that take their time: `savevm` writes the whole RAM
/// image to the disk before it answers, which is tens of seconds on a 4 GB
/// machine and would otherwise look like a failure.
pub(crate) fn hmp_read_for(port: u16, cmd: &str, limit: std::time::Duration) -> String {
    use std::io::Read;
    let Ok(mut s) = TcpStream::connect(("127.0.0.1", port)) else {
        return String::new();
    };
    let _ = s.set_read_timeout(Some(std::time::Duration::from_millis(120)));
    let _ = s.write_all(format!("{cmd}\n").as_bytes());
    let _ = s.flush();

    let started = std::time::Instant::now();
    let mut last_data = std::time::Instant::now();
    let mut buf = Vec::new();
    let mut chunk = [0u8; 2048];
    loop {
        match s.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                buf.extend_from_slice(&chunk[..n]);
                last_data = std::time::Instant::now();
            }
            Err(e)
                if e.kind() == std::io::ErrorKind::WouldBlock
                    || e.kind() == std::io::ErrorKind::TimedOut =>
            {
                if last_data.elapsed() > std::time::Duration::from_millis(160)
                    || started.elapsed() > limit
                {
                    break;
                }
            }
            Err(_) => break,
        }
    }
    String::from_utf8_lossy(&buf).to_string()
}

/// Pause a machine's vCPUs and remember that it can be resumed. The record is
/// only marked suspended once QEMU confirms it, so a dropped monitor command
/// cannot leave the UI claiming a state the machine is not in.
fn suspend_record(rec: &store::VmRecord) -> bool {
    if !record_alive(rec) {
        return false;
    }
    // A GL window lives on the desktop outside the app: hide it before the
    // app goes away so a paused machine does not leave a floating screen.
    if rec.use_gl {
        qemu::hide_gl_window(&rec.name);
    }
    for _ in 0..3 {
        hmp(rec.monitor_port, "stop");
        std::thread::sleep(std::time::Duration::from_millis(80));
        if hmp_read(rec.monitor_port, "info status").contains("paused") {
            let mut updated = rec.clone();
            updated.suspended = true;
            let _ = store::save(&updated);
            return true;
        }
    }
    false
}

/// Wake a paused machine up, and prove it woke.
fn resume_record(rec: &store::VmRecord) -> bool {
    if !record_alive(rec) {
        return false;
    }
    for _ in 0..3 {
        hmp(rec.monitor_port, "cont");
        std::thread::sleep(std::time::Duration::from_millis(80));
        if hmp_read(rec.monitor_port, "info status").contains("running") {
            let mut updated = rec.clone();
            updated.suspended = false;
            updated.suspend_reason = None;
            let _ = store::save(&updated);
            return true;
        }
    }
    false
}

/// Pause a running machine on behalf of the power watcher and remember why
/// ("idle" or "battery"), so only automatic pauses are resumed automatically.
pub(crate) fn suspend_with_reason(rec: &store::VmRecord, reason: &str) -> bool {
    if rec.suspended {
        return true;
    }
    if !suspend_record(rec) {
        return false;
    }
    if let Ok(mut updated) = store::load(&rec.id) {
        updated.suspended = true;
        updated.suspend_reason = Some(reason.to_string());
        let _ = store::save(&updated);
    }
    true
}

/// Wake a machine the power watcher paused and forget the automatic reason.
pub(crate) fn resume_auto_suspended(rec: &store::VmRecord) -> bool {
    if !record_alive(rec) {
        return false;
    }
    if !resume_record(rec) {
        return false;
    }
    if let Ok(mut updated) = store::load(&rec.id) {
        updated.suspended = false;
        updated.suspend_reason = None;
        let _ = store::save(&updated);
    }
    true
}

/// Pause every running machine. Called when the app closes so the next launch
/// comes back to a running desktop instead of a cold boot.
pub fn suspend_all() {
    for rec in store::list() {
        // The headless builder belongs to anyos-build. Closing the desktop app
        // must never pause an agent's build.
        if rec.suspended || rec.builder {
            continue;
        }
        if rec.monitor_port != 0 && record_alive(&rec) {
            suspend_record(&rec);
        }
    }
}

#[tauri::command]
pub fn suspend_vm(id: String) -> Result<(), String> {
    let rec = store::load(&id).map_err(|e| e.to_string())?;
    suspend_record(&rec);
    Ok(())
}

#[tauri::command]
pub fn resume_vm(id: String) -> Result<(), String> {
    let rec = store::load(&id).map_err(|e| e.to_string())?;
    if rec.suspended {
        resume_record(&rec);
    }
    Ok(())
}

#[tauri::command]
pub fn list_vms(state: State<'_, AppState>) -> Vec<VmView> {
    store::list().into_iter().map(|r| view(r, &state)).collect()
}

#[tauri::command]
pub fn get_vm(state: State<'_, AppState>, id: String) -> Result<VmView, String> {
    let rec = store::load(&id).map_err(|e| e.to_string())?;
    Ok(view(rec, &state))
}

#[tauri::command]
pub fn vm_status(state: State<'_, AppState>, id: String) -> Result<VmView, String> {
    let rec = store::load(&id).map_err(|e| e.to_string())?;
    Ok(view(rec, &state))
}

#[derive(Deserialize)]
pub struct CreateVmRequest {
    pub name: String,
    pub distro_id: String,
    pub distro_name: String,
    pub memory_mb: u32,
    pub cpus: u32,
    pub disk_gb: u32,
    pub source_kind: String,
    pub iso_path: Option<String>,
    pub cloud_image: Option<String>,
    /// Starter kit to install after the first boot.
    #[serde(default)]
    pub profile: Option<String>,
    /// Optional firmware override for installer media: "uefi" boots with the
    /// engine's OVMF firmware instead of SeaBIOS.
    #[serde(default)]
    pub firmware: Option<String>,
}

/// Canonical firmware mode for a machine record: "uefi" or "" (SeaBIOS).
pub fn firmware_mode(raw: &str) -> String {
    if raw.trim().eq_ignore_ascii_case("uefi") {
        "uefi".to_string()
    } else {
        String::new()
    }
}

/// A fresh locally administered MAC in QEMU's 52:54:00 range.
pub fn new_mac_address() -> String {
    let b = uuid::Uuid::new_v4();
    let bytes = b.as_bytes();
    format!(
        "52:54:00:{:02x}:{:02x}:{:02x}",
        bytes[0], bytes[1], bytes[2]
    )
}

/// Normalize a user-entered MAC address to lowercase colon form. Accepts
/// colon-, hyphen- or dot-separated hex pairs; rejects multicast, broadcast
/// and all-zero addresses (they cannot be used by a guest NIC).
pub fn normalize_mac(raw: &str) -> Result<String, String> {
    let compact: String = raw
        .trim()
        .chars()
        .filter(|c| *c != ':' && *c != '-' && *c != '.')
        .collect();
    if compact.len() != 12 || !compact.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(
            "Enter a MAC address as six hexadecimal pairs, for example 52:54:00:12:34:56.".into(),
        );
    }
    let octets: Vec<u8> = (0..6)
        .map(|i| u8::from_str_radix(&compact[i * 2..i * 2 + 2], 16).unwrap_or(0))
        .collect();
    if octets[0] & 1 == 1 {
        return Err(
            "That MAC address is multicast; the first byte must be even (for example 52).".into(),
        );
    }
    if octets.iter().all(|b| *b == 0) {
        return Err("The all-zero MAC address cannot be used for a network adapter.".into());
    }
    Ok(octets
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<Vec<_>>()
        .join(":"))
}

/// Canonical network adapter model: "virtio" (default) or "e1000e".
pub fn network_model_mode(raw: &str) -> String {
    if raw.trim().eq_ignore_ascii_case("e1000e") {
        "e1000e".to_string()
    } else {
        "virtio".to_string()
    }
}

/// The QEMU device argument for the machine's NIC: the selected model plus
/// the stored hardware address when there is one.
pub fn nic_device_option(rec: &store::VmRecord) -> String {
    let device = if network_model_mode(&rec.network_model) == "e1000e" {
        "e1000e"
    } else {
        "virtio-net-pci"
    };
    let mac = rec.mac_address.trim();
    if mac.is_empty() {
        format!("{device},netdev=n0")
    } else {
        format!("{device},netdev=n0,mac={mac}")
    }
}

fn host_timezone() -> Option<String> {
    match iana_time_zone::get_timezone() {
        Ok(tz) if !tz.is_empty() && tz != "Etc/Unknown" => Some(tz),
        _ => None,
    }
}

fn user_data(
    ssh_key: Option<&str>,
    timezone: Option<&str>,
    user: &str,
    password: &str,
    cpus: u32,
) -> String {
    let mut s = String::from("#cloud-config\nhostname: anyos\nmanage_etc_hosts: true\n");

    // __USER__ / __PASS__ are substituted at the end so the shell fragments
    // below can stay readable raw strings.
    s.push_str(
        r#"users:
  - name: __USER__
    gecos: AnyOS
    groups: [adm, sudo]
    sudo: "ALL=(ALL) NOPASSWD:ALL"
    shell: /bin/bash
    lock_passwd: false
"#,
    );

    if let Some(key) = ssh_key {
        s.push_str("    ssh_authorized_keys:\n");
        s.push_str(&format!("      - {key}\n"));
    }

    s.push_str(
        r#"ssh_pwauth: true
chpasswd:
  expire: false
  users:
    - {name: __USER__, password: __PASS__, type: text}
write_files:
  # Deliberately no /etc/gdm3/custom.conf here: that file is a dpkg conffile,
  # and creating it before gdm3 is installed makes dpkg stop at a conffile
  # prompt, leaving gdm3 half-configured (no gdm user, no display-manager
  # link) so the desktop never starts. Autologin is applied in runcmd instead,
  # and only once the file actually exists.
  #
  # A desktop that dims or blanks while you read it looks broken inside an
  # app window, and it is impossible to wake over a remote display.
  - path: /etc/dconf/db/local.d/00-anyos-display
    permissions: "0644"
    content: |
      [org/gnome/desktop/session]
      idle-delay=uint32 0

      [org/gnome/settings-daemon/plugins/power]
      sleep-inactive-ac-type='nothing'
      sleep-inactive-battery-type='nothing'
      idle-dim=false

      [org/gnome/desktop/screensaver]
      lock-enabled=false
      idle-activation-enabled=false

      [org/gnome/desktop/interface]
      enable-animations=false
  - path: /etc/environment.d/90-anyos-performance.conf
    permissions: "0644"
    content: |
      # llvmpipe is the renderer until a GL presenter lands, so give it every
      # core the machine has instead of the default four.
      LP_NUM_THREADS=__CPUS__
      MESA_GLTHREAD=true
      # Mesa keeps its shader cache between runs when told where to put it, so
      # a second launch of Blender/FreeCAD does not recompile from scratch.
      MESA_SHADER_CACHE_DIR=/var/tmp/anyos-shader-cache
      MESA_SHADER_CACHE_MAX_SIZE=2G
  - path: /etc/sysctl.d/90-anyos-performance.conf
    permissions: "0644"
    content: |
      # Real-world workloads, not a server: keep the page cache for the app that
      # is open instead of flushing it every few seconds, and give the tools
      # that map big files (Blender, IDEs, linkers) room to do it.
      vm.swappiness=10
      vm.dirty_background_bytes=67108864
      vm.dirty_bytes=536870912
      vm.max_map_count=1048576
      fs.inotify.max_user_watches=524288
      fs.inotify.max_user_instances=2048
  - path: /etc/udev/rules.d/60-anyos-io.rules
    permissions: "0644"
    content: |
      # The disk is virtio, so there is no seek penalty to optimise for.
      ACTION=="add|change", KERNEL=="vd*", ATTR{queue/scheduler}="none"
      ACTION=="add|change", KERNEL=="vd*", ATTR{queue/nr_requests}="1024"
      ACTION=="add|change", KERNEL=="vd*", ATTR{queue/read_ahead_kb}="512"
  - path: /etc/dconf/db/gdm.d/00-anyos-display
    permissions: "0644"
    content: |
      [org/gnome/desktop/session]
      idle-delay=uint32 0

      [org/gnome/settings-daemon/plugins/power]
      sleep-inactive-ac-type='nothing'
      sleep-inactive-battery-type='nothing'
      idle-dim=false

      [org/gnome/desktop/screensaver]
      lock-enabled=false
      idle-activation-enabled=false
runcmd:
"#,
    );

    // A clock five hours off is the fastest way to break the illusion that
    // this is your own machine, so give the guest the host's zone. Windows
    // reports CLDR names, and several of those are legacy aliases that
    // current tzdata no longer ships -- India comes back as Asia/Calcutta
    // while Ubuntu only has Asia/Kolkata. tzdata.zi lists links as
    // `L <target> <alias>`, so resolve any alias from the guest's own table
    // instead of shipping a mapping that ages badly.
    if let Some(tz) = timezone {
        s.push_str(&format!(
            r#"  - |
    tz="{tz}"
    if [ ! -e "/usr/share/zoneinfo/$tz" ]; then
      link=$(awk -v n="$tz" 'tolower($1)=="l" && $3==n {{print $2; exit}}' /usr/share/zoneinfo/tzdata.zi)
      [ -n "$link" ] && tz="$link"
    fi
    [ -n "$tz" ] && timedatectl set-timezone "$tz" || true
"#
        ));
    }

    s.push_str(
        r#"  - |
    # A one-user VM should never stop at a login prompt, but only touch this
    # conffile if the package that owns it is actually installed.
    conf=/etc/gdm3/custom.conf
    if [ -f "$conf" ]; then
      sed -i 's/^#\?AutomaticLoginEnable=.*/AutomaticLoginEnable=true/; s/^#\?AutomaticLogin=.*/AutomaticLogin=__USER__/' "$conf"
      grep -q '^AutomaticLoginEnable=' "$conf" || sed -i '/^\[daemon\]/a AutomaticLoginEnable=true\nAutomaticLogin=__USER__' "$conf"
    fi
  - |
    # Ubuntu's cloud image ships systemd-networkd-wait-online. As soon as a
    # desktop install pulls in NetworkManager, netplan renders to NM and
    # networkd manages nothing -- but the unit still waits, blocks
    # multi-user.target for 120 s and hides the desktop behind a boot log.
    systemctl mask --now systemd-networkd-wait-online.service || true
  - [sh, -c, "dconf update || true"]
  - [sh, -c, "su - __USER__ -c 'mkdir -p ~/.config && touch ~/.config/gnome-initial-setup-done && xdg-user-dirs-update' || true"]
  - |
    # On Workbench (Xfce/LightDM) make sure autologin starts after cloud-init
    # has finished creating the account. Harmless on GNOME images.
    if systemctl is-enabled lightdm >/dev/null 2>&1; then systemctl restart lightdm >/dev/null 2>&1 || true; fi
  - |
    # Rootless Podman needs a subordinate UID/GID range for the account. New
    # Workbench images ship Podman and uidmap; give the account its range.
    if command -v podman >/dev/null 2>&1; then
      usermod --add-subuids 100000-165535 --add-subgids 100000-165535 __USER__ >/dev/null 2>&1 || true
    fi
"#,
    );
    // JSON string quoting is valid YAML double-quoted scalar syntax, so a
    // password containing quotes, backslashes or newlines cannot break out of
    // the cloud-config document.
    let quoted_password = serde_json::to_string(password).unwrap_or_else(|_| "\"\"".into());
    s.replace("__USER__", user)
        .replace("__PASS__", &quoted_password)
        .replace("__CPUS__", &cpus.to_string())
}

fn default_user_data(ssh_key: Option<&str>, user: &str, password: &str, cpus: u32) -> String {
    user_data(ssh_key, host_timezone().as_deref(), user, password, cpus)
}

/// A short, readable password for one machine. Unique per install so a leaked
/// default cannot open somebody else's box.
fn generate_password() -> String {
    let id = uuid::Uuid::new_v4().simple().to_string();
    id.chars().take(10).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn netdev_includes_internal_and_user_port_forwards() {
        let rec: store::VmRecord = serde_json::from_str(
            r#"{
              "id":"test","name":"PC","distro_id":"anyos-workbench",
              "distro_name":"AnyOS Workbench","memory_mb":4096,"cpus":4,
              "disk_gb":40,"created_at":"2026-01-01T00:00:00Z",
              "source_kind":"workbench","iso_path":null,"cloud_image":null,
              "seed_path":null,"vnc_display":50,"ssh_port":2222,"agent_port":7788,
              "monitor_port":4444
            }"#,
        )
        .unwrap();
        let forwards = vec![
            store::PortForward {
                guest_port: 8080,
                host_port: 18080,
                protocol: "tcp".into(),
            },
            store::PortForward {
                guest_port: 5353,
                host_port: 15353,
                protocol: "udp".into(),
            },
        ];
        let netdev = netdev_option(&rec, &forwards);
        assert_eq!(
            netdev,
            "user,id=n0,hostfwd=tcp:127.0.0.1:2222-:22,hostfwd=tcp:127.0.0.1:7788-:7788,hostfwd=tcp:127.0.0.1:18080-:8080,hostfwd=udp:127.0.0.1:15353-:5353"
        );
        let reply = "\r\nTCP[HOST_FORWARD] 1470       127.0.0.1 18080       10.0.2.15  8080     0     0\r\n";
        assert!(usernet_has(reply, "tcp", 18080, 8080));
        assert!(!usernet_has(reply, "udp", 18080, 8080));
        assert!(!usernet_has(reply, "tcp", 18081, 8080));
        assert!(!usernet_has(reply, "tcp", 18080, 8081));
    }

    #[test]
    fn audio_uses_hda_and_the_desktop_helper_unmutes_both_layers() {
        assert!(QEMU_AUDIO_ARGS.contains(&"dsound,id=snd0"));
        assert!(QEMU_AUDIO_ARGS.contains(&"intel-hda"));
        assert!(QEMU_AUDIO_ARGS.contains(&"hda-duplex,audiodev=snd0"));
        for needle in [
            "pulseaudio",
            "pulseaudio-utils",
            "alsa-utils",
            "amixer -c \"$c\" sset Master 75% unmute",
            "set-sink-mute @DEFAULT_SINK@ 0",
            "set-sink-volume @DEFAULT_SINK@ 75%",
            "ANYOS_AUDIO_READY",
        ] {
            assert!(
                AUDIO_SETUP_SCRIPT.contains(needle),
                "audio helper missing {needle}"
            );
        }
    }

    #[test]
    fn swap_and_disk_growth_helpers_are_present() {
        for needle in ["swapon", "/swapfile", "ANYOS_SWAP_OK"] {
            assert!(SWAP_SETUP_SCRIPT.contains(needle));
        }
        for needle in [
            "growpart",
            "resize2fs",
            "xfs_growfs",
            "btrfs filesystem resize max",
            "ANYOS_DISK_KB=",
            "ANYOS_DISK_OK",
        ] {
            assert!(DISK_GROW_SCRIPT.contains(needle), "missing {needle}");
        }
    }

    #[test]
    fn live_disk_uses_an_explicit_qemu_block_id() {
        let drive = disk_drive_option("C:/AnyOS/disk.qcow2");
        assert!(drive.contains("if=none,id=disk0,file=C:/AnyOS/disk.qcow2"));
        assert!(QEMU_DISK_DEVICE.contains("virtio-blk-pci,drive=disk0"));
        assert!(!hmp_reply_failed("block_resize disk0 80G"));
        assert!(hmp_reply_failed(
            "Could not resize device: Invalid parameter"
        ));
        assert!(hmp_reply_failed("error: device not found"));
    }

    #[test]
    fn uefi_firmware_mode_is_normalized_and_legacy_records_use_bios() {
        assert_eq!(firmware_mode("uefi"), "uefi");
        assert_eq!(firmware_mode(" UEFI "), "uefi");
        assert_eq!(firmware_mode("bios"), "");
        assert_eq!(firmware_mode(""), "");
        let legacy: store::VmRecord = serde_json::from_str(
            r#"{
              "id":"test","name":"Old ISO","distro_id":"kali","distro_name":"Kali",
              "memory_mb":4096,"cpus":4,"disk_gb":25,"created_at":"2026-01-01T00:00:00Z",
              "source_kind":"iso","iso_path":"C:/kali.iso","cloud_image":null,
              "seed_path":null,"vnc_display":51,"ssh_port":0
            }"#,
        )
        .unwrap();
        assert_eq!(legacy.firmware, "");
        let catalog: Vec<crate::catalog::Distro> =
            serde_json::from_str(include_str!("../catalog.json")).unwrap();
        let config = catalog
            .iter()
            .find(|d| d.id == "bazzite")
            .expect("bazzite catalog entry");
        assert_eq!(config.firmware, "uefi");
    }

    #[test]
    fn crash_detection_requires_a_stale_pid_and_not_running() {
        let mut rec: store::VmRecord = serde_json::from_str(
            r#"{
              "id":"test","name":"PC","distro_id":"anyos-workbench",
              "distro_name":"AnyOS Workbench","memory_mb":4096,"cpus":4,
              "disk_gb":40,"created_at":"2026-01-01T00:00:00Z",
              "source_kind":"workbench","iso_path":null,"cloud_image":null,
              "seed_path":null,"vnc_display":50,"ssh_port":0,"pid":4242,"pid_start":99
            }"#,
        )
        .unwrap();
        assert!(machine_crashed(&rec, false));
        assert!(!machine_crashed(&rec, true));
        rec.pid = 0;
        assert!(!machine_crashed(&rec, false));
        rec.pid = 4242;
        rec.builder = true;
        assert!(
            !machine_crashed(&rec, false),
            "builder VMs never show a crash dialog"
        );
    }

    #[test]
    fn mac_addresses_are_normalized_and_nic_device_uses_them() {
        assert_eq!(
            normalize_mac("52-54-00-AB-CD-EF").unwrap(),
            "52:54:00:ab:cd:ef"
        );
        assert_eq!(
            normalize_mac("5254.00ab.cdef").unwrap(),
            "52:54:00:ab:cd:ef"
        );
        assert!(normalize_mac("01:00:5e:00:00:01").is_err()); // multicast
        assert!(normalize_mac("00:00:00:00:00:00").is_err());
        assert!(normalize_mac("52:54:00:zz:00:01").is_err());
        assert!(normalize_mac("52:54:00").is_err());

        let mac = new_mac_address();
        assert!(mac.starts_with("52:54:00:"));
        assert_eq!(normalize_mac(&mac).unwrap(), mac);

        let mut rec: store::VmRecord = serde_json::from_str(
            r#"{
              "id":"test","name":"PC","distro_id":"anyos-workbench",
              "distro_name":"AnyOS Workbench","memory_mb":4096,"cpus":4,
              "disk_gb":40,"created_at":"2026-01-01T00:00:00Z",
              "source_kind":"workbench","iso_path":null,"cloud_image":null,
              "seed_path":null,"vnc_display":50,"ssh_port":0
            }"#,
        )
        .unwrap();
        assert!(rec.usb_enabled, "legacy records default USB on");
        assert_eq!(nic_device_option(&rec), "virtio-net-pci,netdev=n0");
        rec.mac_address = "52:54:00:aa:bb:cc".into();
        assert_eq!(
            nic_device_option(&rec),
            "virtio-net-pci,netdev=n0,mac=52:54:00:aa:bb:cc"
        );
        assert_eq!(network_model_mode(" E1000E "), "e1000e");
        assert_eq!(network_model_mode(""), "virtio");
        rec.network_model = "e1000e".into();
        assert_eq!(
            nic_device_option(&rec),
            "e1000e,netdev=n0,mac=52:54:00:aa:bb:cc"
        );
        rec.network_model = "virtio".into();
        assert_eq!(
            nic_device_option(&rec),
            "virtio-net-pci,netdev=n0,mac=52:54:00:aa:bb:cc"
        );
    }

    #[test]
    fn workbench_auto_tune_only_grows_and_only_once() {
        let mut rec: store::VmRecord = serde_json::from_str(
            r#"{
              "id":"test","name":"My Linux PC","distro_id":"anyos-workbench",
              "distro_name":"AnyOS Workbench","memory_mb":1024,"cpus":1,
              "disk_gb":40,"created_at":"2026-01-01T00:00:00Z",
              "source_kind":"workbench","iso_path":null,"cloud_image":null,
              "seed_path":null,"vnc_display":50,"ssh_port":0
            }"#,
        )
        .unwrap();
        assert!(auto_tune_workbench_record(&mut rec));
        let rec_res = qemu::recommended_resources();
        assert_eq!(rec.memory_mb, rec_res.memory_mb);
        assert_eq!(rec.cpus, rec_res.cpus);
        assert!(rec.auto_tuned);
        assert!(!auto_tune_workbench_record(&mut rec));
    }

    #[test]
    fn a_machine_with_no_process_is_not_alive() {
        assert!(!machine_alive(0, 0, 0));
        // A pid that cannot exist must not read as a running emulator.
        assert!(!machine_alive(0, 0xFFFF_FFFE, 0));
    }

    #[test]
    fn display_mode_keeps_the_screen_shape() {
        // 16:10 laptop-ish screen, rounded to the multiple of 8 the EDID wants.
        assert_eq!(display_mode(Some(1707), Some(1067)), (1704, 1064));
        // No opinion from the caller.
        assert_eq!(display_mode(None, None), (1920, 1080));
        // 4K is scaled down in proportion: no letterbox, no slideshow.
        let (w, h) = display_mode(Some(3840), Some(2160));
        assert!(w as u64 * h as u64 <= 2560 * 1440);
        assert!((w as f64 / h as f64 - 16.0 / 9.0).abs() < 0.02, "{w}x{h}");
    }

    #[test]
    fn user_data_carries_the_host_timezone() {
        let yaml = user_data(
            Some("ssh-ed25519 AAAA test"),
            Some("Asia/Calcutta"),
            "anyos",
            "anyos",
            4,
        );
        assert!(
            yaml.contains(r#"tz="Asia/Calcutta""#),
            "zone missing:\n{yaml}"
        );
        // The alias has to be resolved inside the guest before it is applied.
        assert!(yaml.contains("/usr/share/zoneinfo/tzdata.zi"));
        // tzdata.zi stores links as "L <target> <alias>", so match the alias
        // in the third field and take the target from the second.
        assert!(yaml.contains(r#"$3==n {print $2; exit}"#));
        assert!(yaml.contains(r#"timedatectl set-timezone "$tz""#));
        // And it must live under runcmd, not as a bare top-level key, because
        // cloud-init's own timezone module rejects legacy aliases.
        let runcmd = yaml.find("runcmd:").expect("runcmd block");
        assert!(yaml.find("tz=\"Asia").unwrap() > runcmd);
    }

    #[test]
    fn user_data_omits_unknown_timezone() {
        let yaml = user_data(None, None, "anyos", "anyos", 4);
        assert!(!yaml.contains("timedatectl set-timezone"));
    }

    #[test]
    fn user_data_sets_up_a_desktop_that_stays_awake() {
        let yaml = user_data(None, None, "anyos", "anyos", 4);
        for needle in [
            "AutomaticLoginEnable=true",
            "idle-delay=uint32 0",
            "/etc/dconf/db/gdm.d/00-anyos-display",
            "gnome-initial-setup-done",
        ] {
            assert!(yaml.contains(needle), "missing {needle}");
        }
        assert!(!yaml.contains("ssh_authorized_keys"), "no key, no block");
    }

    #[test]
    fn user_data_uses_the_configured_account() {
        let yaml = user_data(None, None, "alex", "hunter2", 8);
        assert!(yaml.contains("name: alex"));
        assert!(yaml.contains(r#"password: "hunter2""#));
        assert!(yaml.contains("AutomaticLogin=alex"));
        assert!(yaml.contains("su - alex -c"));
        assert!(!yaml.contains("__USER__"), "placeholder left behind");
        assert!(!yaml.contains("__PASS__"), "placeholder left behind");
    }

    #[test]
    fn user_data_never_pre_creates_a_package_conffile() {
        // Creating /etc/gdm3/custom.conf before gdm3 is installed makes dpkg
        // stop at a conffile prompt, so gdm3 ends up unconfigured: no gdm
        // user, no display-manager link, and the desktop never starts.
        let yaml = user_data(None, Some("Etc/UTC"), "anyos", "anyos", 4);
        assert!(
            !yaml.contains("path: /etc/gdm3/custom.conf"),
            "must not pre-create the gdm3 conffile"
        );
        assert!(yaml.contains("/etc/gdm3/custom.conf"));
        assert!(yaml.contains(r#"[ -f "$conf" ]"#));
    }

    #[test]
    fn shred_overwrites_a_file_before_removal() {
        let dir = std::env::temp_dir().join(format!("anyos-shred-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("disk.qcow2");
        let original = b"SUPER SECRET LINUX DATA repeated repeated repeated".repeat(64);
        std::fs::write(&path, &original).unwrap();
        let written = shred_file(&path).unwrap();
        assert_eq!(written as usize, original.len());
        let after = std::fs::read(&path).unwrap();
        assert_eq!(after.len(), original.len());
        assert_ne!(after, original);
        assert!(!after.windows(12).any(|w| w == &original[..12]));
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// Virtual size of the Workbench overlay. The base image is sparse, so this
/// costs no real disk space until the user writes data.
pub const WORKBENCH_MIN_DISK_GB: u32 = 40;

/// Create a machine record and its disk. Shared by the Tauri command and the
/// automatic first-run setup.
pub fn create_vm_inner(mut req: CreateVmRequest) -> Result<store::VmRecord, String> {
    store::ensure_dirs().map_err(|e| e.to_string())?;
    let id = uuid::Uuid::new_v4().to_string();
    let dir = store::vm_dir(&id);

    let qemu_img = qemu::find_qemu_img().ok_or(
        "The AnyOS engine is not ready yet. Setup needs to finish before a machine can be created.",
    )?;
    let disk = dir.join("disk.qcow2");
    let disk_s = disk.display().to_string();

    let is_cloud = req.source_kind == "cloud";
    let is_workbench = req.source_kind == "workbench";
    if !is_cloud && !is_workbench && req.source_kind == "iso" {
        let iso = req.iso_path.as_deref().unwrap_or("");
        if iso.is_empty() || !Path::new(iso).is_file() {
            return Err(
                "The installer image is missing. Download it again from the catalog.".into(),
            );
        }
    }
    if !is_cloud && !is_workbench && req.source_kind != "iso" {
        return Err(format!("Unsupported machine source: {}", req.source_kind));
    }

    // Clamp before touching the disk so a malformed request cannot ask for a
    // terabyte of RAM or an absurd disk.
    req.memory_mb = req.memory_mb.clamp(1024, 65_536);
    req.cpus = req.cpus.clamp(1, 64);
    req.disk_gb = if is_workbench {
        req.disk_gb.clamp(WORKBENCH_MIN_DISK_GB, 512)
    } else {
        req.disk_gb.clamp(8, 512)
    };
    let name = req.name.trim();
    if name.is_empty() || name.chars().count() > 64 {
        return Err("Give this machine a name between 1 and 64 characters.".into());
    }
    req.name = name.to_string();

    let settings = settings::Settings::load();
    let guest_user = settings.guest_user.clone();
    if guest_user.is_empty() {
        return Err("The account name in Settings is not valid.".into());
    }

    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let create_result: Result<(), String> = (|| {
        let mut cmd = qemu::hidden_command(&qemu_img);
        if is_cloud {
            let src = req
                .cloud_image
                .clone()
                .ok_or("The cloud image is not downloaded.")?;
            if !Path::new(&src).is_file() {
                return Err(
                    "The downloaded cloud image is missing. Download it again from the catalog."
                        .into(),
                );
            }
            cmd.arg("convert").args(["-O", "qcow2", &src, &disk_s]);
            let out = cmd.output().map_err(|e| e.to_string())?;
            if !out.status.success() {
                return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
            }
            let _ = qemu::hidden_command(&qemu_img)
                .args(["resize", &disk_s, &format!("{}G", req.disk_gb)])
                .output();
        } else if is_workbench {
            let base = store::workbench_image();
            if !base.is_file() {
                return Err(
                    "AnyOS Workbench has not finished downloading. Run setup again.".into(),
                );
            }
            let base_s = base.display().to_string();
            let mut cmd = qemu::hidden_command(&qemu_img);
            cmd.args([
                "create",
                "-f",
                "qcow2",
                "-F",
                "qcow2",
                "-b",
                &base_s,
                &disk_s,
                &format!("{}G", WORKBENCH_MIN_DISK_GB),
            ]);
            let out = cmd.output().map_err(|e| e.to_string())?;
            if !out.status.success() {
                return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
            }
            if req.disk_gb > WORKBENCH_MIN_DISK_GB {
                let _ = qemu::hidden_command(&qemu_img)
                    .args(["resize", &disk_s, &format!("{}G", req.disk_gb)])
                    .output();
            }
        } else {
            let out = qemu::hidden_command(&qemu_img)
                .args([
                    "create",
                    "-f",
                    "qcow2",
                    &disk_s,
                    &format!("{}G", req.disk_gb),
                ])
                .output()
                .map_err(|e| e.to_string())?;
            if !out.status.success() {
                return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
            }
        }
        Ok(())
    })();
    if let Err(e) = create_result {
        let _ = std::fs::remove_dir_all(&dir);
        return Err(e);
    }

    let mut seed_path = None;
    let guest_password = {
        let configured = settings.guest_password.trim();
        if configured.is_empty() {
            generate_password()
        } else {
            configured.to_string()
        }
    };
    if is_cloud || is_workbench {
        let sp = dir.join("seed.img");
        let key = crate::keys::ensure_keypair();
        seed::write_seed(
            &sp,
            &default_user_data(key.as_deref(), &guest_user, &guest_password, req.cpus),
            "instance-id: anyos\nlocal-hostname: anyos\n",
        )
        .map_err(|e| e.to_string())?;
        seed_path = Some(sp.display().to_string());
    }

    // A machine name should not make two machines fight over one host folder.
    let mut share = settings.share_dir_for(&req.name);
    if store::list().iter().any(|r| r.share_dir() == share) {
        let base = settings.share_dir_for(&req.name);
        let short = &id[..8.min(id.len())];
        share = base.with_file_name(format!(
            "{}-{}",
            base.file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("Machine"),
            short
        ));
    }

    let use_gl = false; // native presenter is not shippable yet; see start_vm
    let rec = store::VmRecord {
        id: id.clone(),
        name: req.name,
        distro_id: req.distro_id,
        distro_name: req.distro_name,
        memory_mb: req.memory_mb,
        cpus: req.cpus,
        disk_gb: req.disk_gb,
        created_at: crate::clock::utc_rfc3339(),
        source_kind: req.source_kind,
        builder: false,
        iso_path: req.iso_path,
        cloud_image: if is_workbench {
            Some(store::workbench_image().display().to_string())
        } else {
            req.cloud_image
        },
        seed_path,
        guest_user,
        share_dir: share.display().to_string(),
        vnc_display: qemu::free_vnc_display(),
        ssh_port: qemu::free_port(),
        monitor_port: qemu::free_port(),
        pid: 0,
        pid_start: 0,
        use_gl,
        suspended: false,
        profile: req.profile,
        profile_done: false,
        agent_port: qemu::free_port(),
        agent_token: uuid::Uuid::new_v4().simple().to_string(),
        guest_password,
        port_forwards: Vec::new(),
        auto_tuned: false,
        disk_grow_pending: false,
        welcome_done: false,
        role: None,
        gpu_mode: "auto".into(),
        gpu_fallback: false,
        gpu_note: None,
        safe_mode: false,
        perf_mode: "balanced".into(),
        suspend_reason: None,
        offline: false,
        ephemeral: false,
        sync_paused: false,
        sync_interval_secs: 3,
        sync_excludes: Vec::new(),
        firmware: firmware_mode(req.firmware.as_deref().unwrap_or("")),
        mac_address: normalize_mac(&new_mac_address()).unwrap_or_default(),
        network_model: "virtio".into(),
        usb_enabled: true,
        share_mode: "sync".into(),
        tutorial: false,
    };
    store::save(&rec).map_err(|e| e.to_string())?;
    Ok(rec)
}

#[tauri::command]
pub async fn create_vm(state: State<'_, AppState>, req: CreateVmRequest) -> Result<VmView, String> {
    let rec = create_vm_inner(req)?;
    Ok(view(rec, &state))
}

#[tauri::command]
pub fn create_workbench_vm() -> Result<String, String> {
    ensure_workbench_vm()
}

/// Called at the end of first-run setup. Returns the existing Workbench machine
/// when there is one, otherwise creates "My Linux PC".
pub fn ensure_workbench_vm() -> Result<String, String> {
    if let Some(existing) = store::list()
        .into_iter()
        .find(|r| r.source_kind == "workbench" && !r.builder)
    {
        return Ok(existing.id);
    }
    let settings = settings::Settings::load();
    let req = CreateVmRequest {
        name: "My Linux PC".into(),
        distro_id: "anyos-workbench".into(),
        distro_name: "AnyOS Workbench".into(),
        memory_mb: settings.default_memory_mb.clamp(2048, 65_536),
        cpus: settings.default_cpus.clamp(2, 64),
        disk_gb: settings.default_disk_gb.max(WORKBENCH_MIN_DISK_GB),
        source_kind: "workbench".into(),
        iso_path: None,
        cloud_image: None,
        profile: None,
        firmware: None,
    };
    let rec = create_vm_inner(req)?;
    Ok(rec.id)
}

fn graceful_stop(child: &mut std::process::Child, monitor_port: u16) {
    if monitor_port != 0 {
        hmp(monitor_port, "system_powerdown");
    }
    let start = std::time::Instant::now();
    loop {
        if let Ok(Some(_)) = child.try_wait() {
            return;
        }
        if start.elapsed().as_secs() > 20 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(300));
    }
    let _ = child.kill();
    let _ = child.wait();
}

/// Stop a machine this app did not spawn (left over from a previous run).
fn stop_orphan(monitor_port: u16, pid: u32, pid_start: u64) {
    if !machine_alive(monitor_port, pid, pid_start) {
        return;
    }
    hmp(monitor_port, "system_powerdown");
    for _ in 0..70 {
        if !machine_alive(monitor_port, pid, pid_start) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(300));
    }
    hmp(monitor_port, "quit");
    for _ in 0..20 {
        if !machine_alive(monitor_port, pid, pid_start) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(150));
    }
}

/// Can we listen on this port right now? A port left in TIME_WAIT by a
/// previous run cannot be forwarded again, and QEMU exits with a hostfwd
/// error instead of starting.
fn port_available(port: u16) -> bool {
    port != 0 && TcpListener::bind(("0.0.0.0", port)).is_ok()
}

/// Is something accepting connections on this local port? Used before opening
/// a shell, so "still booting" and "not running" read differently.
pub(crate) fn ssh_ready(port: u16) -> bool {
    port != 0
        && std::net::TcpStream::connect_timeout(
            &std::net::SocketAddr::from(([127, 0, 0, 1], port)),
            std::time::Duration::from_millis(700),
        )
        .is_ok()
}

/// QEMU option values separate on commas; double them inside a file path.
pub(crate) fn escape_drive_path(path: &str) -> String {
    path.replace(',', ",,")
}

/// Can a host forward bind this loopback port for the given protocol?
fn forward_port_available(port: u16, protocol: &str) -> bool {
    if port == 0 {
        return false;
    }
    if protocol.eq_ignore_ascii_case("udp") {
        std::net::UdpSocket::bind(("127.0.0.1", port)).is_ok()
    } else {
        TcpListener::bind(("127.0.0.1", port)).is_ok()
    }
}

/// QEMU user-netdev string with the internal SSH/agent forwards and user
/// rules appended. Every forward binds to loopback on Windows only.
pub(crate) fn netdev_option(rec: &store::VmRecord, forwards: &[store::PortForward]) -> String {
    let mut out = format!(
        "user,id=n0,hostfwd=tcp:127.0.0.1:{}-:22,hostfwd=tcp:127.0.0.1:{}-:7788",
        rec.ssh_port, rec.agent_port
    );
    for rule in forwards {
        if rule.guest_port == 0 || rule.host_port == 0 {
            continue;
        }
        let proto = if rule.protocol.eq_ignore_ascii_case("udp") {
            "udp"
        } else {
            "tcp"
        };
        out.push_str(&format!(
            ",hostfwd={proto}:127.0.0.1:{}-:{}",
            rule.host_port, rule.guest_port
        ));
    }
    out
}

/// Read QEMU's `info usernet` output and confirm a forwarding rule exists.
fn usernet_has(reply: &str, protocol: &str, host_port: u16, guest_port: u16) -> bool {
    let proto = protocol.to_uppercase();
    let hp = host_port.to_string();
    let gp = guest_port.to_string();
    reply.lines().any(|line| {
        if !line.contains("HOST_FORWARD") || !line.to_uppercase().contains(&proto) {
            return false;
        }
        let tokens: Vec<&str> = line.split_whitespace().collect();
        tokens.windows(4).any(|w| {
            w[0] == "127.0.0.1" && w[1] == hp.as_str() && w[2] == "10.0.2.15" && w[3] == gp.as_str()
        })
    })
}

/// Internal host ports another AnyOS machine already owns (so a stopped
/// machine's saved port is not handed to a different VM before it starts).
fn host_port_owned_by_other_machine(exclude_id: &str, port: u16) -> bool {
    store::list().into_iter().any(|r| {
        if r.id == exclude_id {
            return false;
        }
        let internal = [
            r.ssh_port,
            r.agent_port,
            r.monitor_port,
            r.vnc_display.saturating_add(5900),
        ];
        internal.contains(&port) || r.port_forwards.iter().any(|f| f.host_port == port)
    })
}

fn last_lines(text: &str, count: usize) -> String {
    let lines: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    let start = lines.len().saturating_sub(count);
    lines[start..].join("\n")
}

/// Rounds a requested screen into a guest mode: multiple of 8, sane bounds, and
/// no more than ~3.7 megapixels. A 4K framebuffer rendered by llvmpipe is a
/// slideshow, so an over-large screen is scaled down in proportion (no
/// letterbox) rather than accepted literally.
fn display_mode(width: Option<u32>, height: Option<u32>) -> (u32, u32) {
    let mut w = width.unwrap_or(1920).clamp(640, 5120) as u64;
    let mut h = height.unwrap_or(1080).clamp(480, 2880) as u64;
    const MAX_PIXELS: u64 = 2560 * 1440;
    if w * h > MAX_PIXELS {
        let scale = (MAX_PIXELS as f64 / (w * h) as f64).sqrt();
        w = ((w as f64 * scale) as u64).max(640);
        h = ((h as f64 * scale) as u64).max(480);
    }
    (((w / 8) * 8) as u32, ((h / 8) * 8) as u32)
}

fn normalized_gpu_mode(rec: &store::VmRecord) -> String {
    match rec.gpu_mode.trim().to_ascii_lowercase().as_str() {
        "native" | "gpu" | "hardware" => "native".into(),
        "vnc" | "software" | "compat" => "vnc".into(),
        _ => "auto".into(),
    }
}

/// Change how a machine presents its desktop ("auto", "native" or "vnc").
/// Applies the next time the machine starts; "auto" and "native" fall back to
/// VNC automatically if hardware 3D cannot start on this PC.
#[tauri::command]
pub fn set_vm_gpu_mode(
    state: State<'_, AppState>,
    id: String,
    mode: String,
) -> Result<VmView, String> {
    let mut rec = store::load(&id).map_err(|e| e.to_string())?;
    let mode = match mode.trim().to_ascii_lowercase().as_str() {
        "native" | "gpu" | "hardware" => "native",
        "vnc" | "software" | "compat" => "vnc",
        "auto" => "auto",
        _ => return Err("Unknown display mode".into()),
    };
    if mode != "vnc" {
        // Asking for auto/native again clears the remembered fallback so the
        // next start tries hardware 3D once more.
        rec.gpu_fallback = false;
        rec.gpu_note = None;
    }
    rec.gpu_mode = mode.into();
    store::save(&rec).map_err(|e| e.to_string())?;
    Ok(view(rec, &state))
}

#[tauri::command]
pub fn start_vm(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    id: String,
    width: Option<u32>,
    height: Option<u32>,
    safe_mode: Option<bool>,
) -> Result<VmView, String> {
    let mut rec = store::load(&id).map_err(|e| e.to_string())?;
    // Safe mode isolates problems: no shared-folder sync, port forwards,
    // audio or starter extras (and no agent install/sync restart), always the
    // software display. It is a per-session choice, cleared when it stops.
    let safe = safe_mode.unwrap_or(false);
    // Presenter preference for this machine:
    //   "auto"   - software-safe VNC display (default; works everywhere)
    //   "native" - try hardware 3D (native SDL/GL window) first, fall back to
    //              VNC automatically on failure
    //   "vnc"    - VNC only
    // The native window is an owned top-level window, not a child. If the GL
    // context cannot be created or its window never appears, the start loop
    // below retries with VNC and records why.
    let gpu_mode = normalized_gpu_mode(&rec);
    // Graphics quality preset for this machine (item 78). High also asks for
    // the native GL presenter when the display mode is Auto; Low and Balanced
    // stay on the software-safe VNC display.
    let perf_mode = store::normalized_perf_mode(&rec.perf_mode);
    // Auto (the default) follows the performance mode: software VNC for Low
    // and Balanced, Hardware 3D for High. "native" always tries GL and "vnc"
    // always stays on VNC. If GL cannot start, the loop below falls back to
    // VNC automatically.
    let want_native = !safe
        && cfg!(target_os = "windows")
        && (gpu_mode == "native" || (gpu_mode == "auto" && perf_mode == "high")); // A stale pid or suspended flag from an abrupt exit (the dev watcher kills
                                                                                  // the process tree) must not be trusted as a live machine.
    if !record_alive(&rec) && (rec.suspended || rec.pid != 0) {
        rec.suspended = false;
        rec.suspend_reason = None;
        rec.pid = 0;
        rec.pid_start = 0;
        let _ = store::save(&rec);
    }

    // The first start after upgrading from the old fixed 4 GB / 4 vCPU setup
    // gives the default Workbench machine the host-aware shape chosen for this
    // PC. A machine that is still running keeps its current shape until it is
    // stopped and started again.
    if !record_alive(&rec) && !child_running(&state, &id) && auto_tune_workbench_record(&mut rec) {
        let _ = store::save(&rec);
    }

    // Machines from before the agent (and the per-machine password) get their
    // fields on the next start, whichever path that start takes.
    if rec.agent_port == 0 {
        rec.agent_port = qemu::free_port();
    }
    if rec.agent_token.is_empty() {
        rec.agent_token = uuid::Uuid::new_v4().simple().to_string();
    }
    if rec.guest_password.is_empty() {
        // Machines created before per-machine passwords used this default.
        rec.guest_password = "anyos".into();
    }
    // A port left behind by the previous run (TIME_WAIT) would make QEMU exit
    // with "could not set up host forwarding rule" before it ever boots.
    if !port_available(rec.ssh_port) {
        rec.ssh_port = qemu::free_port();
    }
    if !port_available(rec.agent_port) {
        rec.agent_port = qemu::free_port();
    }
    if !port_available(rec.monitor_port) {
        rec.monitor_port = qemu::free_port();
    }
    if !port_available(5900 + rec.vnc_display) {
        rec.vnc_display = qemu::free_vnc_display();
    }
    let _ = store::save(&rec);

    if child_running(&state, &id) {
        // Resume also has to work for a machine this app is holding paused.
        if rec.suspended {
            if !resume_record(&rec) {
                return Err(
                    "The machine is paused and would not wake. Stop it, then start it again."
                        .into(),
                );
            }
            rec.suspended = false;
        }
        return Ok(view(rec, &state));
    }
    // A machine left running by a previous session is adopted, never duplicated.
    if record_alive(&rec) {
        // Opening a machine that was suspended for us means waking it up.
        if rec.suspended && !resume_record(&rec) {
            return Err(
                "The machine is paused and would not wake. Stop it, then start it again.".into(),
            );
        }
        rec.suspended = false;
        let vnc_port = 5900 + rec.vnc_display;
        if !rec.use_gl && !state.ws_ports.lock().unwrap().contains_key(&id) {
            if let Ok(ws) = vnc::start_proxy(vnc_port) {
                state.ws_ports.lock().unwrap().insert(id.clone(), ws);
            }
        }
        // An adopted machine keeps its agent; keep the folder syncing too
        // (unless it was started in Safe mode, where sync stays off).
        if !rec.safe_mode && rec.agent_port != 0 && !rec.agent_token.is_empty() {
            let host_dir = rec.share_dir();
            tauri::async_runtime::spawn(crate::agent::sync_loop(
                id.clone(),
                rec.agent_port,
                rec.agent_token.clone(),
                host_dir,
                rec.monitor_port,
                rec.pid,
                rec.pid_start,
                store::vm_dir(&id).join("sync-state.json"),
            ));
        }
        return Ok(view(rec, &state));
    }

    let qemu = qemu::find_qemu()
        .ok_or("The AnyOS engine is not ready. Finish the Getting AnyOS Ready setup first.")?;
    let status = qemu::detect();
    // If a content update replaced the engine, a copy of the previous runtime
    // is kept beside it. A broken update should never leave the person unable
    // to start their machines: try the previous engine before giving up.
    let mut engine_candidates: Vec<(PathBuf, bool)> = vec![(qemu, false)];
    let previous_dir = store::data_dir().join("runtime").join("qemu.previous");
    let previous_exe = ["qemu-system-x86_64.exe", "qemu-system-x86_64"]
        .iter()
        .map(|name| previous_dir.join(name))
        .find(|p| p.is_file());
    if let Some(previous) = previous_exe {
        engine_candidates.push((previous, true));
    }

    // A fresh launch starts with a clean slate: notes from an earlier boot
    // (fallback reasons, skipped forwards) must not outlive the session they
    // describe, or the health badges would keep reporting stale problems.
    rec.safe_mode = safe;
    let _ = store::save(&rec);
    let dir = store::vm_dir(&id);
    let disk = dir.join("disk.qcow2");
    let log = dir.join("console.log");
    let start_log = dir.join("qemu-start.log");
    let _ = std::fs::remove_file(dir.join("startup-mode.txt"));
    let _ = std::fs::remove_file(dir.join("port-forwards.txt"));
    let (disp_w, disp_h) = display_mode(width, height);
    let vga_mode = format!("virtio-vga,xres={disp_w},yres={disp_h},edid=on");
    let gl_vga_mode = format!("virtio-vga-gl,xres={disp_w},yres={disp_h},edid=on");
    let disk_opt = escape_drive_path(&disk.display().to_string());
    let seed_opt = rec.seed_path.as_ref().map(|s| escape_drive_path(s));
    let iso_opt = rec.iso_path.as_ref().map(|s| escape_drive_path(s));

    // Saved port forwards whose Windows port is busy right now (or clashes
    // with an internal AnyOS port) are skipped for this launch instead of
    // making QEMU refuse to boot; they stay saved for the next start.
    let mut skipped_forwards: Vec<u16> = Vec::new();
    let active_forwards: Vec<store::PortForward> = rec
        .port_forwards
        .iter()
        .filter(|rule| {
            if safe {
                // Safe mode starts with no user port forwards.
                return false;
            }
            let internal = [
                rec.ssh_port,
                rec.agent_port,
                rec.monitor_port,
                5900 + rec.vnc_display,
            ];
            let proto_ok = rule.protocol.eq_ignore_ascii_case("tcp")
                || rule.protocol.eq_ignore_ascii_case("udp");
            let ok = rule.guest_port != 0
                && rule.host_port != 0
                && proto_ok
                && !internal.contains(&rule.host_port)
                && !host_port_owned_by_other_machine(&rec.id, rule.host_port)
                && forward_port_available(rule.host_port, &rule.protocol);
            if !ok {
                skipped_forwards.push(rule.host_port);
            }
            ok
        })
        .cloned()
        .collect();
    let netdev_opt = netdev_option(&rec, &active_forwards);
    let nic_opt = nic_device_option(&rec);

    // WHPX with kernel-irqchip is fastest. Some Windows builds or CPUID
    // combinations reject it, so try progressively more conservative startup
    // modes before giving up. A failed start is detected quickly and the next
    // mode is tried automatically.
    let skylake = "Skylake-Client-v4,hv-relaxed=on,hv-vapic=on,hv-spinlocks=0x1fff,hv-time=on";
    let attempts: Vec<(&str, &str, &str)> = if status.whpx {
        vec![
            ("whpx,kernel-irqchip=on", skylake, "WHPX (fast)"),
            ("whpx", skylake, "WHPX (compatible)"),
            ("tcg,thread=multi", "max", "software (slow)"),
        ]
    } else {
        vec![("tcg,thread=multi", "max", "software (slow)")]
    };

    let build_cmd = |engine: &Path,
                     accel: &str,
                     cpu: &str,
                     with_audio: bool,
                     use_gl: bool|
     -> Result<std::process::Command, String> {
        let mut cmd = qemu::hidden_command(&engine.to_path_buf());
        cmd.args([
            "-accel",
            accel,
            "-cpu",
            cpu,
            "-smp",
            // One socket, N cores. llvmpipe's worker pool and most build tools
            // schedule better than the default "N sockets of 1 core" topology.
            &format!("{},sockets=1,cores={},threads=1", rec.cpus, rec.cpus),
            "-m",
            &rec.memory_mb.to_string(),
            "-machine",
            "q35",
            "-rtc",
            "base=utc",
        ]);
        // UEFI-only installer media (for example Bazzite) have no BIOS boot
        // entry at all, so SeaBIOS just reports an unreadable CD-ROM. The
        // portable engine ships OVMF as edk2-x86_64-code.fd next to qemu; map
        // it read-only as pflash so firmware menus and the ISO's EFI boot work.
        if rec.firmware == "uefi" && iso_opt.is_some() {
            let share = engine
                .parent()
                .map(|dir| dir.join("share").join("edk2-x86_64-code.fd"))
                .filter(|path| path.is_file())
                .ok_or_else(|| {
                    "This distro needs UEFI boot, but the engine is missing its UEFI firmware (share/edk2-x86_64-code.fd). Repair the engine in Settings and try again.".to_string()
                })?;
            let fw = escape_drive_path(&share.display().to_string().replace('\\', "/"));
            cmd.args([
                "-drive",
                &format!("if=pflash,format=raw,readonly=on,file={fw}"),
            ]);
        }
        cmd.args([
            "-drive",
            // discard/detect-zeroes let the guest's fstrim and a package build's
            // temporary files reclaim space immediately instead of growing the
            // image forever; writeback batches the small writes a compile makes.
            &disk_drive_option(&disk_opt),
            "-device",
            QEMU_DISK_DEVICE,
            "-netdev",
            &netdev_opt,
            "-device",
            &nic_opt,
            "-device",
            "virtio-rng-pci",
            // A real preferred mode in the EDID makes the guest boot at a
            // resolution that matches this screen, instead of the 1280x800 fallback
            // (soft upscaling) or 16:9 on a 16:10 display (black bars).
            "-device",
            if use_gl { &gl_vga_mode } else { &vga_mode },
            "-serial",
            &format!("file:{}", log.display()),
            "-monitor",
            &format!("tcp:127.0.0.1:{},server,nowait", rec.monitor_port),
            "-name",
            &rec.name,
        ]);
        // The xHCI controller and USB tablet are optional hardware, edited in
        // Tune while the machine is stopped (item #44). The tablet gives the
        // VNC display an accurate absolute pointer, so USB defaults to on.
        if rec.usb_enabled {
            cmd.args(["-device", "qemu-xhci", "-device", "usb-tablet"]);
        }

        if with_audio {
            cmd.args(QEMU_AUDIO_ARGS);
        }

        // Two display paths: the native GL window (embedded in the app, hardware
        // 3D) or the VNC stream (works everywhere and carries clipboard nicely).
        if use_gl {
            cmd.args(["-display", "sdl,gl=on"]);
            // Match the app's DPI awareness so the SDL window is positioned and
            // sized in the same physical pixels when it is attached, and turn
            // SDL's own DPI scaling off: otherwise SDL sizes the window in
            // logical points (1/1.5 at 150% scaling) and the desktop only fills
            // part of the AnyOS display area.
            cmd.env("SDL_WINDOWS_DPI_AWARENESS", "permonitorv2");
            cmd.env("SDL_WINDOWS_DPI_SCALING", "0");
        } else {
            cmd.args([
                "-vnc",
                &format!("127.0.0.1:{}", rec.vnc_display),
                "-display",
                "none",
            ]);
        }

        if let Some(iso) = &iso_opt {
            if Path::new(rec.iso_path.as_deref().unwrap_or("")).exists() {
                cmd.args([
                    "-drive",
                    &format!("file={iso},format=raw,media=cdrom"),
                    "-boot",
                    "order=d,menu=off",
                ]);
            }
        }
        if let Some(sp) = &seed_opt {
            if Path::new(rec.seed_path.as_deref().unwrap_or("")).exists() {
                // The NoCloud seed is a FAT volume labelled CIDATA. It must be a
                // real block device, not an ISO9660 optical drive.
                cmd.args([
                    "-drive",
                    &format!("file={sp},format=raw,if=virtio,readonly=on"),
                ]);
            }
        }

        // Capture QEMU's own diagnostics rather than letting them disappear in
        // a GUI process with no console. If startup fails, the UI gets the real
        // reason instead of a black screen.
        let err_file = std::fs::File::create(&start_log).map_err(|e| e.to_string())?;
        cmd.stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::from(err_file));
        Ok(cmd)
    };

    let mut child_and_label: Option<(std::process::Child, String, bool, bool)> = None;
    let mut last_error = String::new();
    let mut gl_error: Option<String> = None;
    // Safe mode is software-safe: audio is skipped along with the other extras.
    let audio_choices: Vec<bool> = if safe { vec![false] } else { vec![true, false] };
    // Try the native GL presenter first when selected, then VNC on the same
    // engine if it cannot start or its SDL window never appears.
    let presenters: Vec<bool> = if want_native {
        vec![true, false]
    } else {
        vec![false]
    };
    'engines: for (engine_path, is_previous) in &engine_candidates {
        for use_gl in &presenters {
            if *use_gl && *is_previous {
                continue;
            }
            // First try with audio (the normal path). Only if every acceleration
            // mode fails with audio enabled do the same modes get tried without it,
            // so a PC with no usable output device can still start Linux.
            'audio: for with_audio in audio_choices.iter().copied() {
                for (index, (accel, cpu, label)) in attempts.iter().enumerate() {
                    let mut cmd = build_cmd(engine_path, accel, cpu, with_audio, *use_gl)?;
                    let mut child = match cmd.spawn() {
                        Ok(c) => c,
                        Err(e) => {
                            last_error = format!("Could not start the engine: {e}");
                            continue;
                        }
                    };
                    let started = std::time::Instant::now();
                    let mut early_exit = None;
                    while started.elapsed() < std::time::Duration::from_millis(650) {
                        match child.try_wait() {
                            Ok(Some(status)) => {
                                early_exit = Some(status);
                                break;
                            }
                            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(35)),
                            Err(_) => break,
                        }
                    }
                    if let Some(status) = early_exit {
                        let details = std::fs::read_to_string(&start_log).unwrap_or_default();
                        let what = if *use_gl {
                            format!("Hardware 3D ({label})")
                        } else {
                            label.to_string()
                        };
                        last_error = format!(
                            "{} could not start ({}). {}",
                            what,
                            status,
                            last_lines(&details, 6)
                        );
                        if *use_gl {
                            gl_error = Some(last_error.clone());
                        }
                        if index + 1 < attempts.len() {
                            continue;
                        }
                        // This engine exhausted every startup mode for this audio
                        // setting. Try without audio, or the previous runtime.
                        break;
                    }
                    if *use_gl {
                        // A GL window that never appears means the host GL path
                        // failed even though the process is alive. Stop it and
                        // move on to the VNC fallback instead of leaving a
                        // machine running with no visible screen.
                        let mut appeared = false;
                        for _ in 0..25 {
                            if qemu::gl_window_exists(&rec.name) {
                                appeared = true;
                                break;
                            }
                            std::thread::sleep(std::time::Duration::from_millis(80));
                        }
                        if !appeared {
                            let _ = child.kill();
                            let _ = child.wait();
                            let details = std::fs::read_to_string(&start_log).unwrap_or_default();
                            last_error = format!(
                                "Hardware 3D could not open its window. {}",
                                last_lines(&details, 3)
                            );
                            gl_error = Some(last_error.clone());
                            break 'audio;
                        }
                    }
                    let mut final_label = if *is_previous {
                        format!("{label} (previous engine)")
                    } else {
                        label.to_string()
                    };
                    if !with_audio {
                        final_label.push_str(" (no audio)");
                    }
                    child_and_label = Some((child, final_label, with_audio, *use_gl));
                    break 'engines;
                }
            }
        }
    }
    let Some((child, startup_mode, audio_enabled, used_gl)) = child_and_label else {
        let gl_hint = if want_native && gl_error.is_some() {
            " Hardware 3D could not start either."
        } else {
            ""
        };
        return Err(format!(
            "The Linux engine could not start. {last_error}{gl_hint}"
        ));
    };
    if used_gl {
        rec.use_gl = true;
        rec.gpu_fallback = false;
        rec.gpu_note = None;
        // Hide QEMU's extra SDL text-console window so only the guest desktop
        // is on screen.
        qemu::hide_gl_helpers(&rec.name);
    } else {
        rec.use_gl = false;
        if want_native && gl_error.is_some() {
            rec.gpu_fallback = true;
            rec.gpu_note = gl_error.clone();
        } else if gpu_mode == "vnc" {
            rec.gpu_fallback = false;
            rec.gpu_note = None;
        }
    }
    // Record every fallback of this launch (newline-separated) so the health
    // badge and "Why is this slow?" can explain all of them. Safe mode skips
    // audio on purpose, so it is not reported as an audio failure.
    let mut startup_notes: Vec<&str> = Vec::new();
    if !used_gl && want_native && gl_error.is_some() {
        startup_notes.push("Hardware 3D could not start on this PC; the machine is using the software display (VNC) instead.");
    }
    if !audio_enabled && !safe {
        startup_notes
            .push("Audio output could not start on this PC; the machine is running without sound.");
    }
    if startup_mode.contains("previous engine") {
        startup_notes.push("The updated engine failed to start; AnyOS rolled back to the previous engine for this launch.");
    } else if startup_mode.starts_with("software") && status.whpx {
        // Keep this in the machine folder; the UI still works, just slower.
        startup_notes
            .push("Hardware acceleration could not start; AnyOS fell back to software emulation.");
    }
    if !startup_notes.is_empty() {
        let _ = std::fs::write(dir.join("startup-mode.txt"), startup_notes.join("\n"));
    }
    if !skipped_forwards.is_empty() {
        let list = skipped_forwards
            .iter()
            .map(u16::to_string)
            .collect::<Vec<_>>()
            .join(", ");
        let _ = std::fs::write(
            dir.join("port-forwards.txt"),
            format!(
                "These saved port forwards were not started because their Windows port is already in use: {list}. They will be tried again next time the machine starts."
            ),
        );
    }

    // Quiet mode (or Windows Battery Saver) starts the engine at below-normal
    // priority right away; otherwise machines run a notch above normal.
    let quiet_now =
        crate::settings::Settings::load().quiet_mode || crate::power::battery_saver_active();
    if quiet_now {
        qemu::set_process_priority(child.id(), qemu::PriorityClass::BelowNormal);
    } else {
        qemu::raise_priority(&child);
    }
    // Remember the pid: process handles are the only race-free way to tell a
    // paused machine from a dead one, and the HMP socket is single-client.
    rec.pid = child.id();
    rec.pid_start = process_start_time(&child);
    let _ = store::save(&rec);
    state.children.lock().unwrap().insert(id.clone(), child);

    // Shared folder. Note: no vvfat drive here. QEMU's vvfat driver caches the
    // host directory at boot and can abort the whole VM on bulk writes, so the
    // folder is a real directory on both sides and files move over the agent.
    let share = rec.share_dir();
    let _ = std::fs::create_dir_all(&share);
    if rec.share_dir.trim().is_empty() {
        rec.share_dir = share.display().to_string();
        let _ = store::save(&rec);
    }

    // Prepare the folder inside the guest, install the agent, then keep the
    // folder in step with Windows for as long as the machine runs. Safe mode
    // skips all of this: no shared-folder sync and no guest agent to isolate
    // problems from the extras AnyOS adds.
    let ssh_port = rec.ssh_port;
    let user = rec.user();
    let agent_port = rec.agent_port;
    let agent_token = rec.agent_token.clone();
    let monitor_port = rec.monitor_port;
    let pid = rec.pid;
    let pid_start = rec.pid_start;
    let host_dir = share.clone();
    let state_file = store::vm_dir(&id).join("sync-state.json");
    let sync_id = id.clone();
    let sync_user = user.clone();
    let guest_compositing = perf_mode == "high";
    let offline_mode = rec.offline;
    if !safe {
        // Guest extras (Send to PC action) and the offline-practice firewall
        // run in their own thread so they never delay the agent or sync loop.
        let extras_user = sync_user.clone();
        std::thread::spawn(move || {
            crate::fileshare::install_guest_extras(ssh_port, &extras_user);
            crate::fileshare::apply_offline_policy_retry(ssh_port, &extras_user, offline_mode);
        });
        std::thread::spawn(move || {
            ensure_share(ssh_port, &sync_user);
            if crate::agent::install(ssh_port, &sync_user, &agent_token) {
                tauri::async_runtime::spawn(crate::agent::sync_loop(
                    sync_id,
                    agent_port,
                    agent_token,
                    host_dir,
                    monitor_port,
                    pid,
                    pid_start,
                    state_file,
                ));
            }
            // Apply the performance mode's desktop-compositing choice inside
            // the guest (High turns it on, Low/Balanced keeps it off).
            crate::power::apply_guest_perf(ssh_port, &sync_user, guest_compositing);
        });
    }

    // Desktop audio: install/start PulseAudio on older Workbench images that
    // shipped without it, and unmute the virtual HDA mixer. This runs in its
    // own thread so a slow package download never delays the agent or share.
    let wants_apt = !safe && wants_apt_helpers(&rec);
    if wants_apt && audio_enabled {
        let audio_user = user.clone();
        std::thread::spawn(move || ensure_audio(ssh_port, &audio_user));
    }

    // Swap: older Workbench machines had none, so a burst of work could OOM.
    if wants_apt {
        let swap_user = user.clone();
        std::thread::spawn(move || ensure_swap(ssh_port, &swap_user));
    }

    // First-steps checklist helper: installed/updated over SSH so existing
    // Workbench images get it too (it skips quietly without Tkinter).
    if wants_apt {
        let checklist_user = user.clone();
        std::thread::spawn(move || {
            crate::onboarding::install_guest_checklist(ssh_port, &checklist_user);
        });
    }

    // Disk growth: after qemu-img resize while stopped, expand the guest's
    // partition and filesystem on the next boot.
    if rec.disk_grow_pending {
        let disk_user = user.clone();
        let disk_id = id.clone();
        std::thread::spawn(move || {
            if ensure_disk_grow(ssh_port, &disk_user) {
                if let Ok(mut r) = store::load(&disk_id) {
                    r.disk_grow_pending = false;
                    let _ = store::save(&r);
                }
            }
        });
    }

    // A chosen starter kit is installed on the first boot that sees it.
    if let Some(profile) = if safe { None } else { rec.profile.clone() } {
        if !rec.profile_done {
            let app_handle = app.clone();
            let vm_id = id.clone();
            let port = rec.ssh_port;
            let user = user.clone();
            std::thread::spawn(move || run_profile(&app_handle, &vm_id, port, &user, &profile));
        }
    }

    // QEMU needs a moment to bind the VNC socket; never let the UI race it.
    // The GL presenter has no VNC socket: its window is embedded instead.
    if !rec.use_gl {
        let vnc_port = 5900 + rec.vnc_display;
        for _ in 0..80 {
            if TcpStream::connect(("127.0.0.1", vnc_port)).is_ok() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }

        let ws = vnc::start_proxy(vnc_port).map_err(|e| e.to_string())?;
        state.ws_ports.lock().unwrap().insert(id.clone(), ws);
    }

    if safe {
        crate::audit::record("vm.start", &format!("Started {} in Safe mode", rec.name));
    } else {
        crate::audit::record("vm.start", &format!("Started {}", rec.name));
    }
    Ok(view(rec, &state))
}

pub(crate) fn ensure_share_pub(ssh_port: u16, user: &str) -> bool {
    ensure_share(ssh_port, user);
    true
}

/// Make sure the guest has a shared folder. It is a plain directory, so guest
/// applications behave normally and nothing depends on a filesystem driver.
fn ensure_share(ssh_port: u16, user: &str) {
    let key = keys::private_key_path();
    if !key.exists() {
        return;
    }

    let script = r#"set -e
# Clean up the old mount-based share so ~/AnyOS is a real folder again.
if mountpoint -q /mnt/anyos 2>/dev/null; then sudo -n umount /mnt/anyos || true; fi
if [ -L "$HOME/AnyOS" ]; then rm -f "$HOME/AnyOS"; fi
mkdir -p "$HOME/AnyOS"
xdg-user-dirs-update 2>/dev/null || true
echo ANYOS_SHARE_OK
"#;

    for _ in 0..40 {
        if ssh_script(ssh_port, user, script, |_| {}) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_secs(3));
    }
}

/// Make desktop audio ready inside an apt-based guest: install the sound
/// server on older Workbench images if needed, then unmute the HDA mixer and
/// the PulseAudio sink. Runs in the background while the desktop boots.
fn ensure_audio(ssh_port: u16, user: &str) {
    for _ in 0..40 {
        let mut done = false;
        let finished = ssh_script(ssh_port, user, AUDIO_SETUP_SCRIPT, |line| {
            if line.contains("ANYOS_AUDIO_READY") || line.contains("ANYOS_AUDIO_DONE") {
                done = true;
            }
        });
        if finished && done {
            return;
        }
        std::thread::sleep(std::time::Duration::from_secs(3));
    }
}

/// Create a swap file in an apt-based guest if it has no swap yet.
fn ensure_swap(ssh_port: u16, user: &str) {
    for _ in 0..40 {
        let mut done = false;
        let finished = ssh_script(ssh_port, user, SWAP_SETUP_SCRIPT, |line| {
            if line.contains("ANYOS_SWAP_OK") {
                done = true;
            }
        });
        if finished && done {
            return;
        }
        std::thread::sleep(std::time::Duration::from_secs(3));
    }
}

/// Grow the root partition and filesystem after a disk resize.
fn ensure_disk_grow(ssh_port: u16, user: &str) -> bool {
    for _ in 0..40 {
        let mut done = false;
        let finished = ssh_script(ssh_port, user, DISK_GROW_SCRIPT, |line| {
            if line.contains("ANYOS_DISK_OK") {
                done = true;
            }
        });
        if finished && done {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_secs(3));
    }
    false
}

/// Copy the host folder into the machine's ~/AnyOS.
fn push_share(rec: &store::VmRecord) -> Result<usize, String> {
    let dir = rec.share_dir();
    if !dir.exists() {
        return Ok(0);
    }
    let count = std::fs::read_dir(&dir)
        .map(|it| it.flatten().count())
        .unwrap_or(0);
    if count == 0 {
        return Ok(0);
    }

    let tar = std::env::temp_dir().join(format!("anyos-push-{}.tar", rec.id));
    let _ = std::fs::remove_file(&tar);

    let made = qemu::hidden_command(&qemu::host_tool("tar"))
        .args([
            "-C",
            &dir.display().to_string(),
            "-cf",
            &tar.display().to_string(),
            ".",
        ])
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if !made {
        return Err("Could not archive the shared folder".into());
    }

    let key = keys::private_key_path();
    let copied = qemu::hidden_command(&qemu::host_tool("scp"))
        .args([
            "-i",
            &key.display().to_string(),
            "-P",
            &rec.ssh_port.to_string(),
            "-o",
            "IdentitiesOnly=yes",
            "-o",
            "StrictHostKeyChecking=no",
            "-o",
            "UserKnownHostsFile=NUL",
            "-o",
            "BatchMode=yes",
            &tar.display().to_string(),
            &format!("{}@127.0.0.1:/tmp/anyos-push.tar", rec.user()),
        ])
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    let _ = std::fs::remove_file(&tar);
    if !copied {
        return Err("Could not reach the machine to send files".into());
    }

    let script = r#"set -e
mkdir -p "$HOME/AnyOS"
tar -xf /tmp/anyos-push.tar -C "$HOME/AnyOS"
rm -f /tmp/anyos-push.tar
echo ANYOS_PUSH_OK
"#;
    if ssh_script(rec.ssh_port, &rec.user(), script, |_| {}) {
        Ok(count)
    } else {
        Err("The machine did not accept the files".into())
    }
}

/// Copy ~/AnyOS from the machine into the host folder.
fn pull_share(rec: &store::VmRecord) -> Result<usize, String> {
    let dir = rec.share_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;

    let remote = r#"set -e
mkdir -p "$HOME/AnyOS"
tar -C "$HOME/AnyOS" -cf /tmp/anyos-pull.tar .
echo ANYOS_PULL_OK
"#;
    let mut names = 0usize;
    let ok = ssh_script(rec.ssh_port, &rec.user(), remote, |line| {
        if line.starts_with("ANYOS_PULL_OK") {
            names = 1;
        }
    });
    if !ok || names == 0 {
        return Err("Could not reach the machine to collect files".into());
    }

    let key = keys::private_key_path();
    let tar = std::env::temp_dir().join(format!("anyos-pull-{}.tar", rec.id));
    let _ = std::fs::remove_file(&tar);
    let copied = qemu::hidden_command(&qemu::host_tool("scp"))
        .args([
            "-i",
            &key.display().to_string(),
            "-P",
            &rec.ssh_port.to_string(),
            "-o",
            "IdentitiesOnly=yes",
            "-o",
            "StrictHostKeyChecking=no",
            "-o",
            "UserKnownHostsFile=NUL",
            "-o",
            "BatchMode=yes",
            &format!("{}@127.0.0.1:/tmp/anyos-pull.tar", rec.user()),
            &tar.display().to_string(),
        ])
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if !copied {
        return Err("Could not download the folder".into());
    }

    let extracted = qemu::hidden_command(&qemu::host_tool("tar"))
        .args([
            "-C",
            &dir.display().to_string(),
            "-xf",
            &tar.display().to_string(),
        ])
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    let _ = std::fs::remove_file(&tar);
    if !extracted {
        return Err("Could not unpack the folder".into());
    }

    let _ = ssh_script(
        rec.ssh_port,
        &rec.user(),
        "rm -f /tmp/anyos-pull.tar",
        |_| {},
    );
    Ok(std::fs::read_dir(&dir)
        .map(|it| it.flatten().count())
        .unwrap_or(0))
}

#[tauri::command]
pub fn sync_share(id: String, direction: String) -> Result<usize, String> {
    let rec = store::load(&id).map_err(|e| e.to_string())?;
    match direction.as_str() {
        "pull" => pull_share(&rec),
        _ => push_share(&rec),
    }
}

/// Result of one step in the guided shared-folder demo.
#[derive(Serialize, Clone, Debug)]
pub struct ShareDemoResult {
    pub filename: String,
    pub host_path: String,
    pub guest_path: String,
    pub message: String,
}

/// Guided shared-folder demo step 1: drop a file on Windows and copy it into
/// the running Linux machine's ~/AnyOS folder.
#[tauri::command]
pub fn share_demo_push(id: String) -> Result<ShareDemoResult, String> {
    let rec = store::load(&id).map_err(|e| e.to_string())?;
    if !record_alive(&rec) || !ssh_ready(rec.ssh_port) {
        return Err("Start the Linux machine first, then try the shared-folder demo.".into());
    }
    let dir = rec.share_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let filename = "hello-from-windows.txt".to_string();
    let path = dir.join(&filename);
    let body = format!(
        "Hello from Windows!\r\nWritten by AnyOS at {}.\r\n\r\nOpen this file inside Linux at ~/AnyOS/{}.\r\nAny file you copy into this Windows folder appears in Linux within a few seconds.\r\n",
        crate::clock::utc_rfc3339(),
        filename
    );
    std::fs::write(&path, body).map_err(|e| format!("Could not write {filename}: {e}"))?;
    push_share(&rec)?;
    crate::audit::record(
        "share.demo",
        &format!(
            "Wrote {filename} from Windows to {} (shared folder demo)",
            rec.name
        ),
    );
    Ok(ShareDemoResult {
        filename: filename.clone(),
        host_path: path.display().to_string(),
        guest_path: format!("~/AnyOS/{filename}"),
        message: format!(
            "{filename} is in your Windows shared folder and was copied to ~/AnyOS inside {}. Open Thunar in Linux to see it.",
            rec.name
        ),
    })
}

/// Guided shared-folder demo step 2: create a file inside Linux and collect it
/// back to the Windows shared folder.
#[tauri::command]
pub fn share_demo_pull(id: String) -> Result<ShareDemoResult, String> {
    let rec = store::load(&id).map_err(|e| e.to_string())?;
    if !record_alive(&rec) || !ssh_ready(rec.ssh_port) {
        return Err("Start the Linux machine first, then try the shared-folder demo.".into());
    }
    let filename = "hello-from-linux.txt".to_string();
    let script = format!(
        "set -e\nmkdir -p \"$HOME/AnyOS\"\nprintf '%s\\n' 'Hello from Linux! Written at {}.' 'This file was created inside Linux and collected into your Windows AnyOS folder.' > \"$HOME/AnyOS/{filename}\"\necho ANYOS_DEMO_OK\n",
        crate::clock::utc_rfc3339()
    );
    let mut ok = false;
    let finished = ssh_script(rec.ssh_port, &rec.user(), &script, |line| {
        if line.contains("ANYOS_DEMO_OK") {
            ok = true;
        }
    });
    if !finished || !ok {
        return Err(
            "Could not write the demo file inside Linux. Is the machine still running?".into(),
        );
    }
    pull_share(&rec)?;
    let host_path = rec.share_dir().join(&filename);
    if !host_path.is_file() {
        return Err(
            "The file was created in Linux but did not arrive in the Windows shared folder yet."
                .into(),
        );
    }
    crate::audit::record(
        "share.demo",
        &format!(
            "Collected {filename} from {} to Windows (shared folder demo)",
            rec.name
        ),
    );
    Ok(ShareDemoResult {
        filename: filename.clone(),
        host_path: host_path.display().to_string(),
        guest_path: format!("~/AnyOS/{filename}"),
        message: format!(
            "{filename} was written in ~/AnyOS inside {} and collected into your Windows shared folder.",
            rec.name
        ),
    })
}

/// Install a starter kit inside a freshly booted machine and drop its README in
/// the shared folder. Runs in the background; progress goes to the UI over the
/// same event channel as the desktop install.
fn run_profile(app: &tauri::AppHandle, id: &str, port: u16, user: &str, profile: &str) {
    let _task = crate::storage::begin_task(id, "Installing the starter kit", None);
    emit_provision(app, id, "running", "Waiting for the machine…");

    let mut reachable = false;
    for _ in 0..60 {
        if TcpStream::connect(("127.0.0.1", port)).is_ok() {
            reachable = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_secs(2));
    }
    if !reachable {
        emit_provision(app, id, "failed", "The machine did not come online.");
        return;
    }

    let Some(script) = crate::profiles::script(profile, user) else {
        return;
    };
    emit_provision(app, id, "running", "Installing your starter kit…");

    // sshd can accept the port before it accepts the key (cloud-init restarts
    // it on first boot), so a single attempt is not enough.
    let mut ok = false;
    for attempt in 0..10 {
        ok = ssh_script(port, user, &script, |line| {
            if line.starts_with("Setting up") || line.starts_with("Preparing") {
                emit_provision(
                    app,
                    id,
                    "running",
                    &line.chars().take(90).collect::<String>(),
                );
            }
        });
        if ok {
            break;
        }
        if attempt == 0 {
            emit_provision(app, id, "running", "Waiting for the machine to settle…");
        }
        std::thread::sleep(std::time::Duration::from_secs(6));
    }

    if ok {
        if let Ok(mut rec) = store::load(id) {
            rec.profile_done = true;
            let _ = store::save(&rec);
        }
        emit_provision(
            app,
            id,
            "done",
            "Starter kit ready — open START-HERE.md in your AnyOS folder",
        );
    } else {
        emit_provision(app, id, "failed", "The starter kit did not install.");
    }
}

#[derive(Serialize, Clone)]
struct ProvisionEvent {
    id: String,
    status: String,
    message: String,
}

fn emit_provision(app: &tauri::AppHandle, id: &str, status: &str, message: &str) {
    use tauri::Emitter;
    let _ = app.emit(
        "anyos://provision",
        ProvisionEvent {
            id: id.to_string(),
            status: status.to_string(),
            message: message.to_string(),
        },
    );
}

/// Run a script over the machine's SSH channel, reporting each output line.
pub(crate) fn ssh_script(
    port: u16,
    user: &str,
    script: &str,
    mut on_line: impl FnMut(&str),
) -> bool {
    let key = keys::private_key_path();
    if !key.exists() {
        return false;
    }
    let mut cmd = qemu::hidden_command(&qemu::host_tool("ssh"));
    cmd.args([
        "-i",
        &key.display().to_string(),
        "-p",
        &port.to_string(),
        "-o",
        "IdentitiesOnly=yes",
        "-o",
        "StrictHostKeyChecking=no",
        "-o",
        "UserKnownHostsFile=NUL",
        "-o",
        "BatchMode=yes",
        "-o",
        "ConnectTimeout=8",
        &format!("{user}@127.0.0.1"),
        "sh",
        "-c",
        "sh -s 2>&1",
    ]);
    // stderr is merged into stdout inside the guest, so a chatty package
    // manager can never fill an unread pipe and deadlock the session.
    cmd.stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null());

    let Ok(mut child) = cmd.spawn() else {
        return false;
    };
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(script.as_bytes());
    }
    if let Some(out) = child.stdout.take() {
        use std::io::BufRead;
        for line in std::io::BufReader::new(out).lines().map_while(Result::ok) {
            on_line(line.trim());
        }
    }
    child.wait().map(|s| s.success()).unwrap_or(false)
}

/// Result of growing a machine's virtual disk, shown by the storage alert and
/// the storage toast.
#[derive(Serialize, Clone, Debug)]
pub struct StorageExtendResult {
    pub vm_id: String,
    pub vm_name: String,
    pub extra_gb: u32,
    pub old_disk_gb: u32,
    pub new_disk_gb: u32,
    pub applied_live: bool,
    pub requires_restart: bool,
    pub guest_free_mb: Option<u64>,
    pub guest_total_mb: Option<u64>,
    pub message: String,
}

fn extend_slots() -> &'static Mutex<std::collections::HashSet<String>> {
    static SLOTS: OnceLock<Mutex<std::collections::HashSet<String>>> = OnceLock::new();
    SLOTS.get_or_init(Default::default)
}

struct ExtendSlot(String);

impl Drop for ExtendSlot {
    fn drop(&mut self) {
        if let Ok(mut slots) = extend_slots().lock() {
            slots.remove(&self.0);
        }
    }
}

/// HMP echoes the typed command, so look for QEMU's error wording only.
fn hmp_reply_failed(reply: &str) -> bool {
    let lower = reply.to_ascii_lowercase();
    [
        "could not",
        "error",
        "invalid",
        "no such",
        "not found",
        "not supported",
        "failed",
        "unable",
        "permission denied",
    ]
    .iter()
    .any(|needle| lower.contains(needle))
}

fn grow_guest_disk_live(ssh_port: u16, user: &str) -> (bool, Option<u64>, Option<u64>) {
    let mut total_mb = None;
    let mut free_mb = None;
    for _ in 0..6 {
        let mut done = false;
        let finished = ssh_script(ssh_port, user, DISK_GROW_SCRIPT, |line| {
            if let Some(rest) = line.strip_prefix("ANYOS_DISK_KB=") {
                let nums: Vec<u64> = rest
                    .split_whitespace()
                    .filter_map(|n| n.parse::<u64>().ok())
                    .collect();
                if nums.len() >= 3 {
                    total_mb = Some(nums[0] / 1024);
                    free_mb = Some(nums[2] / 1024);
                }
            }
            if line.contains("ANYOS_DISK_OK") {
                done = true;
            }
        });
        if finished && done {
            return (true, total_mb, free_mb);
        }
        std::thread::sleep(std::time::Duration::from_secs(2));
    }
    (false, total_mb, free_mb)
}

pub(crate) fn extend_vm_storage_inner(
    id: &str,
    extra_gb: Option<u32>,
) -> Result<StorageExtendResult, String> {
    if !extend_slots()
        .lock()
        .map(|mut s| s.insert(id.to_string()))
        .unwrap_or(false)
    {
        return Err("A storage extension is already running for this machine.".into());
    }
    let _slot = ExtendSlot(id.to_string());
    let mut rec = store::load(id).map_err(|e| e.to_string())?;
    let extra = extra_gb.unwrap_or(10);
    if extra == 0 || extra > 128 {
        return Err("Choose a storage extension between 1 GB and 128 GB.".into());
    }
    let old_disk_gb = rec.disk_gb;
    let new_disk_gb = old_disk_gb
        .checked_add(extra)
        .ok_or("The disk size is too large.")?;
    if new_disk_gb > crate::storage::MAX_DISK_GB {
        return Err(format!(
            "This machine already has {old_disk_gb} GB. The maximum virtual disk size is {} GB; free up space inside Linux instead.",
            crate::storage::MAX_DISK_GB
        ));
    }
    let host_free_mb = qemu::disk_free_mb(&store::data_dir());
    let host_need_mb = crate::storage::host_space_needed_mb(extra);
    if host_free_mb < host_need_mb {
        return Err(format!(
            "This PC has only {:.1} GB free on the drive that holds Linux machines. Extending by {extra} GB needs about {:.1} GB free so Windows keeps 4 GB of headroom. Free up space on this PC, then try again.",
            host_free_mb as f64 / 1024.0,
            host_need_mb as f64 / 1024.0
        ));
    }

    let running = record_alive(&rec);
    if !running {
        let qemu_img = qemu::find_qemu_img()
            .ok_or("The AnyOS engine is not ready. Finish the Getting AnyOS Ready setup first.")?;
        let disk = store::vm_dir(id).join("disk.qcow2");
        let out = qemu::hidden_command(&qemu_img)
            .args([
                "resize",
                &disk.display().to_string(),
                &format!("{new_disk_gb}G"),
            ])
            .output()
            .map_err(|e| e.to_string())?;
        if !out.status.success() {
            return Err(format!(
                "Could not grow the disk: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
        rec.disk_gb = new_disk_gb;
        rec.disk_grow_pending = true;
        store::save(&rec).map_err(|e| e.to_string())?;
        crate::storage::note_extended(id, 30);
        return Ok(StorageExtendResult {
            vm_id: id.to_string(),
            vm_name: rec.name.clone(),
            extra_gb: extra,
            old_disk_gb,
            new_disk_gb,
            applied_live: false,
            requires_restart: false,
            guest_free_mb: None,
            guest_total_mb: None,
            message: format!(
                "Disk grown from {old_disk_gb} GB to {new_disk_gb} GB. Linux will expand its filesystem the next time the machine starts."
            ),
        });
    }

    // Live growth: QEMU resizes the disk image and tells the guest's virtio
    // block device about the new capacity; then the guest grows its partition
    // and filesystem online through SSH (no reboot).
    let reply = hmp_read(
        rec.monitor_port,
        &format!("block_resize disk0 {new_disk_gb}G"),
    );
    if hmp_reply_failed(&reply) {
        return Err(
            "The running machine could not resize its disk. Stop the machine and use Tune to grow it (if it has restore points, delete them first).".into(),
        );
    }
    if rec.suspended {
        rec.disk_gb = new_disk_gb;
        rec.disk_grow_pending = true;
        store::save(&rec).map_err(|e| e.to_string())?;
        crate::storage::note_extended(id, 900);
        return Ok(StorageExtendResult {
            vm_id: id.to_string(),
            vm_name: rec.name.clone(),
            extra_gb: extra,
            old_disk_gb,
            new_disk_gb,
            applied_live: false,
            requires_restart: true,
            guest_free_mb: None,
            guest_total_mb: None,
            message: format!(
                "The machine is paused. Disk enlarged to {new_disk_gb} GB; after it restarts Linux will finish expanding the filesystem."
            ),
        });
    }
    let (grown, guest_total_mb, guest_free_mb) = grow_guest_disk_live(rec.ssh_port, &rec.user());
    rec.disk_gb = new_disk_gb;
    rec.disk_grow_pending = !grown;
    store::save(&rec).map_err(|e| e.to_string())?;
    crate::storage::note_extended(id, if grown { 25 } else { 900 });
    let message = if grown {
        match guest_free_mb {
            Some(free) => format!(
                "Storage extended by {extra} GB — Linux now has {new_disk_gb} GB total with {:.1} GB free.",
                free as f64 / 1024.0
            ),
            None => format!(
                "Storage extended by {extra} GB — Linux now has {new_disk_gb} GB total."
            ),
        }
    } else {
        format!(
            "Disk enlarged from {old_disk_gb} GB to {new_disk_gb} GB. Restart the machine to finish expanding the Linux filesystem."
        )
    };
    Ok(StorageExtendResult {
        vm_id: id.to_string(),
        vm_name: rec.name.clone(),
        extra_gb: extra,
        old_disk_gb,
        new_disk_gb,
        applied_live: grown,
        requires_restart: !grown,
        guest_free_mb,
        guest_total_mb,
        message,
    })
}

/// Grow a machine's virtual disk (and its Linux filesystem when running).
#[tauri::command]
pub async fn extend_vm_storage(
    id: String,
    extra_gb: Option<u32>,
) -> Result<StorageExtendResult, String> {
    tauri::async_runtime::spawn_blocking(move || extend_vm_storage_inner(&id, extra_gb))
        .await
        .map_err(|e| e.to_string())?
}

/// Change a machine's RAM, vCPU count and (if it is stopped) grow its disk.
/// RAM and vCPU apply on the next start; a disk resize is done immediately
/// while stopped and the guest grows its filesystem on the next boot.
#[allow(clippy::too_many_arguments)]
#[tauri::command]
pub fn update_vm_resources(
    state: State<'_, AppState>,
    id: String,
    memory_mb: u32,
    cpus: u32,
    disk_gb: u32,
    perf_mode: Option<String>,
    network_model: Option<String>,
    usb_enabled: Option<bool>,
) -> Result<VmView, String> {
    let mut rec = store::load(&id).map_err(|e| e.to_string())?;
    let cap = qemu::host_capacity();
    let max_mem = ((cap.memory_mb.saturating_sub(1024)) as u32).clamp(1024, 65_536);
    if memory_mb < 1024 || memory_mb > max_mem {
        return Err(format!(
            "Memory must be between 1 GB and {} GB on this PC (Windows keeps some RAM too).",
            max_mem / 1024
        ));
    }
    let max_cpus = cap.cpus.saturating_sub(1).clamp(1, 64);
    if cpus < 1 || cpus > max_cpus {
        return Err(format!(
            "Processors must be between 1 and {max_cpus} on this PC."
        ));
    }
    if disk_gb < rec.disk_gb {
        return Err(format!(
            "Disks can grow but not shrink. This machine already has {} GB.",
            rec.disk_gb
        ));
    }
    if disk_gb > 512 {
        return Err("Disks can be at most 512 GB.".into());
    }
    if disk_gb > rec.disk_gb {
        if child_running(&state, &id) || record_alive(&rec) {
            return Err("Stop the machine before growing its disk.".into());
        }
        let qemu_img = qemu::find_qemu_img()
            .ok_or("The AnyOS engine is not ready. Finish the Getting AnyOS Ready setup first.")?;
        let disk = store::vm_dir(&id).join("disk.qcow2");
        let out = qemu::hidden_command(&qemu_img)
            .args([
                "resize",
                &disk.display().to_string(),
                &format!("{disk_gb}G"),
            ])
            .output()
            .map_err(|e| e.to_string())?;
        if !out.status.success() {
            return Err(format!(
                "Could not grow the disk: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
        rec.disk_grow_pending = true;
    }
    rec.memory_mb = memory_mb;
    rec.cpus = cpus;
    rec.disk_gb = disk_gb;
    if let Some(mode) = perf_mode {
        rec.perf_mode = store::normalized_perf_mode(&mode).to_string();
    }
    // Network and USB hardware (item #44). Adapter model and controller
    // choices apply on the next start; a running QEMU cannot swap devices.
    if let Some(model) = network_model {
        rec.network_model = network_model_mode(&model);
    }
    if let Some(usb) = usb_enabled {
        rec.usb_enabled = usb;
    }
    store::save(&rec).map_err(|e| e.to_string())?;
    Ok(view(rec, &state))
}

/// Forward a TCP/UDP port on Windows loopback (127.0.0.1) to a port inside a
/// machine. Applied live through QEMU's monitor when the machine is running,
/// and saved to the machine record for every future start.
#[tauri::command]
pub fn add_port_forward(
    state: State<'_, AppState>,
    id: String,
    guest_port: u16,
    host_port: Option<u16>,
    protocol: Option<String>,
) -> Result<VmView, String> {
    let mut rec = store::load(&id).map_err(|e| e.to_string())?;
    let protocol = protocol
        .unwrap_or_else(|| "tcp".into())
        .trim()
        .to_ascii_lowercase();
    if protocol != "tcp" && protocol != "udp" {
        return Err("Choose TCP or UDP.".into());
    }
    if guest_port == 0 {
        return Err("Enter a guest port between 1 and 65535.".into());
    }
    let host_port = host_port.unwrap_or(guest_port);
    if host_port == 0 {
        return Err("Enter a Windows port between 1 and 65535.".into());
    }
    if rec.port_forwards.len() >= 32 {
        return Err("A machine can have at most 32 forwarded ports.".into());
    }
    let internal = [
        rec.ssh_port,
        rec.agent_port,
        rec.monitor_port,
        5900 + rec.vnc_display,
    ];
    if internal.contains(&host_port) {
        return Err(format!(
            "Port {host_port} is used internally by AnyOS for this machine. Choose another Windows port."
        ));
    }
    if host_port_owned_by_other_machine(&rec.id, host_port) {
        return Err(format!(
            "Port {host_port} is already reserved by another AnyOS machine. Choose another Windows port."
        ));
    }
    if rec
        .port_forwards
        .iter()
        .any(|f| f.host_port == host_port && f.protocol.eq_ignore_ascii_case(&protocol))
    {
        return Err(format!(
            "Port {host_port}/{protocol} is already forwarded for this machine."
        ));
    }
    if !forward_port_available(host_port, &protocol) {
        return Err(format!(
            "Port {host_port} is already in use on Windows. Choose another Windows port."
        ));
    }
    let running = child_running(&state, &id) || record_alive(&rec);
    if running {
        let _ = hmp_read(
            rec.monitor_port,
            &format!("hostfwd_add n0 {protocol}:127.0.0.1:{host_port}-:{guest_port}"),
        );
        let after = hmp_read(rec.monitor_port, "info usernet");
        if !usernet_has(&after, &protocol, host_port, guest_port) {
            return Err(format!(
                "The running machine could not open port {host_port}. Check that the port is free and try again."
            ));
        }
    }
    rec.port_forwards.push(store::PortForward {
        guest_port,
        host_port,
        protocol,
    });
    store::save(&rec).map_err(|e| e.to_string())?;
    Ok(view(rec, &state))
}

/// Remove a saved port forward, closing it in the running machine right away.
#[tauri::command]
pub fn remove_port_forward(
    state: State<'_, AppState>,
    id: String,
    host_port: u16,
    protocol: Option<String>,
) -> Result<VmView, String> {
    let mut rec = store::load(&id).map_err(|e| e.to_string())?;
    let protocol = protocol
        .unwrap_or_else(|| "tcp".into())
        .trim()
        .to_ascii_lowercase();
    let Some(pos) = rec
        .port_forwards
        .iter()
        .position(|f| f.host_port == host_port && f.protocol.eq_ignore_ascii_case(&protocol))
    else {
        return Err("That port forward is not in this machine's list.".into());
    };
    let running = child_running(&state, &id) || record_alive(&rec);
    if running {
        let _ = hmp_read(
            rec.monitor_port,
            &format!("hostfwd_remove n0 {protocol}:127.0.0.1:{host_port}"),
        );
        let after = hmp_read(rec.monitor_port, "info usernet");
        if usernet_has(
            &after,
            &protocol,
            host_port,
            rec.port_forwards[pos].guest_port,
        ) {
            return Err(format!(
                "The running machine did not release port {host_port}. Stop the machine and try again."
            ));
        }
    }
    rec.port_forwards.remove(pos);
    store::save(&rec).map_err(|e| e.to_string())?;
    Ok(view(rec, &state))
}

/// Turn a server image into a desktop, in the background, over SSH.
#[tauri::command]
pub fn provision_desktop(app: tauri::AppHandle, id: String) -> Result<(), String> {
    let rec = store::load(&id).map_err(|e| e.to_string())?;
    if !record_alive(&rec) {
        return Err("Start the machine first — the desktop is installed from inside it.".into());
    }
    let port = rec.ssh_port;
    let user = rec.user();

    std::thread::spawn(move || {
        let _task = crate::storage::begin_task(&id, "Installing the GNOME desktop", Some(1536));
        emit_provision(&app, &id, "running", "Waiting for the machine…");

        // The guest may still be booting when the button is pressed.
        let mut reachable = false;
        for _ in 0..60 {
            if TcpStream::connect(("127.0.0.1", port)).is_ok() {
                reachable = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_secs(2));
        }
        if !reachable {
            emit_provision(&app, &id, "failed", "The machine did not come online.");
            return;
        }

        // Same provisioning the manual spike used, minus the conffile trap:
        // gdm3 is configured by the package, then autologin is applied.
        let script = format!(
            r#"set -e
export DEBIAN_FRONTEND=noninteractive
echo "preparing"
sudo -n dpkg --configure -a || true
sudo -n apt-get update -y
echo "installing"
sudo -n apt-get install -y ubuntu-desktop-minimal
sudo -n systemctl set-default graphical.target
sudo -n systemctl enable gdm3
sudo -n systemctl mask --now systemd-networkd-wait-online.service || true
conf=/etc/gdm3/custom.conf
if [ -f "$conf" ]; then
  sed -i 's/^#\?AutomaticLoginEnable=.*/AutomaticLoginEnable=true/; s/^#\?AutomaticLogin=.*/AutomaticLogin={user}/' "$conf"
  grep -q '^AutomaticLoginEnable=' "$conf" || sed -i '/^\[daemon\]/a AutomaticLoginEnable=true\nAutomaticLogin={user}' "$conf"
fi
sudo -n dconf update || true
sudo -n systemctl start gdm3 || true
echo "ANYOS_DESKTOP_DONE"
"#
        );

        let mut ok = false;
        for attempt in 0..10 {
            ok = ssh_script(port, &user, &script, |line| {
                let message = if line.starts_with("Unpacking") || line.starts_with("Setting up") {
                    line.chars().take(90).collect::<String>()
                } else if line.contains("apt-get update") || line == "preparing" {
                    "Updating package lists…".into()
                } else if line == "installing" {
                    "Downloading the desktop…".into()
                } else {
                    return;
                };
                emit_provision(&app, &id, "running", &message);
            });
            if ok {
                break;
            }
            // Right after boot sshd accepts the TCP port before it accepts
            // the key (cloud-init restarts it), so one attempt is not enough.
            if attempt == 0 {
                emit_provision(&app, &id, "running", "Waiting for the machine to settle…");
            }
            std::thread::sleep(std::time::Duration::from_secs(6));
        }

        if ok {
            emit_provision(
                &app,
                &id,
                "done",
                "Desktop installed. The machine will show it after a restart.",
            );
        } else {
            emit_provision(&app, &id, "failed", "The desktop install did not finish.");
        }
    });

    Ok(())
}

fn read_log_tail(path: &Path, lines: usize) -> String {
    let Ok(bytes) = std::fs::read(path) else {
        return String::new();
    };
    let text = String::from_utf8_lossy(&bytes);
    let collected: Vec<&str> = text
        .lines()
        .map(str::trim_end)
        .filter(|l| !l.trim().is_empty())
        .collect();
    let start = collected.len().saturating_sub(lines);
    let mut out = collected[start..].join("\n");
    if out.len() > 12_000 {
        let mut cut = out.len() - 12_000;
        while cut < out.len() && !out.is_char_boundary(cut) {
            cut += 1;
        }
        out = format!("...\n{}", &out[cut..]);
    }
    out
}

/// Details and logs for a machine whose emulator exited unexpectedly
/// (item #100). The report is read-only; restarting or dismissing the crash
/// are separate explicit actions.
#[tauri::command]
pub fn crash_report(state: State<'_, AppState>, id: String) -> Result<CrashReport, String> {
    let rec = store::load(&id).map_err(|e| e.to_string())?;
    let running = child_running(&state, &id) || record_alive(&rec);
    let crashed = machine_crashed(&rec, running);
    let dir = store::vm_dir(&id);
    let start_log_path = dir.join("qemu-start.log");
    let console_log_path = dir.join("console.log");
    let start_log_tail = read_log_tail(&start_log_path, 60);
    let console_log_tail = read_log_tail(&console_log_path, 40);
    let hint = start_log_tail
        .lines()
        .rev()
        .find(|line| {
            let lower = line.to_ascii_lowercase();
            lower.contains("error")
                || lower.contains("failed")
                || lower.contains("could not")
                || lower.contains("panic")
        })
        .map(|line| line.trim().to_string());
    let summary = if crashed {
        format!(
            "{} stopped unexpectedly: the emulator process is no longer running, but its disk is still in place. {}",
            rec.name,
            hint.map(|h| format!("Last emulator log hint: {h}"))
                .unwrap_or_else(|| "No error text was written to the emulator log.".into())
        )
    } else if running {
        format!("{} is still running normally.", rec.name)
    } else {
        format!("{} was stopped normally and has not crashed.", rec.name)
    };
    Ok(CrashReport {
        vm_id: rec.id,
        name: rec.name,
        distro_name: rec.distro_name,
        crashed,
        disk_present: dir.join("disk.qcow2").is_file(),
        emulator_pid: rec.pid,
        start_log_path: start_log_path.display().to_string(),
        console_log_path: console_log_path.display().to_string(),
        start_log_tail,
        console_log_tail,
        summary,
    })
}

/// Dismiss a crash report without starting the machine. The next Start also
/// clears the stale pid automatically.
#[tauri::command]
pub fn dismiss_crash(state: State<'_, AppState>, id: String) -> Result<VmView, String> {
    let mut rec = store::load(&id).map_err(|e| e.to_string())?;
    if child_running(&state, &id) || record_alive(&rec) {
        return Err("That machine is still running, so there is no crash to dismiss.".into());
    }
    let was_crashed = machine_crashed(&rec, false);
    rec.pid = 0;
    rec.pid_start = 0;
    rec.suspended = false;
    rec.suspend_reason = None;
    store::save(&rec).map_err(|e| e.to_string())?;
    if was_crashed {
        crate::audit::record(
            "vm.crash_dismiss",
            &format!("Dismissed the crash report for {}", rec.name),
        );
    }
    Ok(view(rec, &state))
}

#[tauri::command]
pub async fn stop_vm(state: State<'_, AppState>, id: String) -> Result<(), String> {
    stop_vm_inner(&state, &id).await;
    Ok(())
}

pub(crate) async fn stop_vm_inner(state: &AppState, id: &str) {
    let rec = store::load(id).ok();
    let monitor_port = rec.as_ref().map(|r| r.monitor_port).unwrap_or(0);
    let pid = rec.as_ref().map(|r| r.pid).unwrap_or(0);
    let pid_start = rec.as_ref().map(|r| r.pid_start).unwrap_or(0);
    let child = state.children.lock().unwrap().remove(id);
    state.ws_ports.lock().unwrap().remove(id);

    // Collect the machine's working folder before it goes away, so nothing
    // saved in the guest is lost when the window closes. Safe-mode sessions
    // never had folder sync, so there is nothing to collect.
    if let Some(r) = rec.clone() {
        if !r.safe_mode {
            let _ = tauri::async_runtime::spawn_blocking(move || pull_share(&r)).await;
        }
    }

    let _ = tauri::async_runtime::spawn_blocking(move || match child {
        Some(mut c) => graceful_stop(&mut c, monitor_port),
        None => stop_orphan(monitor_port, pid, pid_start),
    })
    .await;

    // The process is gone: forget its pid and paused flag, so a recycled pid
    // can never make a dead machine look alive on the next start.
    if let Ok(mut r) = store::load(id) {
        r.pid = 0;
        r.pid_start = 0;
        r.suspended = false;
        r.suspend_reason = None;
        r.safe_mode = false;
        let _ = store::save(&r);
    }
    // Ephemeral machines (item 112) start from a clean overlay every time:
    // after a normal shutdown the overlay and its snapshots are discarded and
    // a brand-new copy-on-write disk is created from the base image.
    if rec.as_ref().map(|r| r.ephemeral).unwrap_or(false) {
        let id_owned = id.to_string();
        let name = rec.as_ref().map(|r| r.name.clone()).unwrap_or_default();
        let _ = tauri::async_runtime::spawn_blocking(move || match reset_overlay(&id_owned) {
            Ok(msg) => {
                crate::audit::record(
                    "vm.ephemeral_reset",
                    &format!("Ephemeral machine {name} was reset after shutdown ({msg})"),
                );
            }
            Err(e) => {
                crate::audit::record(
                    "vm.ephemeral_reset",
                    &format!("Ephemeral machine {name} could not be reset: {e}"),
                );
            }
        })
        .await;
    }
    if let Some(r) = rec {
        crate::audit::record("vm.stop", &format!("Stopped {}", r.name));
    }
}

/// Replace a stopped machine's overlay with a fresh copy-on-write disk backed
/// by the same base image (ephemeral reset / "Reset now", item 112).
pub(crate) fn reset_overlay(id: &str) -> Result<String, String> {
    let rec = store::load(id).map_err(|e| e.to_string())?;
    if record_alive(&rec) {
        return Err("Stop the machine before resetting its disk.".into());
    }
    let qemu_img = qemu::find_qemu_img().ok_or("The AnyOS engine is not ready.")?;
    let disk = store::vm_dir(id).join("disk.qcow2");
    let info = qemu::hidden_command(&qemu_img)
        .args(["info", "--output=json", &disk.display().to_string()])
        .output()
        .map_err(|e| e.to_string())?;
    if !info.status.success() {
        return Err(format!(
            "Could not read the machine's disk: {}",
            String::from_utf8_lossy(&info.stderr).trim()
        ));
    }
    let value: serde_json::Value =
        serde_json::from_slice(&info.stdout).map_err(|e| format!("Unexpected disk info: {e}"))?;
    let backing = rec
        .cloud_image
        .clone()
        .filter(|p| Path::new(p).is_file())
        .or_else(|| {
            value
                .get("backing-filename")
                .and_then(|v| v.as_str())
                .filter(|p| Path::new(p).is_file())
                .map(str::to_string)
        })
        .ok_or("This machine has no base image to reset from (snapshots only).")?;
    let virtual_size = value
        .get("virtual-size")
        .and_then(|v| v.as_u64())
        .filter(|v| *v > 0)
        .ok_or("The disk did not report its virtual size.")?;
    if disk.exists() {
        std::fs::remove_file(&disk).map_err(|e| format!("Could not remove the old disk: {e}"))?;
    }
    let size = format!("{virtual_size}");
    let out = qemu::hidden_command(&qemu_img)
        .args([
            "create",
            "-f",
            "qcow2",
            "-b",
            &backing,
            "-F",
            "qcow2",
            &disk.display().to_string(),
            &size,
        ])
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(format!(
            "Could not create a fresh disk: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    // The fresh overlay has an empty ~/AnyOS again. Drop the old sync baseline
    // so the next session pushes the kept Windows-side shared files into Linux
    // instead of treating them as deleted inside Linux and removing them.
    let _ = std::fs::remove_file(store::vm_dir(id).join("sync-state.json"));
    Ok(format!(
        "fresh {:.0} GB disk from {}",
        virtual_size as f64 / 1_073_741_824.0,
        Path::new(&backing)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("base image")
    ))
}

/// Turn an ephemeral machine on or off (item 112).
#[tauri::command]
pub fn set_vm_ephemeral(
    state: State<'_, AppState>,
    id: String,
    ephemeral: bool,
) -> Result<VmView, String> {
    let mut rec = store::load(&id).map_err(|e| e.to_string())?;
    rec.ephemeral = ephemeral;
    store::save(&rec).map_err(|e| e.to_string())?;
    Ok(view(rec, &state))
}

/// Reset a stopped ephemeral (or backed) machine to a clean disk right now.
#[tauri::command]
pub async fn reset_vm_now(state: State<'_, AppState>, id: String) -> Result<String, String> {
    let name = store::load(&id)
        .map(|r| r.name)
        .unwrap_or_else(|_| "machine".into());
    let id_for = id.clone();
    let message = tauri::async_runtime::spawn_blocking(move || reset_overlay(&id_for))
        .await
        .map_err(|e| e.to_string())??;
    crate::audit::record(
        "vm.ephemeral_reset",
        &format!("Reset {name} on demand ({message})"),
    );
    let _ = state;
    Ok(format!("{name} was reset to a clean disk ({message})."))
}

/// Turn the offline-practice network kill switch on or off (items 53 / 111).
/// On a running machine the firewall is applied live inside Linux; on a
/// stopped machine the choice is saved and applied on the next start.
#[tauri::command]
pub async fn set_vm_offline(
    state: State<'_, AppState>,
    id: String,
    offline: bool,
) -> Result<VmView, String> {
    let mut rec = store::load(&id).map_err(|e| e.to_string())?;
    let running = record_alive(&rec);
    if running {
        if rec.safe_mode {
            return Err(
                "This machine is in Safe mode (no agent or extras). Stop it and start normally to change the network policy."
                    .into(),
            );
        }
        let port = rec.ssh_port;
        let user = rec.user();
        let name = rec.name.clone();
        tauri::async_runtime::spawn_blocking(move || {
            crate::fileshare::apply_offline_policy(port, &user, offline)
        })
        .await
        .map_err(|e| e.to_string())??;
        crate::audit::record(
            "vm.offline",
            &format!(
                "{} offline practice mode for {name}",
                if offline { "Enabled" } else { "Disabled" }
            ),
        );
    }
    rec.offline = offline;
    store::save(&rec).map_err(|e| e.to_string())?;
    Ok(view(rec, &state))
}

/// Change the shared-folder permission mode (item 121): two-way sync,
/// Linux read-only (Windows -> Linux only) or Windows read-only
/// (Linux -> Windows only).
#[tauri::command]
pub fn set_share_permissions(
    state: State<'_, AppState>,
    id: String,
    mode: String,
) -> Result<VmView, String> {
    let mut rec = store::load(&id).map_err(|e| e.to_string())?;
    let normalized = store::normalize_share_mode(&mode).to_string();
    rec.share_mode = normalized.clone();
    store::save(&rec).map_err(|e| e.to_string())?;
    crate::audit::record(
        "share.permissions",
        &format!(
            "Shared folder for {} set to {}",
            rec.name,
            match normalized.as_str() {
                "readonly-linux" => "Linux read-only (Windows -> Linux)",
                "readonly-windows" => "Windows read-only (Linux -> Windows)",
                _ => "two-way sync",
            }
        ),
    );
    crate::agent::nudge_sync(&id);
    Ok(view(rec, &state))
}

/// Create (or return) the built-in first-hour tutorial machine (item 7): a
/// small Workbench desktop with the Student starter files that resets to a
/// clean disk on every shutdown and can be reset on demand.
#[tauri::command]
pub fn create_tutorial_vm(state: State<'_, AppState>) -> Result<VmView, String> {
    let rec = create_tutorial_vm_record()?;
    Ok(view(rec, &state))
}

/// Shared by the Library command and the action planner: return the existing
/// tutorial machine or create a fresh resettable one.
pub(crate) fn create_tutorial_vm_record() -> Result<store::VmRecord, String> {
    if let Some(existing) = store::list().into_iter().find(|r| r.tutorial && !r.builder) {
        return Ok(existing);
    }
    let base = store::workbench_image();
    if !base.is_file() {
        return Err(
            "AnyOS Workbench is not installed yet. Install it from the Library to start the tutorial."
                .into(),
        );
    }
    let name = unique_tutorial_name();
    let req = CreateVmRequest {
        name: name.clone(),
        distro_id: "anyos-workbench".into(),
        distro_name: "AnyOS Workbench (Tutorial)".into(),
        memory_mb: 4096,
        cpus: 4,
        disk_gb: WORKBENCH_MIN_DISK_GB,
        source_kind: "workbench".into(),
        iso_path: None,
        cloud_image: None,
        profile: None,
        firmware: None,
    };
    let mut rec = create_vm_inner(req)?;
    rec.tutorial = true;
    rec.ephemeral = true;
    rec.auto_tuned = true;
    store::save(&rec).map_err(|e| e.to_string())?;
    let _ = crate::onboarding::apply_role_preset(rec.id.clone(), "student".into());
    let rec = store::load(&rec.id).map_err(|e| e.to_string())?;
    crate::audit::record(
        "vm.tutorial",
        &format!("Created tutorial machine {name} (resets on shutdown)"),
    );
    Ok(rec)
}

fn unique_tutorial_name() -> String {
    let existing: Vec<String> = store::list()
        .into_iter()
        .map(|r| r.name.to_ascii_lowercase())
        .collect();
    if !existing.iter().any(|n| n == "try linux - tutorial") {
        return "Try Linux - Tutorial".into();
    }
    let mut n = 2;
    loop {
        let candidate = format!("Try Linux - Tutorial {n}");
        if !existing
            .iter()
            .any(|x| *x == candidate.to_ascii_lowercase())
        {
            return candidate;
        }
        n += 1;
    }
}

/// Change shared-folder sync controls for a machine (item 63).
#[tauri::command]
pub fn set_sync_controls(
    state: State<'_, AppState>,
    id: String,
    paused: Option<bool>,
    interval_secs: Option<u32>,
    excludes: Option<Vec<String>>,
) -> Result<VmView, String> {
    let mut rec = store::load(&id).map_err(|e| e.to_string())?;
    if let Some(paused) = paused {
        rec.sync_paused = paused;
    }
    if let Some(interval) = interval_secs {
        rec.sync_interval_secs = interval.clamp(2, 60);
    }
    if let Some(list) = excludes {
        let mut clean: Vec<String> = Vec::new();
        for item in list {
            let name = item.trim().to_string();
            if name.is_empty()
                || name.len() > 64
                || name == "."
                || name == ".."
                || name.contains('/')
                || name.contains('\\')
                || name.contains(':')
                || name.contains("..")
            {
                continue;
            }
            if !clean.iter().any(|c| c.eq_ignore_ascii_case(&name)) {
                clean.push(name);
            }
            if clean.len() >= 20 {
                break;
            }
        }
        rec.sync_excludes = clean;
    }
    store::save(&rec).map_err(|e| e.to_string())?;
    crate::agent::nudge_sync(&id);
    Ok(view(rec, &state))
}

/// Permanently overwrite a file with pseudo-random bytes (one pass) before a
/// secure delete. Thin overlays are small, so this is quick for fresh
/// machines and proportional to real disk use otherwise.
fn shred_file(path: &Path) -> std::io::Result<u64> {
    let meta = std::fs::metadata(path)?;
    if !meta.is_file() {
        return Ok(0);
    }
    let len = meta.len();
    let mut file = std::fs::OpenOptions::new().write(true).open(path)?;
    let mut state: u64 = 0x9E37_79B9_7F4A_7C15 ^ len ^ (std::process::id() as u64) << 32;
    let mut buf = vec![0u8; 4 * 1024 * 1024];
    let mut written = 0u64;
    use std::io::{Seek, SeekFrom, Write};
    file.seek(SeekFrom::Start(0))?;
    while written < len {
        for chunk in buf.as_chunks_mut::<8>().0 {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            chunk.copy_from_slice(&state.to_le_bytes());
        }
        let take = ((len - written) as usize).min(buf.len());
        file.write_all(&buf[..take])?;
        written += take as u64;
    }
    file.flush()?;
    let _ = file.sync_all();
    Ok(written)
}

#[tauri::command]
pub async fn delete_vm(
    state: State<'_, AppState>,
    id: String,
    shred: Option<bool>,
) -> Result<(), String> {
    let rec = store::load(&id).ok();
    let deleted_name = rec.as_ref().map(|r| r.name.clone());
    let ephemeral = rec.as_ref().map(|r| r.ephemeral).unwrap_or(false);
    stop_vm_inner(&state, &id).await;
    let dir = store::vm_dir(&id);
    if dir.exists() {
        if shred.unwrap_or(false) {
            // Secure wipe (item 120): overwrite every disk-size file in the
            // machine folder before anything is removed.
            let id_owned = id.clone();
            tauri::async_runtime::spawn_blocking(move || -> Result<u64, String> {
                let dir = store::vm_dir(&id_owned);
                let mut total = 0u64;
                if let Ok(entries) = std::fs::read_dir(&dir) {
                    for entry in entries.flatten() {
                        let path = entry.path();
                        let is_disk = path
                            .extension()
                            .and_then(|e| e.to_str())
                            .map(|e| {
                                e.eq_ignore_ascii_case("qcow2") || e.eq_ignore_ascii_case("img")
                            })
                            .unwrap_or(false);
                        if is_disk {
                            total += shred_file(&path).map_err(|e| {
                                format!("Could not overwrite {}: {e}", path.display())
                            })?;
                        }
                    }
                }
                Ok(total)
            })
            .await
            .map_err(|e| e.to_string())??;
        }
        std::fs::remove_dir_all(&dir).map_err(|e| e.to_string())?;
    }
    if let Some(name) = deleted_name {
        if shred.unwrap_or(false) && !ephemeral {
            crate::audit::record(
                "vm.delete",
                &format!("Deleted {name} with a secure wipe (disk overwritten before removal)"),
            );
        } else if shred.unwrap_or(false) {
            crate::audit::record("vm.delete", &format!("Deleted {name} with a secure wipe"));
        } else {
            crate::audit::record("vm.delete", &format!("Deleted {name}"));
        }
    }
    Ok(())
}
