#!/bin/sh
# Reproduce, on a real guest, exactly what the new cloud-init runcmd does:
# apply autologin to a *vanilla* gdm3 conffile without pre-creating it.
set -e

cat > /etc/gdm3/custom.conf <<'VANILLA'
# GDM configuration storage
#
# See /usr/share/gdm/gdm.schemas for a list of available options.

[daemon]
# Uncomment the line below to force the login screen to use Xorg
#WaylandEnable=false

# Enabling automatic login
#  AutomaticLoginEnable = true
#  AutomaticLogin = user1

# Enabling timed login
#  TimedLoginEnable = true
#  TimedLogin = user1
#  TimedLoginDelay = 10

[security]

[xdmcp]

[chooser]

[debug]
VANILLA

echo "--- before"
grep -n 'AutomaticLogin' /etc/gdm3/custom.conf || true

# ---- the block from vm.rs ----
conf=/etc/gdm3/custom.conf
if [ -f "$conf" ]; then
  sed -i 's/^#\?AutomaticLoginEnable=.*/AutomaticLoginEnable=true/; s/^#\?AutomaticLogin=.*/AutomaticLogin=anyos/' "$conf"
  grep -q '^AutomaticLoginEnable=' "$conf" || sed -i '/^\[daemon\]/a AutomaticLoginEnable=true\nAutomaticLogin=anyos' "$conf"
fi
# ------------------------------

echo "--- after"
grep -n 'AutomaticLogin' /etc/gdm3/custom.conf
echo "--- idempotent second pass"
sed -i 's/^#\?AutomaticLoginEnable=.*/AutomaticLoginEnable=true/; s/^#\?AutomaticLogin=.*/AutomaticLogin=anyos/' "$conf"
grep -q '^AutomaticLoginEnable=' "$conf" || sed -i '/^\[daemon\]/a AutomaticLoginEnable=true\nAutomaticLogin=anyos' "$conf"
grep -c '^AutomaticLoginEnable=true' "$conf"
