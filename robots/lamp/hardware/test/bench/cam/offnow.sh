#!/bin/bash
# On a lamp, as root: power off, unless something stands in the way (tools/lamp-guard.sh, sent with this and with lamp-names.sh)
g=$(bash /tmp/lamp-guard.sh state 2>&1 | tail -1); [ "$g" = "GUARD|ok" ] || { echo "== $(hostname) NOT powered off: ${g#GUARD|refused|}"; exit 1; }
echo "== $(hostname) up $(cut -d. -f1 /proc/uptime)s: powering off"
systemd-run --on-active=2 --collect systemctl poweroff >/dev/null 2>&1
