#!/bin/bash
# The new ear onto THIS lamp for one night, ACTING:   sudo ./there.sh FOLDER NUMBER [PROGRAM]        And back:   sudo ./back.sh
#   FOLDER   what was fetched: six files, nothing else.   NUMBER   the sum of its SHA256SUMS, as it was told you.
#   PROGRAM  this branch's own pai-name, built for the lamp (default: pai-name beside this file).
# Everything is checked before anything is laid. It lays a folder, a program and a unit file, starts pai-name anew and looks for up to
# 100 s whether the lamp hears. If anything is wrong it goes back by itself. Never lay the pieces one by one: with the unit file but
# without its program "systemctl restart" reports no fault, and the lamp is deaf to its name.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd); unit=pai-name; N=/opt/pai/name; U=/etc/systemd/system/$unit.service.d; umask 022
no() { echo "$1 Nothing done."; exit "$2"; }
[ $# = 2 ] || [ $# = 3 ] || no "sudo ./there.sh FOLDER NUMBER [PROGRAM]" 2
[ "$(id -u)" = 0 ] || no "As root, please." 2
from=$(realpath "$1"); number=$2; program=$(realpath "${3:-$here/pai-name}")

[ -f "$from/SHA256SUMS" ] || no "No SHA256SUMS in $from. From a zip it is the folder INSIDE that is meant." 6
[ "$(sha256sum < "$from/SHA256SUMS" | cut -c1-64)" = "$number" ] || no "The sheet SHA256SUMS isn't the one with that number." 6
[ "$( (sed 's/^[0-9a-f]*  //' "$from/SHA256SUMS"; echo SHA256SUMS) | sort)" = "$(ls -A "$from" | sort)" ] || no "In $from lies something else than the sheet names." 6
(cd "$from" && sha256sum -c --quiet --strict SHA256SUMS) || no "A file isn't whole." 6
echo "1. the fetched folder is whole, and the one that was meant"

grep -q PAIR_SHEET "$program" 2>/dev/null || no "$program isn't this branch's pai-name." 7
systemctl is-active --quiet "$unit" || no "$unit isn't running on this lamp, so there is no ear to go beside." 5
for x in "$N/models/pair" "$N/trial" "$U/pair.conf"; do [ ! -e "$x" ] || no "$x is there already: sudo ./back.sh first." 3; done
# BUILD: the commit of the lamp's build the program was made over, as pai-update has it down, or the sum of the lamp's own pai-name.
want=$(cat "$here/BUILD" 2>/dev/null || true); [ ${#want} -ge 10 ] || no "No BUILD beside this: for which build the program was made, nobody knows." 4
is=$(cat /var/lib/lampos-update/state.json 2>/dev/null | tr -d ' \n' | sed -n 's/.*"installed":{[^}]*"commit":"\([0-9a-f]*\)".*/\1/p' || true)
case "$is/" in "$want"*) ;; *) [ "$(sha256sum < "$N/current/pai-name" | cut -c1-64)" = "$want" ] || no "Made for the build $want, and this lamp has ${is:-another, unknown}." 4;; esac
runtime=; for x in /opt/pai/voice/current/libonnxruntime.so.* /opt/pai/hear/current/libonnxruntime.so.*; do [ ! -f "$x" ] || runtime=$x; done; [ "$runtime" ] || no "No ONNX Runtime on this lamp." 8
own=$(systemctl cat "$unit" | sed -n 's/^ExecStart=\(..*\)/\1/p' | tail -n 1); case "$own" in "$N"/current/pai-name\ *) ;; *) no "The unit starts something else: $own." 8;; esac
echo "2. the program fits the build on this lamp"

. "$here/hears.sh"
trap 'echo "BROKEN OFF. Going back by itself."; "$here/back.sh"; exit 1' ERR INT TERM
install -d -m 755 "$N/models/pair" "$N/trial" "$U"
builds_own > "$N/trial/before"
install -m 644 "$from"/* "$N/models/pair/"; install -m 755 "$program" "$N/trial/pai-name"
cat > "$U/pair.conf" <<E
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
if hears "$N/trial/pai-name" && listens; then trap - ERR INT TERM; echo "THERE. The pair tells the lamp's name, and today's ear goes on beside it. Back: sudo ./back.sh"; exit 0; fi
trap - ERR INT TERM; echo "NOT RIGHT. Going back by itself."; says_all; "$here/back.sh" || true; exit 1
