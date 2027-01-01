#!/usr/bin/env bash
# Build the downloadable AnyOS Workbench base image.
#
# Runs on a Linux host with QEMU (KVM when available, TCG otherwise). It boots
# the official Debian 13 cloud image with a throwaway cloud-init builder
# account, installs the curated desktop/tool set over SSH, applies the AnyOS
# guest files, strips build identity, powers off cleanly and flattens the
# result into a standalone zstd-compressed qcow2.
#
# Requires: qemu-system-x86, qemu-utils, cloud-image-utils, openssh-client,
#           curl, sha512sum, tar, ssh-keygen, python3
# Run from the repository root:
#   VERSION=0.15.0 bash scripts/build-workbench.sh
# Output: dist/content-src/anyos-workbench-${VERSION}.qcow2 (under GitHub's 2 GiB limit)
set -euo pipefail

VERSION="${VERSION:-0.15.0}"
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
WORK="${WORK:-$ROOT/dist/workbench-build}"
OUT="${OUT:-$ROOT/dist/content-src/anyos-workbench-${VERSION}.qcow2}"
BASE_URL="https://cloud.debian.org/images/cloud/trixie/latest/debian-13-genericcloud-amd64.qcow2"
BASE_DIR="${BASE_URL%/*}"
BASE_NAME="${BASE_URL##*/}"

for tool in qemu-system-x86_64 qemu-img cloud-localds ssh ssh-keygen curl python3; do
  if ! command -v "$tool" >/dev/null 2>&1; then
    echo "Required tool '$tool' is missing. Install qemu-system-x86, qemu-utils, cloud-image-utils and openssh-client." >&2
    exit 1
  fi
done

mkdir -p "$WORK" "$(dirname "$OUT")"
chmod 700 "$WORK"
BASE="$WORK/debian-13-genericcloud-amd64.qcow2"

if [[ ! -f "$BASE" ]]; then
  echo "Downloading Debian 13 cloud image..."
  curl -fL --retry 5 --retry-delay 2 -o "$BASE.part" "$BASE_URL"
  mv "$BASE.part" "$BASE"
fi
# Debian's trixie/latest image rolls to new point releases, so a hard-coded
# checksum goes stale and breaks every release build. Fetch the signed-file
# manifest from the same official directory and pin the download to the
# current entry before booting it.
SUMS="$WORK/debian-13-SHA512SUMS"
echo "Fetching Debian 13 checksums..."
curl -fsSL --retry 5 --retry-delay 2 -o "$SUMS.part" "$BASE_DIR/SHA512SUMS"
mv "$SUMS.part" "$SUMS"
EXPECTED_SHA512="$(awk -v name="$BASE_NAME" '$2 == name { print $1; exit }' "$SUMS")"
if [[ -z "$EXPECTED_SHA512" ]]; then
  echo "Could not find $BASE_NAME in $BASE_DIR/SHA512SUMS" >&2
  exit 1
fi
echo "$EXPECTED_SHA512  $BASE" | sha512sum -c -

DISK="$WORK/workbench-overlay.qcow2"
SEED="$WORK/seed.img"
LOG="$WORK/console.log"
PIDFILE="$WORK/qemu.pid"
UPLOAD_DIR="$WORK/upload"
SSH_DIR="$WORK/ssh"

rm -rf "$UPLOAD_DIR" "$SSH_DIR"
rm -f "$DISK" "$SEED" "$LOG" "$PIDFILE" "$BASE.part"
mkdir -p "$UPLOAD_DIR" "$SSH_DIR"
chmod 700 "$SSH_DIR"

# Grow through an overlay so the downloaded base is never modified. Cloud-init's
# growpart expands the root filesystem to this 40 GiB disk on first boot.
qemu-img create -f qcow2 -b "$BASE" -F qcow2 "$DISK" 40G >/dev/null

echo "Preparing cloud-init builder seed..."
KEY="$SSH_DIR/id_ed25519"
ssh-keygen -q -t ed25519 -N "" -C "anyos-workbench-builder" -f "$KEY"
PUBKEY="$(cat "$KEY.pub")"

cat > "$UPLOAD_DIR/user-data" <<EOF
#cloud-config
hostname: anyos-workbench-builder
preserve_hostname: false
users:
  - name: builder
    gecos: AnyOS Workbench Builder
    groups: [sudo]
    sudo: "ALL=(ALL) NOPASSWD:ALL"
    shell: /bin/bash
    lock_passwd: true
    ssh_authorized_keys:
      - $PUBKEY
ssh_pwauth: false
package_update: false
package_upgrade: false
EOF
cat > "$UPLOAD_DIR/meta-data" <<'EOF'
instance-id: anyos-workbench-build
local-hostname: anyos-workbench-builder
EOF
cloud-localds "$SEED" "$UPLOAD_DIR/user-data" "$UPLOAD_DIR/meta-data"

SSH_PORT="$(python3 - <<'PY'
import socket
s = socket.socket()
s.bind(("127.0.0.1", 0))
print(s.getsockname()[1])
s.close()
PY
)"
SSH_OPTS=(
  -i "$KEY" -p "$SSH_PORT"
  -o IdentitiesOnly=yes
  -o StrictHostKeyChecking=no
  -o UserKnownHostsFile=/dev/null
  -o LogLevel=ERROR
  -o BatchMode=yes
  -o ConnectTimeout=8
)

QPID=""
cleanup() {
  if [[ -n "$QPID" ]] && kill -0 "$QPID" 2>/dev/null; then
    kill "$QPID" 2>/dev/null || true
    sleep 1
    kill -9 "$QPID" 2>/dev/null || true
  fi
}
trap cleanup EXIT

ACCEL_ARGS=(-accel kvm -cpu host)
if [[ ! -r /dev/kvm || ! -w /dev/kvm ]]; then
  echo "KVM is not accessible; falling back to software emulation (slow)."
  ACCEL_ARGS=(-accel tcg,thread=multi -cpu max)
fi
CORES="$(nproc)"
if [[ "$CORES" -gt 8 ]]; then CORES=8; fi

echo "Booting Debian 13 builder VM (${CORES} vCPU, KVM=$( [[ -w /dev/kvm ]] && echo yes || echo no )) ..."
qemu-system-x86_64 \
  "${ACCEL_ARGS[@]}" \
  -smp "$CORES" -m 4096 -machine q35 -rtc base=utc \
  -drive "file=$DISK,if=virtio,format=qcow2,cache=writeback,discard=unmap,detect-zeroes=unmap" \
  -drive "file=$SEED,format=raw,if=virtio,readonly=on" \
  -netdev "user,id=n0,hostfwd=tcp:127.0.0.1:${SSH_PORT}-:22" \
  -device virtio-net-pci,netdev=n0 \
  -device virtio-rng-pci \
  -display none -serial "file:$LOG" -monitor none \
  -daemonize -pidfile "$PIDFILE" -name anyos-workbench-build
QPID="$(cat "$PIDFILE")"

ready=0
for _ in $(seq 1 90); do
  if ssh "${SSH_OPTS[@]}" builder@127.0.0.1 'echo READY' 2>/dev/null | grep -q READY; then
    ready=1
    break
  fi
  if ! kill -0 "$QPID" 2>/dev/null; then
    echo "Builder VM exited before SSH became ready:" >&2
    tail -n 40 "$LOG" >&2 || true
    exit 1
  fi
  sleep 2
done
if [[ "$ready" != 1 ]]; then
  echo "Timed out waiting for the builder VM to accept SSH:" >&2
  tail -n 60 "$LOG" >&2 || true
  exit 1
fi
ssh "${SSH_OPTS[@]}" builder@127.0.0.1 \
  'cloud-init status --wait >/dev/null 2>&1 || true; echo CLOUD_INIT_READY'

echo "Uploading guest files..."
tar -C "$ROOT/image" -cf - . | ssh "${SSH_OPTS[@]}" builder@127.0.0.1 \
  'rm -rf /tmp/anyos-image && mkdir -p /tmp/anyos-image && tar -C /tmp/anyos-image -xf -'

echo "Installing Debian packages inside the builder VM (this is the long step)..."
ssh "${SSH_OPTS[@]}" builder@127.0.0.1 'bash -s' <<'INSTALL_PACKAGES'
set -euo pipefail
export DEBIAN_FRONTEND=noninteractive
sudo -n env DEBIAN_FRONTEND=noninteractive apt-get update -qq
sudo -n env DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
  xfce4 xfce4-terminal xfce4-goodies thunar lightdm lightdm-gtk-greeter \
  xserver-xorg xserver-xorg-video-fbdev xserver-xorg-video-vesa \
  linux-image-amd64 \
  dbus-x11 network-manager network-manager-gnome \
  pulseaudio pulseaudio-utils alsa-utils \
  podman podman-compose uidmap passt nftables aardvark-dns pkg-config \
  fonts-dejavu fonts-liberation fonts-noto-color-emoji \
  firefox-esr thunderbird libreoffice libreoffice-gtk3 evince file-roller \
  git build-essential python3 python3-tk python3-pip python3-venv python3-numpy \
  python3-matplotlib nodejs npm golang-go gcc g++ gdb cmake make \
  sqlite3 vim nano tmux htop jq ripgrep curl wget unzip zip rsync \
  openssh-client man-db manpages less tree \
  gimp inkscape krita ffmpeg vlc imagemagick audacity \
  nmap tcpdump tshark keepassxc filezilla remmina gparted timeshift \
  gcc-arm-none-eabi binutils-arm-none-eabi gdb-multiarch avrdude avr-libc gcc-avr \
  python3-serial
echo APT_STAGE_DONE
INSTALL_PACKAGES

echo "Applying AnyOS desktop files and login profile..."
ssh "${SSH_OPTS[@]}" builder@127.0.0.1 'bash -s' <<'SETUP_GUEST'
set -euo pipefail
I=/tmp/anyos-image
sudo -n install -d -m 755 \
  /etc/lightdm/lightdm.conf.d /etc/xdg/autostart \
  /usr/local/share/applications \
  /etc/skel/Desktop /etc/skel/Documents \
  /etc/skel/.config/xfce4/xfconf/xfce-perchannel-xml
sudo -n install -m 644 "$I/lightdm-anyos-autologin.conf" /etc/lightdm/lightdm.conf.d/50-anyos-autologin.conf
sudo -n install -m 755 "$I/anyos-first-login" /usr/local/bin/anyos-first-login
sudo -n install -m 644 "$I/anyos-first-login.desktop" /etc/xdg/autostart/anyos-first-login.desktop
sudo -n install -m 644 "$I/StartHere.txt" "/etc/skel/Desktop/Start Here.txt"
sudo -n install -m 644 "$I/StartHere.txt" "/etc/skel/Documents/AnyOS Guide.txt"
# Guided first-steps checklist (Tkinter, offline). --once autostart shows it
# once; the Desktop/Applications launcher always opens it.
sudo -n install -m 755 "$I/anyos-welcome.py" /usr/local/bin/anyos-welcome
sudo -n install -m 755 "$I/anyos-tour.py" /usr/local/bin/anyos-tour
sudo -n install -m 644 "$I/anyos-tour-launcher.desktop" /usr/local/share/applications/anyos-tour.desktop
sudo -n install -m 755 "$I/anyos-tour-launcher.desktop" "/etc/skel/Desktop/AnyOS Desktop Tour.desktop"
sudo -n install -m 644 "$I/anyos-checklist.desktop" /etc/xdg/autostart/anyos-checklist.desktop
sudo -n install -m 644 "$I/anyos-checklist-launcher.desktop" /usr/local/share/applications/anyos-checklist.desktop
sudo -n install -m 755 "$I/anyos-checklist-launcher.desktop" "/etc/skel/Desktop/AnyOS Checklist.desktop"
# One clean full-width top panel replaces Debian's default two-panel layout,
# whose bottom dock and status area were clipped inside the AnyOS VM display.
sudo -n install -m 644 "$I/xfce/xfce4-panel.xml" /etc/skel/.config/xfce4/xfconf/xfce-perchannel-xml/xfce4-panel.xml
sudo -n install -m 644 "$I/xfce/anyos-panel-version" /etc/skel/.config/xfce4/anyos-panel-version
sudo -n systemctl set-default graphical.target
sudo -n systemctl enable lightdm >/dev/null 2>&1 || true
ls -l /boot/vmlinuz-*-amd64
echo SETUP_GUEST_DONE
SETUP_GUEST

echo "Cleaning the base image..."
ssh "${SSH_OPTS[@]}" builder@127.0.0.1 'bash -s' <<'FINALIZE_GUEST'
set -euo pipefail
export DEBIAN_FRONTEND=noninteractive
# The cloud kernel has no DRM/GPU drivers, so Xorg cannot start. The full
# Debian kernel was installed above; remove the cloud kernel and boot index 0.
sudo -n env DEBIAN_FRONTEND=noninteractive dpkg --configure -a || true
sudo -n env DEBIAN_FRONTEND=noninteractive apt-get -f install -y
sudo -n env DEBIAN_FRONTEND=noninteractive apt-get purge -y \
  linux-image-cloud-amd64 'linux-image-.*-cloud-amd64' || true
sudo -n sed -i 's|^GRUB_DEFAULT=.*|GRUB_DEFAULT=0|' /etc/default/grub
sudo -n update-grub >/dev/null 2>&1 || true
grep "menuentry '" /boot/grub/grub.cfg | head -4 || true
sudo -n env DEBIAN_FRONTEND=noninteractive apt-get autoremove -y
sudo -n env DEBIAN_FRONTEND=noninteractive apt-get clean
# Keep the release asset comfortably under GitHub's 2 GiB limit. Translation
# catalogs are English-only in Workbench, and package docs keep their legally
# required copyright files while dropping changelogs, examples and READMEs.
sudo -n find /usr/share/locale -mindepth 1 -maxdepth 1 -type d ! -name 'en*' -exec rm -rf {} + 2>/dev/null || true
sudo -n find /usr/share/doc -type f ! -name copyright -delete 2>/dev/null || true
sudo -n find /usr/share/doc -type l -delete 2>/dev/null || true
sudo -n find /usr/share/doc -mindepth 1 -type d -empty -delete 2>/dev/null || true
sudo -n rm -rf /var/lib/apt/lists/* /var/cache/apt/archives/*.deb /var/cache/apt/*.bin /tmp/anyos-image
sudo -n cloud-init clean --logs --seed --machine-id || sudo -n cloud-init clean --logs --seed || true
sudo -n rm -rf /var/lib/cloud/* /var/log/cloud-init* /home/builder/.bash_history /root/.bash_history
sudo -n rm -rf /tmp/* 2>/dev/null || true
sudo -n truncate -s 0 /etc/machine-id
if [[ -f /var/lib/dbus/machine-id && ! -L /var/lib/dbus/machine-id ]]; then
  sudo -n truncate -s 0 /var/lib/dbus/machine-id
fi
sudo -n rm -f /etc/ssh/ssh_host_*
echo FINALIZE_GUEST_DONE
FINALIZE_GUEST

echo "Removing the builder account and powering off the image..."
ssh "${SSH_OPTS[@]}" builder@127.0.0.1 'bash -s' <<'SCHEDULE_FINISH'
set -euo pipefail
sudo -n tee /root/anyos-base-finish.sh >/dev/null <<'EOS'
#!/bin/bash
sleep 5
loginctl disable-linger builder 2>/dev/null || true
pkill -KILL -u builder 2>/dev/null || true
sleep 1
userdel -f -r builder 2>/dev/null || true
rm -rf /home/builder /etc/sudoers.d/90-cloud-init-users
rm -rf /var/lib/cloud/* /var/log/cloud-init* /tmp/* 2>/dev/null || true
rm -f /root/.bash_history /root/anyos-base-finish.sh
# Tell the qcow2 overlay which filesystem blocks are now free, so the final
# flatten skips deleted package caches, docs and translations instead of
# copying and compressing stale data.
fstrim -av >/dev/null 2>&1 || true
sync
poweroff -f
EOS
sudo -n chmod 700 /root/anyos-base-finish.sh
sudo -n systemd-run --unit=anyos-base-finish --on-active=5 --collect /bin/bash /root/anyos-base-finish.sh
echo FINISH_SCHEDULED
SCHEDULE_FINISH

for _ in $(seq 1 90); do
  if ! kill -0 "$QPID" 2>/dev/null; then
    QPID=""
    break
  fi
  sleep 2
done
if [[ -n "$QPID" ]] && kill -0 "$QPID" 2>/dev/null; then
  echo "Builder VM did not power off cleanly:" >&2
  tail -n 40 "$LOG" >&2 || true
  exit 1
fi

echo "Checking and compressing the flattened Workbench image..."
qemu-img check "$DISK"
rm -f "$OUT" "$OUT.compressing"
qemu-img convert -m "$(nproc)" -c -O qcow2 -o cluster_size=2M,compression_type=zstd \
  "$DISK" "$OUT.compressing"
mv "$OUT.compressing" "$OUT"
chmod 644 "$OUT"

SIZE="$(stat -c%s "$OUT")"
if [[ "$SIZE" -ge 2147483648 ]]; then
  echo "Workbench image is $SIZE bytes, over GitHub's 2 GiB per-asset limit." >&2
  exit 1
fi
echo "Workbench built: $OUT"
sha256sum "$OUT"
ls -lh "$OUT"
