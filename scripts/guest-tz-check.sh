#!/bin/sh
# Mirrors the cloud-init runcmd block so the alias resolution can be checked
# against a real guest without waiting for a fresh boot.
set -x
tz="Asia/Calcutta"
if [ ! -e "/usr/share/zoneinfo/$tz" ]; then
  link=$(awk -v n="$tz" 'tolower($1)=="l" && $3==n {print $2; exit}' /usr/share/zoneinfo/tzdata.zi)
  [ -n "$link" ] && tz="$link"
fi
echo "resolved=[$tz]"
[ -n "$tz" ] && timedatectl set-timezone "$tz"
timedatectl | sed -n '1,5p'
