#!/usr/bin/env bash
# Build the downloadable AnyOS Workbench base image.
#
# Requires: Debian/Ubuntu host with qemu-utils, libguestfs-tools, curl, sha512sum.
# Run from the repository root:
#   VERSION=0.3.0 bash scripts/build-workbench.sh
# Outputs dist/content-src/anyos-workbench-${VERSION}.qcow2
#
# Workbench is Debian 13 (Trixie) + Xfce + a curated offline toolset. Debian is
# used instead of Ubuntu because its desktop apps install natively from apt
# (no snap/AppImage bootstrapping inside an offline first run).
set -euo pipefail

VERSION="${VERSION:-0.3.0}"
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
WORK="${WORK:-$ROOT/dist/workbench-build}"
OUT="${OUT:-$ROOT/dist/content-src/anyos-workbench-${VERSION}.qcow2}"
BASE_URL="https://cloud.debian.org/images/cloud/trixie/latest/debian-13-genericcloud-amd64.qcow2"
BASE_SHA512="95353a3ba8480eb3560ccbb6cff82738d9d0fb066cc30fff9ce8d6978468f8cb82d5b935b8f150d3f481f33dba62be6b2236e7a79111e33569762269867a2e42"

mkdir -p "$WORK" "$(dirname "$OUT")"
BASE="$WORK/debian-13-genericcloud-amd64.qcow2"

if [[ ! -f "$BASE" ]]; then
  echo "Downloading Debian 13 cloud image..."
  curl -fL --retry 5 --retry-delay 2 -o "$BASE.part" "$BASE_URL"
  mv "$BASE.part" "$BASE"
fi
echo "$BASE_SHA512  $BASE" | sha512sum -c -

if ! command -v virt-customize >/dev/null 2>&1; then
  echo "virt-customize (libguestfs-tools) is required to build Workbench." >&2
  exit 1
fi

# The Debian cloud image starts as a ~2 GB virtual disk. Grow its root
# partition to 40 GB before installing packages; the app creates per-machine
# overlays at 40 GB so the base's virtual size matches.
RESIZED="$WORK/debian-13-40g.qcow2"
if [[ ! -f "$RESIZED" ]]; then
  echo "Growing the root filesystem to 40 GB..."
  qemu-img create -f qcow2 "$RESIZED" 40G >/dev/null
  virt-resize --expand /dev/sda1 "$BASE" "$RESIZED"
fi
cp "$RESIZED" "$OUT"
chmod u+w "$OUT"

# Packages intentionally cover the things a beginner is likely to reach for
# during the first weeks. Specialist/heavy stacks (ROS 2, KiCad, Blender,
# FreeCAD, Godot, Jupyter...) are Workbench Packs downloaded on demand.
PACKAGES=(
  # Desktop
  xfce4 xfce4-terminal xfce4-goodies thunar lightdm lightdm-gtk-greeter
  xserver-xorg xserver-xorg-video-fbdev xserver-xorg-video-vesa
  linux-image-amd64
  dbus-x11 network-manager network-manager-gnome
  fonts-dejavu fonts-liberation fonts-noto-color-emoji
  # Browser / office / documents
  firefox-esr thunderbird libreoffice libreoffice-gtk3 evince file-roller
  # Development
  git build-essential python3 python3-pip python3-venv python3-numpy
  python3-matplotlib nodejs npm golang-go gcc g++ gdb cmake make
  sqlite3 vim nano tmux htop jq ripgrep curl wget unzip zip rsync
  openssh-client man-db manpages less tree
  # Media / graphics
  gimp inkscape krita ffmpeg vlc imagemagick audacity
  # Networking / security / utilities
  nmap tcpdump tshark keepassxc filezilla remmina gparted timeshift
  # Electronics basics
  gcc-arm-none-eabi binutils-arm-none-eabi gdb-multiarch avrdude avr-libc gcc-avr
  python3-serial
)

echo "Customising Workbench (this can take 20-40 minutes under TCG)..."
export LIBGUESTFS_BACKEND="${LIBGUESTFS_BACKEND:-direct}"
export DEBIAN_FRONTEND=noninteractive

ARGS=(
  -a "$OUT"
  --hostname anyos-workbench
  --timezone UTC
  --update
  # virt-customize's --install always pulls Recommends, which balloons the
  # image past GitHub's 2 GiB asset limit. Install explicitly with
  # --no-install-recommends instead (the same set verified in the real build).
  --run-command "DEBIAN_FRONTEND=noninteractive apt-get update -qq && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends ${PACKAGES[*]}"
  # The cloud kernel has no DRM/GPU drivers (no /dev/dri, so Xorg cannot
  # start). The full Debian kernel is required for a real desktop.
  --run-command "apt-get purge -y linux-image-cloud-amd64 'linux-image-.*-cloud-amd64' || true"
  --run-command "sed -i 's|^GRUB_DEFAULT=.*|GRUB_DEFAULT=0|' /etc/default/grub; update-grub >/dev/null 2>&1 || true"
  --run-command "systemctl set-default graphical.target"
  --run-command "systemctl enable lightdm || true"
  --run-command "mkdir -p /etc/lightdm/lightdm.conf.d /etc/xdg/autostart /etc/skel/Desktop /etc/skel/Documents /etc/skel/.config/xfce4/xfconf/xfce-perchannel-xml"
  --upload "$ROOT/image/lightdm-anyos-autologin.conf:/etc/lightdm/lightdm.conf.d/50-anyos-autologin.conf"
  --upload "$ROOT/image/anyos-first-login:/usr/local/bin/anyos-first-login"
  --upload "$ROOT/image/anyos-first-login.desktop:/etc/xdg/autostart/anyos-first-login.desktop"
  --upload "$ROOT/image/StartHere.txt:/etc/skel/Desktop/Start Here.txt"
  --upload "$ROOT/image/StartHere.txt:/etc/skel/Documents/AnyOS Guide.txt"
  # A single clean top panel replaces Debian's default two-panel layout, whose
  # dock gets clipped inside the AnyOS VM display.
  --upload "$ROOT/image/xfce/xfce4-panel.xml:/etc/skel/.config/xfce4/xfconf/xfce-perchannel-xml/xfce4-panel.xml"
  --upload "$ROOT/image/xfce/anyos-panel-version:/etc/skel/.config/xfce4/anyos-panel-version"
  --run-command "chmod 755 /usr/local/bin/anyos-first-login; chmod 644 '/etc/skel/Desktop/Start Here.txt' '/etc/skel/Documents/AnyOS Guide.txt' /etc/xdg/autostart/anyos-first-login.desktop /etc/lightdm/lightdm.conf.d/50-anyos-autologin.conf /etc/skel/.config/xfce4/xfconf/xfce-perchannel-xml/xfce4-panel.xml /etc/skel/.config/xfce4/anyos-panel-version"
  --run-command "apt-get autoremove -y; apt-get clean; rm -rf /var/lib/apt/lists/* /var/cache/apt/archives/*.deb"
  # Leave no per-build cloud-init state, machine identity, SSH host keys or
  # shell history in the base image. Every machine created from it runs
  # cloud-init fresh with its own seed and creates the user from /etc/skel.
  --run-command "cloud-init clean --logs --seed --machine-id 2>/dev/null || cloud-init clean --logs --seed 2>/dev/null || true"
  --run-command "rm -rf /var/lib/cloud/* /var/log/cloud-init* /home/*/.bash_history /root/.bash_history /tmp/* 2>/dev/null || true"
  --run-command "truncate -s 0 /etc/machine-id; if [ -f /var/lib/dbus/machine-id ] && [ ! -L /var/lib/dbus/machine-id ]; then truncate -s 0 /var/lib/dbus/machine-id; fi; rm -f /etc/ssh/ssh_host_*"
)
virt-customize "${ARGS[@]}"

# Keep the release asset under GitHub's 2 GiB per-file limit. Compressed qcow2
# clusters (zstd) with a 1 MiB cluster size are still a normal read-only base
# image for copy-on-write overlays and cut the image from ~7.5 GB to under 2 GB.
echo "Compressing the Workbench image (zstd, 1 MiB clusters)..."
qemu-img convert -m "$(nproc)" -c -O qcow2 -o cluster_size=1M,compression_type=zstd "$OUT" "$OUT.compressing"
mv "$OUT.compressing" "$OUT"

echo "Workbench built: $OUT"
sha256sum "$OUT"
ls -lh "$OUT"
