#!/bin/bash
# The new ear onto THIS lamp for one night, ACTING:   sudo ./there.sh FOLDER NUMBER BACK_AT [PROGRAM]        And back:   sudo ./back.sh
#   FOLDER   what was fetched: six files, nothing else.   NUMBER   the sum of its SHA256SUMS, as it was told you.
#   BACK_AT  when the lamp takes it back by itself if nobody has, WITH the zone, as a lamp's clock may run on another: "2027-01-01 06:10:00 Asia/Ho_Chi_Minh".
#   PROGRAM  this branch's own pai-name, built for the lamp (default: pai-name beside this file).
# The unit file and the clock lie under /run alone: a restart of the lamp takes both away, and it comes up with its own ear.
# The lamp itself runs it, and this only watches: a connection that breaks, or Ctrl-C, stops the watching alone.
# Everything is checked before anything is laid, and the clock back is set before the ear is laid: without it, no ear. It lays a folder, a program and a unit file, starts pai-name anew and looks for up to
# 100 s whether the lamp hears. If anything is wrong it goes back by itself. Never lay the pieces one by one: with the unit file but
# without its program "systemctl restart" reports no fault, and the lamp is deaf to its name.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd); unit=pai-name; N=/opt/pai/name; U=/run/systemd/system/$unit.service.d; umask 022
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
for x in "$N/models/pair" "$N/trial" "$U/$ours" "$U/pair.conf" "/etc/${U#/run/}/pair.conf"; do [ ! -e "$x" ] || no "$x is there already: sudo ./back.sh first." 3; done
# BUILD: a line with the sum of the pai-name that runs in the build this program was made over; its commit beside it is for people.
now=$(runs) || no "The sum of the $unit that runs can't be read." 4
grep -qx "$now" "$here/BUILD" 2>/dev/null || no "The $unit that runs here has the sum $now, and that isn't in BUILD: this program was made for another build." 4
# The ONNX Runtime that pai-hear runs with, else one that lies there.
runtime=$(sed -n 's/.* \(\/[^ ]*libonnxruntime\.so[^ ]*\)$/\1/p' "/proc/$(systemctl show -p MainPID --value pai-hear 2>/dev/null)/maps" 2>/dev/null | head -n 1 || true)
[ -f "$runtime" ] || for x in /opt/pai/voice/current/libonnxruntime.so.* /opt/pai/hear/current/libonnxruntime.so.*; do [ ! -f "$x" ] || runtime=$x; done; [ -f "$runtime" ] || no "No ONNX Runtime on this lamp." 8
own=$(starts); case "$own" in /*pai-name\ *) ;; *) no "The unit starts something else: $own." 8;; esac
[ "$(tr '\0' '\n' < "/proc/$(systemctl show -p MainPID --value "$unit")/cmdline" | head -n 1)" = "${own%% *}" ] || no "What runs isn't what the unit starts: ${own%% *}. Was it changed without a restart?" 8
LC_ALL=C systemd-analyze calendar "$back_at" 2>/dev/null | grep -q "Next elapse: [A-Z]" || no "\"$back_at\" is no time to come on this lamp, where it is $(date '+%F %T %Z')." 2
echo "2. the program fits the build on this lamp"

systemctl stop pair-back.timer 2>/dev/null || true; systemctl reset-failed pair-back.service pair-back.timer 2>/dev/null || true
systemd-run --quiet --unit=pair-back --on-calendar="$back_at" --timer-property=AccuracySec=1s bash "$here/back.sh" --by-clock && systemctl is-active --quiet pair-back.timer || no "The clock for the way back can't be set." 9
echo "   the clock is set: if nobody has by then, the lamp takes it back by itself at $back_at, in $(( ($(date -d "$(LC_ALL=C systemctl show -p NextElapseUSecRealtime --value pair-back.timer)" +%s) - $(date +%s)) / 60 )) minutes. A restart of the lamp takes both away at once, the new ear and the clock"

clock_on() { [ -n "$(systemctl show -p NextElapseUSecRealtime --value pair-back.timer 2>/dev/null)" ]; }
trap 'echo "BROKEN OFF. Going back by itself."; "$here/back.sh"; exit 1' ERR INT TERM
install -d -m 755 "$N/models/pair" "$N/trial" "$U"
builds_own > "$N/trial/before"
install -m 644 "$from"/* "$N/models/pair/"; install -m 755 "$program" "$N/trial/pai-name"
cat > "$U/$ours" <<E
# The new ear tells the lamp's name, today's goes on beside it, for one night. Taken away by back.sh.
[Service]
OOMPolicy=continue
Environment=PAIR_SHEET=$number
ExecStart=
ExecStart=$N/trial/pai-name ${own#* } --pair $N/models/pair --pair-runtime $runtime --pair-threads 1
E
systemctl daemon-reload; systemctl restart "$unit"; echo "3. laid, and $unit started anew. The build's own pai-name lies untouched beside it"
# The pair takes a few seconds to load, longer than today's ear.
listens() { for _ in $(seq 30); do says "the pair hears the name from here on" && return 0; sleep 1; done; return 1; }
if hears "$N/trial/pai-name" && listens && clock_on; then trap - ERR INT TERM; echo "THERE. The pair tells the lamp's name, and today's ear goes on beside it. Back: sudo ./back.sh"; exit 0; fi
trap - ERR INT TERM; echo "NOT RIGHT. Going back by itself."; says_all; "$here/back.sh" || true; exit 1
