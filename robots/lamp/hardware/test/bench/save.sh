#!/bin/bash
# save.sh ID IP — a lamp's test results into all three places: the lamp has them, this copies them to this Mac and sends them to the
# Device Tests API (../tools/results.py), nothing twice. The hardware lead, 25 Dec 2026: "send to api and lamp and mac, is MUST".
# Every tool that tests a lamp ends with it, and no lamp is reset before it has said yes (reset-lamp.sh). Three tries.
# Exit 0 all three have them, 3 the lamp has no record, 1 not saved: said loudly, with the command to run again.
D=$(cd "$(dirname "$0")" && pwd)
for wait in 10 30 0; do
  python3 "$D/../tools/results.py" save "$1" "$2"; r=$?
  case $r in 0) exit 0 ;; 3) exit 3 ;; esac
  sleep ${SAVE_WAIT:-$wait}
done
echo "NOT SAVED: lamp-$1's results are not on the lamp, on this Mac and in the API, all three. Again: bash $D/save.sh $1 $2"; exit 1
