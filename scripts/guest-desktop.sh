#!/bin/bash
# Install a GNOME desktop inside the AnyOS demo guest.
# Run detached: it takes several minutes on a 4-vCPU VM.
set -x
export DEBIAN_FRONTEND=noninteractive
sudo -n dpkg --configure -a || true
sudo -n apt-get update -y
sudo -n apt-get install -y ubuntu-desktop-minimal
sudo -n systemctl enable gdm3
sudo -n systemctl set-default graphical.target
echo "DESKTOP_INSTALL_DONE"
