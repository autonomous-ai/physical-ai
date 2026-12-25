#!/bin/bash
# start.sh ID — run on a lamp over ssh (bash -s -- ID), with ../../tools/lamp-names.sh in front of it: the first look of a
# factory run's launcher (frun.sh, frun50.sh), before anything of the kit is copied. The right lamp, and no run, benchmark or
# burn-in on; then the folder the kit is copied to, emptied, and two lines: "end0 <address>" for the board, and "lampos <kind> <commit>" for the
# names lampOS goes by there (lamp-names.sh, KIND) and the build it has. Anything else: the reason, exit 1.
ID=$1; P(){ echo orangepi | sudo -S -p "" "$@"; }
[ "$(hostname)" = "lamp-$ID" ] || { echo "this is $(hostname), not lamp-$ID"; exit 1; }
[ -n "${KIND:-}" ] || { echo "lamp-$ID: lamp-names.sh did not come with this script, nothing copied"; exit 1; }
[ "$KIND" != mixed ] || { echo "lamp-$ID: $MIXED; nothing copied"; exit 1; }
for u in factory-run servo-bench servo-bench-loop wire-test lamp-burn-in; do
  systemctl is-active -q $u && { echo "lamp-$ID: $u is on already, nothing copied"; exit 1; }
done
rm -rf /tmp/fkit; mkdir -p /tmp/fkit/prompts /tmp/fkit/body-v2
echo "end0 $(cat /sys/class/net/end0/address)"
echo "lampos $KIND $(P jq -r .installed.commit /var/lib/lampos-update/state.json 2>/dev/null)"
