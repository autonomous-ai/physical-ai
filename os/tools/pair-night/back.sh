#!/bin/bash
# The pair off this lamp again, and pai-name as the build brought it. Nothing of it stays.   sudo ./back.sh
# --by-clock: as there.sh sets it for the morning. Does nothing where somebody has gone back already.
# The unit file goes FIRST: a pai-name that doesn't know the pair wouldn't start with it, and the lamp would be deaf to its name.
set -uo pipefail
here=$(cd "$(dirname "$0")" && pwd); unit=pai-name
[ "$(id -u)" = 0 ] || { echo "as root, please: sudo ./back.sh"; exit 2; }
. "$here/hears.sh"
if [ "${1:-}" = --by-clock ] && [ ! -e "$U/$ours" ]; then echo "The pair is off this lamp already. Nothing done."; exit 0; fi
# What the build had before the night, as there.sh wrote it down. We never touch it; this is the proof.
before=$(cat "$Z/before" 2>/dev/null || cat /opt/pai/name/trial/before 2>/dev/null)
# Without our unit file and not running: somebody has put it off, and it stays off.
off=yes; for x in "$U/$ours" $EARLIER; do case "$x" in *.conf) [ ! -e "$x" ] || off=;; esac; done; [ -z "$off" ] || ! systemctl is-active --quiet "$unit" || off=
for x in "$U/$ours" $EARLIER; do case "$x" in *.conf) rm -f "$x"; rmdir "${x%/*}" 2>/dev/null;; esac; done
systemctl stop pair-back.timer 2>/dev/null
systemctl daemon-reload
if [ "$off" ]; then echo "1. $unit was off and stays off"; else systemctl restart "$unit"; echo "1. $unit started anew, as the build has it"; fi
# What was laid, by its own sheet, and nothing else.
for d in "$Z/pair" /opt/pai/name/models/pair; do
    sed 's/^[0-9a-f]*  //' "$d/SHA256SUMS" 2>/dev/null | while read -r f; do case "$f" in */*|.*) ;; *) rm -f "$d/$f";; esac; done
    rm -f "$d/SHA256SUMS"; rmdir "$d" 2>/dev/null
done
rm -f "$Z/pai-name" "$Z/before" /opt/pai/name/trial/pai-name /opt/pai/name/trial/before; rmdir "$Z" /opt/pai/name/trial 2>/dev/null
for x in "$Z" "$U/$ours" $EARLIER; do [ ! -e "$x" ] || echo "STILL THERE, look at it: $x"; done
echo "2. folder, program and unit file are gone. The fetched folder is still there: please delete it after the night, and wherever else it lay"
[ -z "$off" ] || { echo "3. it doesn't run, so there is nothing to compare"; exit 0; }
own=$(starts); heard=; ! hears "${own%% *}" || heard=yes
if [ -z "$before" ]; then echo "3. what ran here before was not written down, so it can't be compared"
elif [ "$before" = "$(builds_own)" ]; then echo "3. the pai-name that runs and its unit are what they were before the night, by their sums"
else echo "3. LOOK AT THIS: the pai-name that runs or its unit is another than before the night. Was a new build laid meanwhile? It runs what the lamp has NOW"; fi
if [ "$heard" ]; then echo "BACK. The lamp hears its name as before."; exit 0; fi
echo "BACK, BUT NO SIGN YET THAT IT HEARS. Its last lines:"; says_all; exit 1
