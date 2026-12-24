#!/bin/bash
# On a lamp, as root: read-only check, then power off on the lead's order whatever the checks say, but for what lamp-guard.sh
# refuses: an update or the rename under way, what one left behind, the privacy slide.
# Park variant: "reset and turn it off" for a lamp whose factory record is not PASS; the record stays as it is.
. "$(dirname "$0")/lamp-names.sh"; [ -n "${PRE:-}" ] || { echo "VERDICT: NOT powered off: lamp-names.sh was not sent with this"; exit 1; }
bash /tmp/lamp-check.sh
bad=""
# HAT v2: the ReSpeaker Lite is the speaker and voice mic, the onboard codec sndi2s4 the room mic; no C-Media
V2=; grep -q '^HAT=v2' /var/lib/lamp-test/factory.env 2>/dev/null && V2=1
# v2's sound parts are the ones its run found: the ReSpeaker Lite (V2), or a USB DAC and the Jieli mic (V3)
if [ "$V2" ]; then U="01da:5875 1a86:55d3 $(grep -E '^(HAT_V2_AUDIO|HATV2_MICS)=' /var/lib/lamp-test/factory.env | grep -o -E '\b[0-9a-f]{4}:[0-9a-f]{4}\b' | sort -u | tr '\n' ' ')"
  [ "$U" = "01da:5875 1a86:55d3 " ] && U="$U 2886:0019"; else U="01da:5875 0d8c:0014 1a86:55d3 4c4a:4155"; fi
for id in $U; do lsusb | grep -q $id || bad="$bad missing-$id"; done
[ -z "$V2" ] || { grep -q '^HATV2_SETUP=PASS' /var/lib/lamp-test/factory.env || bad="$bad hatv2-setup-not-passed"
  arecord -l 2>/dev/null | grep -q sndi2s4 || bad="$bad no-room-mic-sndi2s4"; }
grep -q "^PASS" /var/lib/lamp-test/factory-run.status 2>/dev/null || bad="$bad factory-not-passed"
test -e $SETUP_DONE && bad="$bad still-set-up"
for f in $HELDS; do test -e $f && bad="$bad updates-held"; done   # tools/lamp-updates.sh: it would never update
lamp_speaker   # SPK_DIR, the drop-ins of the unit that sets the speaker at a power-on
[ "$V2" ] || grep -qs "sset Speaker" $SPK_DIR/*.conf || bad="$bad no-speaker-level"
g=$(bash /tmp/lamp-guard.sh state 2>&1 | tail -1); [ "$g" = "GUARD|ok" ] || { echo "VERDICT: NOT powered off: ${g#GUARD|refused|}"; exit 1; }
echo "VERDICT: powered off on the lead's order (not a ship verdict); notes:${bad:- none}"; systemctl poweroff
