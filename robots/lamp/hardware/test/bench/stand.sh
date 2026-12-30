#!/bin/bash
# usage: stand.sh ID IP [look] — a v2 arm onto its own stand, on a lamp that has updated itself since its test and looks at the table (../tools/arm-stand.sh).
# HANDS OFF the lamp: it folds, and stands up again, half a minute. A lamp that stands right is not moved, and a v1 arm keeps its own stand. "look" only says
# how it stands. What it changed goes into the lamp's record, onto this Mac and to the API (save.sh). A lamp that ships needs factory env again instead: that
# writes the stand too, and gives the PASS (about 7 min, a passed stress is not done again).
D=$(cd "$(dirname "$0")" && pwd); T=$D/../tools; ID=${1:-}; IP=${2:-}; DO=set; [ "${3:-}" != look ] || DO=look
[[ $ID =~ ^[0-9a-f]{4}$ && -n $IP ]] || { sed -n '2,6p' "$0"; exit 2; }
bash "$T/kit-newest.sh"; case $? in 3) exec bash "$0" "$@" ;; 0) ;; *) echo "nothing done"; exit 1 ;; esac   # the newest kit on GitHub, always
command -v sshpass >/dev/null || PATH=$D:$PATH
O="-o UserKnownHostsFile=/dev/null -o StrictHostKeyChecking=no -o LogLevel=ERROR -o ConnectTimeout=8"; H=orangepi@$IP; F=/tmp/arm-stand-$ID
# the hostname first, before anything is written: a wrong IP must never reach another lamp
G='[ "$(hostname)" = lamp-'$ID' ] || { echo "this is $(hostname), not lamp-'$ID'"; exit 1; }'
sshpass -p orangepi ssh -n $O $H "$G; rm -rf $F && mkdir $F" && sshpass -p orangepi scp -q $O "$T/lamp-names.sh" "$T/arm-stand.sh" "$T/servo-calibrate.py" $H:$F/ || { echo "lamp-$ID at $IP: nothing done"; exit 1; }
out=$(sshpass -p orangepi ssh $O $H "bash -s -- $ID $DO $F" 2>&1 <<'ON_THE_LAMP'
[ "$(hostname)" = "lamp-$1" ] || { echo "this is $(hostname), not lamp-$1"; exit 1; }
P(){ echo orangepi | sudo -S -p "" "$@"; }
P bash "$3/arm-stand.sh" "$1" "$2" > "$3/out" 2>&1; cat "$3/out"
mapfile -t kv < <(sed -n 's/^RECORD //p' "$3/out")
[ ${#kv[@]} = 0 ] || [ ! -f /home/orangepi/factory-run.sh ] || P bash /home/orangepi/factory-run.sh note "$1" "${kv[@]}" >/dev/null
rm -rf "$3"
ON_THE_LAMP
)
said=$(grep '^STAND|' <<<"$out" | tail -1); [ -n "$said" ] || { echo "lamp-$ID: no answer: $(tail -3 <<<"$out")"; exit 1; }
echo "lamp-$ID: ${said#STAND|}"
if [ $DO = set ] && grep -q '^RECORD ' <<<"$out"; then bash "$D/save.sh" "$ID" "$IP"; fi
[[ $said == "STAND|ok|"* ]]
