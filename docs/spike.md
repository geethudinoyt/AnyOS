# Spike: does this architecture actually work?

The whole premise of AnyOS rests on four assumptions. Before writing product
code, each one was proven on real hardware (i9-13980HX, Windows 11 Home
26300, 31.6 GB RAM) with QEMU 11.1.0.

**Verdict: all four hold.** What follows is the evidence, the measurements, and
the traps that cost time so they never cost time again.

---

## 1. WHPX is fast enough to feel native

Windows Home ships with the Hyper-V Platform API, and QEMU can use it through
`-accel whpx`. No Hyper-V role, no WSL, no admin-only setup beyond the
"Windows Hypervisor Platform" optional feature.

Measured cold boot of Ubuntu 24.04.5 cloud image, 4 vCPU / 4 GB:

| Marker | Time from kernel start |
|---|---|
| Kernel decompressed, `Linux version` | 0.00 s |
| systemd up, targets reached | ~6.1 s |
| `cloud-init modules:final` finished | **26.2 s** |
| Interactive login prompt | ~27 s |

For comparison, the same image under WSL2 lands in the same range, and a
VirtualBox cold boot of the same image is typically 35–50 s. The guest feels
like a local machine because, for CPU-bound work, it is one: WHPX runs guest
code directly on the host cores.

### Trap: `-cpu host` and `-cpu max` crash WHPX

```
qemu-system-x86_64: WHPX: Unexpected VP exit code 4
```

Both `host` and `max` expose CPUID leaves that WHPX's VP exit handler does not
expect on this platform. The fix is to pin a concrete, modern, broadly
compatible model:

```
-cpu Skylake-Client-v4
```

This exposes AVX2, BMI, and the Skylake feature set — enough for every distro
we ship — while staying inside what WHPX handles. AnyOS standardizes on it.

---

## 2. Display over VNC + noVNC is good enough to be the product surface

QEMU's built-in VNC server is not a toy: it ships damage-region updates, so an
idle desktop costs almost nothing. Bridging it into the webview needs three
pieces:

```
QEMU  --VNC-->  127.0.0.1:59xx  --TCP-->  Rust WS proxy  --WebSocket-->  noVNC
```

- **QEMU VNC** binds to loopback only. It is never exposed to the network.
- **Rust proxy** is ~80 lines of `tokio-tungstenite`: accept a WebSocket, open
  a TCP socket to the VNC port, pump bytes both ways. It exists because a
  webview cannot open a raw TCP socket.
- **noVNC 1.7** decodes into a `<canvas>`. `scaleViewport = true` makes the
  guest fit the window at any size.

Measured on the live app: full 1920×1080 desktop at 30–60 fps, input latency
indistinguishable from a local VM, CPU cost of the proxy in the noise.

### Trap: the seed must not be a CD-ROM

The cloud-init NoCloud seed is a FAT filesystem labelled `CIDATA`. Attached as
`media=cdrom`, QEMU's optical driver refuses to read it and cloud-init reports
`DataSourceNone` — the guest boots but never gets a user, a hostname, or an
SSH key. It must be a block device:

```
-drive file=seed.img,format=raw,if=virtio,readonly=on
```

After the fix, the console reads:

```
cloud-init ... finished. Datasource DataSourceNoCloud [seed=/dev/vdb].
```

### Trap: never race the VNC port

`qemu-system` returns from `spawn()` long before it has bound port 5900+n.
Connecting immediately produces `ECONNREFUSED`, the WebSocket closes with code
1006, and noVNC sits on "Connecting" forever with no error. Two retries fix it
permanently:

1. `start_vm` polls the VNC port (100 ms × 80) before starting the proxy.
2. The proxy itself retries the upstream connect (100 ms × 100) per session.

---

## 3. A cloud image can be provisioned with zero user interaction

The flow a user sees is one button. Underneath:

1. Download `ubuntu-24.04-cloudimg-amd64.img` (592.5 MB) with progress.
2. `qemu-img create -f qcow2 -b <base> -F qcow2 disk.qcow2 20G` — a copy-on-write
   overlay, so the shared base image is never mutated and 20 GB costs 2 GB on
   disk until the guest fills it.
3. Generate one Ed25519 keypair per install (`%APPDATA%\AnyOS\keys`).
4. Write `user-data` / `meta-data` into an 8 MB FAT image labelled `CIDATA`.
5. Boot with the seed as `vdb`.

cloud-init creates user `anyos`, grants passwordless sudo, installs the public
key, and enables SSH. Verified end to end:

```
$ ssh -i %APPDATA%\AnyOS\keys\id_ed25519 -p <forwarded> anyos@127.0.0.1
CONNECTED
anyos
              total        used        free
Mem:           3913         435        3474
```

That SSH channel is the foundation for later features — "Open terminal",
file drag-and-drop, port forwarding — without any extra guest agent.

---

## 4. Lifecycle can be clean

- **Start** is idempotent: if the HMP monitor port answers, the machine is
  adopted instead of duplicated (survives an app restart).
- **Stop** sends `system_powerdown` over the HMP monitor so the guest shuts
  down like a real PC, then escalates to `kill` after 20 s.
- **Liveness** is a 300 ms TCP connect to the monitor port — no PID tables to
  go stale, no zombie processes.

---

## 5. A full desktop, and the traps between VNC and a usable keyboard

Getting the login prompt is easy. Getting a composited Wayland desktop that
accepts real input is where the traps live.

### Native resolution instead of an upscaled 1280×800

`virtio-vga` generates a 256-byte EDID from its `xres`/`yres` properties, and
the guest kernel parses it as a preferred mode:

```
-device virtio-vga,xres=1920,yres=1080,edid=on
```

`/sys/class/drm/card0-Virtual-1/modes` then starts at `1920x1080` and the
desktop maps close to 1:1 on a HiDPI panel instead of being stretched from
1280×800. (The EDID is a range-limits descriptor with a 1920×1080@75 detailed
timing; the kernel accepts it as-is.)

### Trap: `Display output is not active.`

The guest drew grey text on a black screen saying exactly that, and the DRM
connector reported `enabled=disabled`, `dpms=Off` while `gnome-shell` was alive.
Nothing was broken: mutter had blanked the output after idle, and gnome-shell
paints that placeholder into the last scanout so remote viewers do not stare at
a frozen frame. It is indistinguishable from "the compositor died" unless you
know to look at DPMS.

A desktop inside an app window must never dim or blank, and it cannot be woken
over a remote display. cloud-init writes it off for both the user and the
greeter:

```ini
[org/gnome/desktop/session]
idle-delay=uint32 0
```

into `/etc/dconf/db/local.d/` **and** `/etc/dconf/db/gdm.d/`, then `dconf update`.

### Trap: every modifier key silently vanishes

This is the one that makes the product feel broken. Typing `abc` worked, but
Ctrl+C did nothing, Shift+d produced `d`, and Super+arrow never snapped a
window. Pressing Shift in the guest terminal and reading the result proved the
modifier never arrived:

```
anyos@anyos:~$ ccabcd        # Ctrl+C gave "c", Shift+d gave "d"
```

The cause is QEMU's **extended key event** message. noVNC sends it whenever it
has an XT scancode for the key — which is every real keyboard event — and on
QEMU 11 that path delivers the base key without modifier state. The plain X11
keysym path is correct, and it also preserves the host layout, so AnyOS pins
the flag for the life of the session:

```ts
Object.defineProperty(client, "_qemuExtKeyEventSupported", {
  get: () => false,
  set: () => {},
});
```

After that, Ctrl+C gives `^C`, Shift+d gives `D`, and shortcuts work.

### Trap: noVNC sizes its canvas from its container

With the canvas inside a grid container, the canvas sized the container and the
container sized the canvas; the framebuffer ended up 3520×1980 and only the
top-left corner was visible at ~1.8× zoom. The container must be pinned:

```css
.rfb-target { position: absolute; inset: 0; min-width: 0; min-height: 0; }
```

### Trap: a screenshot of the webview can lie

`Page.captureScreenshot` repeatedly returned a frame from minutes earlier while
the guest was live. The cause was not noVNC: an occluded window stops
compositing, so the cached surface never advances. `Page.bringToFront` before
the capture fixes it. Reading pixels back with `getImageData` is the ground
truth for whether the stream itself is current.

### Trap: the guest clock is in the wrong timezone

Windows reports timezones as CLDR zone names, and a few of those are legacy
aliases that current tzdata no longer ships. India comes back as
`Asia/Calcutta`, while Ubuntu 24.04 only contains `Asia/Kolkata`, so
cloud-init's own `timezone:` module fails with:

```
OSError: Invalid timezone Asia/Calcutta, no file found at /usr/share/zoneinfo/Asia/Calcutta
```

Hard-coding a translation table would age badly. Instead the guest resolves the
alias from its own link table, which is what tzdata ships anyway:

```
L Asia/Kolkata Asia/Calcutta
```

so `awk` over `/usr/share/zoneinfo/tzdata.zi` turns any alias into a real zone
before `timedatectl set-timezone`. A clock five hours off is the fastest way to
break the illusion that this is your own machine.

### Trap: never pre-create a package's conffile

The obvious way to turn on autologin is to write `/etc/gdm3/custom.conf` with
`write_files`. It works — until someone installs `gdm3` afterwards, at which
point dpkg stops with a conffile prompt:

```
Configuration file '/etc/gdm3/custom.conf'
*** custom.conf (Y/I/N/O/D/Z) [default=N] ? dpkg: error processing package gdm3 (--configure)
```

Under `DEBIAN_FRONTEND=noninteractive` that answers itself and the package is
left **unconfigured**, so the `gdm` user is never created, `generate-config`
fails with `install: invalid user 'gdm'`, and `gdm.service` dies in
`ExecStartPre`. The symptom is a black screen and no display manager at all.

Write the setting in `runcmd` instead, and only once the file exists:

```sh
conf=/etc/gdm3/custom.conf
if [ -f "$conf" ]; then
  sed -i 's/^#\?AutomaticLoginEnable=.*/AutomaticLoginEnable=true/' "$conf"
  grep -q '^AutomaticLoginEnable=' "$conf" ||
    sed -i '/^\[daemon\]/a AutomaticLoginEnable=true\nAutomaticLogin=anyos' "$conf"
fi
```

This leaves the distro's file intact, is idempotent, and is a no-op on a
server image where GDM is not installed yet.

### Trap: `systemd-networkd-wait-online` hides the desktop for two minutes

A freshly provisioned server image boots to a login prompt in 26 seconds. After
`ubuntu-desktop-minimal` is installed, the same machine sometimes sits on the
boot log for **two minutes** before GDM appears. Nothing is hung:

```
systemd-networkd-wait-online[775]: Timeout occurred while waiting for network connectivity.
```

Installing the desktop pulls in NetworkManager, and netplan then renders the
network config for NM. `systemd-networkd` manages no interfaces at all, so its
`wait-online` companion waits for a network it will never see — and because
`cloud-final` wants `network-online.target`, `multi-user.target` (and therefore
`graphical.target` and GDM) is held back the whole time. `ip addr` shows the
guest already has its lease; only the wait is stuck.

The unit is a leftover from the server image and means nothing on a desktop, so
it is masked at provision time:

```sh
systemctl mask --now systemd-networkd-wait-online.service
```

Boot to desktop goes back to ~40 s.

### No 3D acceleration through VNC (known limit)

`virtio-vga-gl` exists, but virgl needs a GL-capable display backend, and VNC is
not one — with `-display none` plus `-vnc` there is no GL context to share, so
the guest runs `llvmpipe`. 2D is fine; anything GL-heavy is slow. Lifting this
needs a native presenter (shared D3D11 texture) or a GPU-capable remote
protocol, and it is on the roadmap rather than in v1.

---

## Numbers that matter

| | |
|---|---|
| Base image download | 592.5 MB |
| Disk after first boot | 2.0 GB (20 GB virtual, qcow2) |
| Disk with GNOME installed | 6.5 GB used of 20 GB |
| Cold boot to login | ~27 s |
| Cold boot to GNOME desktop | ~45 s including autologin |
| VM RAM | 4 GB (configurable 2–32 GB) |
| vCPU | 4 (configurable 2–16) |
| Guest resolution | 1920×1080 from a generated EDID |
| Window | 1320×787 CSS, exactly 16:9 content |

## What this proves

The hard part of AnyOS is not the UI — it is whether a Windows app can hand a
user a Linux machine that boots in seconds, draws at full resolution, accepts
input, and shuts down cleanly, with no admin prompt and no manual setup. It
can.

---

## 6. Shared folders without a filesystem driver

The obvious bridges are unavailable on a stock Windows QEMU build:

- `-virtfs` reports **"virtfs support is disabled"** (no 9p).
- virtiofs needs `virtiofsd`, which is Linux-only.
- SMB sharing would need a local Windows account and admin rights.

So the first attempt was QEMU's `vvfat`, which exposes a host directory as a FAT
disk. It works for reads and for individual guest writes, which is seductive:

```
-drive file=fat:rw:C:\Users\you\AnyOS\machine,format=raw,if=virtio
```

Two problems killed it. QEMU's `-drive` parser splits the value on **spaces**, so
a folder called `Ubuntu 24.04 LTS` becomes `...\AnyOS\Ubuntu` and QEMU exits with
`Could not read directory`. And because the FAT listing is built once at device
realisation, files added on the host while the machine runs never appear in the
guest. Pushing them through SSH made the guest `cp` into the vvfat disk, which
aborted the whole VM — a filesystem driver that can take the machine down with it
is not shippable.

The shipped design keeps the two side simple: a real `~/AnyOS` directory in the
guest and a real folder on Windows, with `tar` over the existing SSH channel for
send and collect, plus an automatic collect inside `stop_vm`. No image, no cache,
no driver, and nothing that can abort a machine.

## 7. 3D: measured, and why it is not in v1

`-device virtio-vga-gl -display egl-headless` *does* start on this build, and the
guest even reports `+virgl`:

```
[drm] features: +virgl +edid -resource_blob -host_visible
```

but every command fails on the host side:

```
virtio_gpu_virgl_process_cmd: ctrl 0x103, error 0x1203
```

and QEMU can no longer produce a `screendump` at all, so VNC has no pixels to
show. The two backends are mutually exclusive in practice: virgl needs a GL
display backend, and VNC is not one.

Real acceleration therefore needs a native presenter — a GL-capable QEMU window
(SDL/GTK with `gl=on`) reparented into the AnyOS window with Win32 `SetParent`.
That is a project of its own, so v1 ships software rendering and offers more
vCPUs in Settings for the workloads where it matters.

## 8. HMP commands need the prompt, not the socket

Suspend looked implemented and did nothing. The machine card said "Suspended",
the flag was saved, and QEMU kept running:

```
$ echo "info status" | nc 127.0.0.1 5381
VM status: running
```

The monitor socket is not a pipe. QEMU prints its banner and a `(qemu) ` prompt
the moment you connect, so a reader that stops at the first prompt returns
*before* the command is executed — and closing the socket right after `write`
can drop the command entirely. Both mistakes are silent.

The fix is to drain the socket until it goes quiet (120 ms of no data, capped at
2.5 s) and to send every command through that path:

```rust
let _ = s.write_all(format!("{cmd}\n").as_bytes());
loop { match s.read(&mut chunk) {
    Ok(0) => break,
    Ok(n) => last = Instant::now(),
    Err(WouldBlock | TimedOut) if last.elapsed() > 120ms => break,
    ...
}}
```

With that, `stop` really pauses (`VM status: paused`), `cont` resumes, and
`system_powerdown` reaches the guest on the first try.

## 9. Student starter kits

Each kit is an apt transaction plus a `START-HERE.md` written into the shared
folder. The only real risk is a package name that does not exist in the target
release, so every kit is validated with `apt-get install -s` before shipping —
simulation resolves names without installing:

```
sudo apt-get install -s build-essential git curl vim tmux htop gdb \
  python3-pip python3-venv sqlite3 nodejs npm cmake python3-numpy \
  python3-serial minicom gcc-arm-none-eabi python3-pandas jupyter-notebook
```

No "Unable to locate package" for any of them on Ubuntu 24.04.

## 10. The guest agent: two traps worth remembering

**A port forward does not reach the guest's loopback.** `hostfwd=tcp:127.0.0.1:PORT-:7788`
forwards to the guest's *NAT address* (`10.0.2.15`), not to `127.0.0.1` inside
the guest. An agent bound to loopback is therefore unreachable from the host even
though the forwarded port is listening:

```
LISTEN 0 5 127.0.0.1:7788 0.0.0.0:*      # inside the guest
$ curl 127.0.0.1:PORT/health             # host: empty reply
```

The agent binds the guest's NAT interface instead (QEMU user-mode networking has
no route from the LAN) and authenticates every request with a per-machine token,
so the exposure is "anything already running in this VM", which is no privilege
the user does not already have.

**`include_str!` is compile-time.** Editing `agent/anyos-agent.py` and restarting
the app ships the *old* agent, because only `.rs` files trigger a rebuild and the
Python is baked into the binary. Touch a Rust file (or bump a constant) when the
agent changes; every boot reinstalls the embedded copy into the guest, so the
upgrade path is automatic once the binary is right.

## 11. File sync: two ways to get it wrong

**Timestamps are the whole protocol.** Copy a file without preserving its mtime
and the destination looks newer than the source on the next tick, so it copies
back. Two machines, a three-second timer and a 4 GB workspace later, that is an
infinite copy loop. Both directions preserve the timestamp: the host uses
`File::set_times`, and the agent accepts `?m=<epoch>` on `PUT` and calls
`os.utime`.

```rust
// host pull
set_mtime(&target, e.mtime);
// host push
.query(&[("p", &e.p), ("m", &format!("{:.3}", e.mtime))])
```

**"Missing" is not "deleted".** A manifest that arrives empty — agent restarting,
folder not created yet — looks exactly like "the user deleted everything". So
deletions only run when both manifests are non-empty, only for paths recorded in
a per-machine `sync-state.json`, and only while the surviving copy is unchanged
(same size, not newer than last sync). An edited file that is then deleted is
treated as an edit and restored, not destroyed.

## 12. Making software rendering carry heavy 3D

`llvmpipe` is the renderer until a GL presenter exists, so the job is to stop
paying for things that do not have to cost anything.

| Knob | Effect | Evidence |
|---|---|---|
| `-smp N,sockets=1,cores=N,threads=1` | one socket, real cores | `lscpu`: `Socket(s): 1`, `Core(s) per socket: 4` |
| `-accel whpx,kernel-irqchip=on` | interrupts stay in the kernel | boots; VNC, net, agent all live |
| `hv-time,hv-vapic,hv-relaxed,hv-spinlocks=0x1fff` | paravirtual clocks and locks | guest clocksource becomes `hyperv_clocksource_tsc_page` |
| QEMU at `ABOVE_NORMAL_PRIORITY_CLASS` | the renderer beats Explorer to the scheduler | `Get-Process`: `priority=AboveNormal` |
| `LP_NUM_THREADS`, `MESA_GLTHREAD`, `MESA_SHADER_CACHE_DIR` | every core, threaded GL, no shader recompile | `/etc/environment.d/90-anyos-performance.conf` |
| `cache=writeback,discard=unmap,detect-zeroes=unmap` | batched writes, space returned | guest `fstrim` frees host space |
| scheduler `none`, `vm.max_map_count=1048576` | no seek penalty, big files map | `/sys/block/vda/queue/scheduler` = `[none]` |

Two traps:

**Hidden command flags are not free.** `creation_flags(CREATE_NO_WINDOW |
BELOW_NORMAL_PRIORITY_CLASS)` applies to *every* helper, including the emulator,
because they share one launcher. The emulator is raised after spawn with
`SetPriorityClass`, which overrides the creation flag; helpers stay quiet.

**EDID time is boot time.** `xres`/`yres` are fixed when QEMU starts, so the
screen shape has to travel with `start_vm`. The frontend sends
`screen.width/height` in CSS pixels (that is what noVNC draws into), Rust rounds
to a multiple of 8, and the guest picks it as the preferred mode. On this
1706x1066 screen the guest now advertises `1704x1064` first and fills the screen
with no letterbox. A machine that has already saved a `monitors.xml` keeps its
old mode; new machines get the correct one, which is the right trade.

## 13. One monitor socket, many connections

The HMP monitor is a chardev socket with a single client slot. Three callers
were connecting to it: the pause/resume commands, `monitor_alive` as a liveness
probe, and the folder-sync loop (every three seconds). When the probe and a
command overlapped, QEMU refused one of them. The visible symptom was nasty and
rare: a suspended machine looked alive, the Resume button did nothing, and the
record still said "suspended" afterwards.

The fix is not a longer timeout, it is not asking the socket the question:

- The pid is stored when QEMU is spawned (`rec.pid`), and `record_alive` checks
  the process with `OpenProcess` + `GetExitCodeProcess`. A handle cannot be
  raced by anything else in the app.
- Records written before pids had a value fall back to the TCP probe.
- `stop` and `cont` are now *verified*: send, then read `info status` and only
  write the record when it says `paused` or `running`. Three attempts, 80 ms
  apart. A dropped command no longer leaves the UI claiming a state the machine
  is not in.
- Stop clears `pid` and `suspended`, so a recycled pid can never make a dead
  machine look alive on the next launch.

Measured after the change: stop -> `pid=0`, start -> `pid=45588`, suspend ->
`VM status: paused`, resume -> `VM status: running`.

## 14. The GL presenter: measured, not assumed

The earlier verdict ("VNC cannot carry 3D") was right, but the follow-up question
was open: can a native GL window be embedded? Four checks, all run on this
machine.

| Check | Result |
|---|---|
| `-display gtk,gl=on` / `sdl,gl=on` with `virtio-vga-gl` starts | yes, ANGLE (D3D11) initialises |
| guest negotiates virgl | `[drm] features: +virgl +edid -resource_blob -host_visible` |
| it is faster | **glmark2 score 129 vs 63** on llvmpipe (2.05x) |
| it can be embedded | `SetParent` + `WS_CHILD` from the app process, parent verified |

Per-scene difference is much larger than the score: terrain 3 FPS -> 57 FPS,
jellyfish 41 -> 100, shadow 58 -> 99. Shader-heavy scenes are where llvmpipe
falls off a cliff.

### Three traps that cost hours

**1. `Start-Process -ArgumentList` splits strings.** `-name "AnyOS GL spike"`
became three arguments; QEMU treated `GL` as a disk image and reported
`GL: Could not open 'GL'`, which looks exactly like a missing GL library. It
was a test harness bug. Use single-token names in probes.

**2. The tool harness kills child processes when the call ends.** A QEMU started
by one command is gone by the next, with no error and no panic. Boot, run and
measure inside one process (`scripts/gl-spike.ps1`).

**3. Two Win32 conditions for embedding.** A window keeps `WS_POPUP` until you
set `WS_CHILD`; without it `SetParent` stores a parent but `GetParent` stays 0
and nothing is clipped. And `SetParent` refuses windows with different DPI
awareness contexts: SDL defaults to unaware, so QEMU is launched with
`SDL_WINDOWS_DPI_AWARENESS=permonitorv2` to match the app.

With both, the app gets `parent=<app hwnd>`, `visible=1`, and the guest desktop
paints inside the AnyOS window.

### What is still missing

The presenter is proven but not wired: a setting, attach/detach on open/close,
resize on window changes, hiding the child when the desktop is closed, and a
fallback to VNC for machines created before the flag. Until that lands, the
shipped default stays VNC and the GL path is an experiment with a probe.

### The fourth check failed on presentation

Parenting succeeds — the window tree says `parent=<app hwnd>`, visible, sized to
the display area — but the guest renders **black** once embedded. Forcing a
swap-chain resize does not help; a fresh start with a single window does not
help either. ANGLE's D3D11 flip-model swap chain stops presenting when its
window becomes a child.

That makes the current design a no-go, and it is why Hardware 3D is not a
shipped setting: the presenter is kept behind `ANYOS_GL_PRESENTER=1` and every
machine falls back to VNC. The measurements stand (2.05x, 19x on terrain), and
the remaining paths are:

1. a **borderless top-level window** positioned over the app (no reparenting,
   so D3D keeps presenting; own the z-order and focus),
2. a custom presenter that blits the guest scanout into the app's own device,
3. a QEMU build with a Windows-friendly GL backend.

Option 1 is the cheapest next experiment.

### The fix: an owned top-level window, not a child

The child-window route was the mistake. A window that is **owned** by the app
(`GWLP_HWNDPARENT`), borderless and marked `WS_EX_TOOLWINDOW`, stays above the
app, follows it, stays out of Alt+Tab — and keeps presenting, because it is
still a top-level window.

Verified in the app with `ANYOS_GL_PRESENTER=1`: the toolbar reads
`Ubuntu Clean · Hardware 3D · Power off` and below it the guest's own console
(`Ubuntu 24.04.5 LTS anyos tty1`, `anyos login:`) is rendered by the GPU, no
VNC involved. Leaving the desktop hides both SDL windows and leaves QEMU
running, so reopening is instant.

What still differs from VNC, and why the flag stays for now: the guest owns the
keyboard while its window has focus, so app shortcuts only work from the
toolbar; and clipboard sharing is VNC-only. Both need a native bridge before
Hardware 3D can be a normal setting.
