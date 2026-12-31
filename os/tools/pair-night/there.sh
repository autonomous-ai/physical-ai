#!/bin/bash
# The new ear onto THIS lamp for one night, ACTING:   sudo ./there.sh FOLDER NUMBER BACK_AT [PROGRAM]        And back:   sudo ./back.sh
#   FOLDER   what was fetched: six files, nothing else.   NUMBER   the sum of its SHA256SUMS, as it was told you.
#   BACK_AT  when the lamp takes it back by itself if nobody has, WITH the zone, as a lamp's clock may run on another: "2027-01-01 06:10:00 Asia/Ho_Chi_Minh".
#   PROGRAM  this branch's own pai-name, built for the lamp (default: pai-name beside this file).
# The unit file and the clock lie under /run alone: a restart of the lamp takes both away, and it comes up with its own ear.
# The lamp itself runs it, and this only watches: a connection that breaks, or Ctrl-C, stops the watching alone.
# Everything is checked before anything is laid, and the clock back is set before the ear is laid: without it, no ear. It lays a folder, a program and a unit file, starts pai-name anew and looks for up to
# 120 s whether the lamp hears. If anything is wrong it goes back by itself. Never lay the pieces one by one: with the unit file but
# without its program "systemctl restart" reports no fault, and the lamp is deaf to its name.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd); unit=pai-name; umask 022
no() { echo "$1 Nothing done."; exit "$2"; }
[ $# = 3 ] || [ $# = 4 ] || no 'sudo ./there.sh FOLDER NUMBER BACK_AT [PROGRAM], BACK_AT as "2027-01-01 06:10:00 Asia/Ho_Chi_Minh".' 2
[ "$(id -u)" = 0 ] || no "As root, please." 2
. "$here/hears.sh"
from=$(realpath "$1"); number=$2; back_at=$3; program=$(realpath "${4:-$here/pai-name}")
if [ -z "${PAIR_THERE:-}" ]; then
    rm -f /run/pair-there.end; since=$(date '+%F %T')
    systemd-run --quiet --unit=pair-there --collect --setenv=PAIR_THERE=1 bash "$here/there.sh" "$from" "$number" "$back_at" "$program" || no "The lamp doesn't start it. Does it run already? sudo systemctl status pair-there" 2
    journalctl -f -q -o cat -t bash -u pair-there --since "$since" & watch=$!
    while systemctl is-active --quiet pair-there; do sleep 1; done; sleep 1; kill $watch 2>/dev/null
    exit "$(cat /run/pair-there.end 2>/dev/null || echo 1)"
fi
trap 'echo $? > /run/pair-there.end' EXIT

[ -f "$from/SHA256SUMS" ] || no "No SHA256SUMS in $from. From a zip it is the folder INSIDE that is meant." 6
[ "$(sha256sum < "$from/SHA256SUMS" | cut -c1-64)" = "$number" ] || no "The sheet SHA256SUMS isn't the one with that number." 6
[ "$( (sed 's/^[0-9a-f]*  //' "$from/SHA256SUMS"; echo SHA256SUMS) | sort)" = "$(ls -A "$from" | sort)" ] || no "In $from lies something else than the sheet names." 6
(cd "$from" && sha256sum -c --quiet --strict SHA256SUMS) || no "A file isn't whole." 6
echo "1. the fetched folder is whole, and the one that was meant"

grep -q PAIR_SHEET "$program" 2>/dev/null || no "$program isn't this branch's pai-name." 7
systemctl is-active --quiet "$unit" || no "$unit isn't running on this lamp, so there is no ear to go beside." 5
for x in "$Z" "$U/$ours" $EARLIER; do [ ! -e "$x" ] || no "$x is there already: sudo ./back.sh first." 3; done
# BUILD: a line with the sum of the pai-name that runs in the build this program was made over; its commit beside it is for people.
now=$(runs) || no "The sum of the $unit that runs can't be read." 4
grep -qx "$now" "$here/BUILD" 2>/dev/null || no "The $unit that runs here has the sum $now, and that isn't in BUILD: this program was made for another build." 4
# The ONNX Runtime as pai-name itself sees it: a build laid by hand shows its programs another /opt/pai than lies on the disk.
sees=/proc/$(systemctl show -p MainPID --value "$unit")/root; runtime=
for x in "$sees"/opt/pai/voice/current/libonnxruntime.so.* "$sees"/opt/pai/hear/current/libonnxruntime.so.*; do [ ! -f "$x" ] || runtime=${x#"$sees"}; done; [ "$runtime" ] || no "No ONNX Runtime that $unit can see." 8
own=$(starts); case "$own" in /*pai-name\ *) ;; *) no "The unit starts something else: $own." 8;; esac
[ "$(tr '\0' '\n' < "/proc/$(systemctl show -p MainPID --value "$unit")/cmdline" | head -n 1)" = "${own%% *}" ] || no "What runs isn't what the unit starts: ${own%% *}. Was it changed without a restart?" 8
LC_ALL=C systemd-analyze calendar "$back_at" 2>/dev/null | grep -q "Next elapse: [A-Z]" || no "\"$back_at\" is no time to come on this lamp, where it is $(date '+%F %T %Z')." 2
echo "2. the program fits the build on this lamp"

systemctl stop pair-back.timer 2>/dev/null || true; systemctl reset-failed pair-back.service pair-back.timer 2>/dev/null || true
systemd-run --quiet --unit=pair-back --on-calendar="$back_at" --timer-property=AccuracySec=1s bash "$here/back.sh" --by-clock && systemctl is-active --quiet pair-back.timer || no "The clock for the way back can't be set." 9
echo "   the clock is set: if nobody has by then, the lamp takes it back by itself at $back_at, in $(( ($(date -d "$(LC_ALL=C systemctl show -p NextElapseUSecRealtime --value pair-back.timer)" +%s) - $(date +%s)) / 60 )) minutes. A restart of the lamp takes both away at once, the new ear and the clock"

clock_on() { [ -n "$(systemctl show -p NextElapseUSecRealtime --value pair-back.timer 2>/dev/null)" ]; }
trap 'echo "BROKEN OFF. Going back by itself."; bash "$here/back.sh"; exit 1' ERR INT TERM
install -d -m 755 "$Z" "$Z/pair" "$U"
builds_own > "$Z/before"
install -m 644 "$from"/* "$Z/pair/"; install -m 755 "$program" "$Z/pai-name"
cat > "$U/$ours" <<E
# The new ear tells the lamp's name, today's goes on beside it, for one night. Taken away by back.sh.
[Service]
OOMPolicy=continue
Environment=PAIR_SHEET=$number
ExecStart=
ExecStart=$Z/pai-name ${own#* } --pair $Z/pair --pair-runtime $runtime --pair-threads 1
E
systemctl daemon-reload; systemctl restart "$unit"; echo "3. laid, and $unit started anew. The build's own pai-name lies untouched beside it"
# The pair takes a few seconds to load, longer than today's ear.
# Loaded, and resting because the board is hot, is right so and no fault. Resting because nobody says how warm it is is one: it would rest all night.
last() { now | grep -E "the pair is gone|the pair rests, the ear hears alone|the pair hears the name from here on" | tail -n 1; }
rests= loaded=0
listens() { for _ in $(seq 120); do case "$(last)" in *"hears the name from here on"*) return 0;; *"the board is hot"*) loaded=$((loaded + 1)); [ $loaded -lt 10 ] || { rests=yes; return 0; };; esac; sleep 1; done; return 1; }
if hears "$Z/pai-name" && listens && clock_on; then
    trap - ERR INT TERM
    if [ -z "$rests" ]; then echo "THERE. The pair tells the lamp's name, and today's ear goes on beside it. Back: sudo ./back.sh"; exit 0; fi
    warm=$(cat /sys/class/thermal/thermal_zone*/temp 2>/dev/null | sort -n | tail -n 1 || true); heat="too warm"; [ -z "$warm" ] || heat="$((warm / 1000)) C"
    echo "THERE. Resting for heat, $heat, loaded and ready: today's ear tells the lamp's name, and the new one takes over by itself under 75 C. Back: sudo ./back.sh"; exit 0
fi
trap - ERR INT TERM; echo "NOT RIGHT. Going back by itself."; ! says "no sound reaches it" || echo "No sound reached it: is the lamp muted, or asleep? Then its microphone has to be open first."; case "$(last || true)" in *"nobody says how warm"*) echo "Nothing told the new ear how warm this lamp is: is pai-health running?";; esac; says_all; bash "$here/back.sh" || true; exit 1
