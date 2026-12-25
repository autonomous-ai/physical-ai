#!/bin/bash
# wire-test.sh ID [quick] — on the lamp, as root, as the unit wire-test (bench/wire-test.sh starts it). Which servo's move
# drops the 12 V of a servo, and from which speed on (procedures/servo-wire-test.md): tools/wire-slow.py, one servo at a time,
#   1. slow, 9 degrees a second, 3 times each way (left out with "quick")
#   2. at the arm stress's speed, 53 degrees a second, 8 times each way
#   3. each servo that dropped it: at 18, 26 and 40 degrees a second, 3 times each way, to see from where it starts
# lampOS's own parts stay off for the test and after it, until the next boot (bench-hold.sh): hands may be on the arm then.
ID=$1; HOW=${2:-full}; H=${BENCH_HOME:-/home/orangepi}; R=${BENCH_DIR:-/var/lib/lamp-test/wire-test}; U=${BENCH_UNITS:-/etc/systemd/system}; UPD=${BENCH_UPD:-/var/lib/lampos-update}
[ "$(hostname)" = "lamp-$ID" ] || { echo "this is $(hostname), not lamp-$ID"; exit 1; }
D=$R/$(date +%Y%m%d-%H%M%S); mkdir -p "$D"; ln -sfn "$D" "$R/last"; exec > "$D/test.log" 2>&1
say() { echo "$(date +%H:%M:%S) $*"; }
end() {   # a verdict goes into the lamp's factory record too: the lamp, the Mac and the API all have it (bench/save.sh)
  case $* in GOOD*|LOOSE*) REC=${BENCH_REC:-/var/lib/lamp-test/factory.env}; touch "$REC"; sed -i -E '/^WIRE_TEST(_AT)?=/d' "$REC"
    { echo "WIRE_TEST=$*"; echo "WIRE_TEST_AT=$(date '+%F %T %z') ($HOW, $(basename "$D"))"; } >> "$REC" ;; esac
  say "$*"; echo "$*" > "$R/status"; chmod -R a+rX "$R"; exit "${rc:-0}"; }
echo "RUNNING" > "$R/status"; chmod a+rx "$R" "$D"; rc=1
for f in journal self migration-active; do [ -e "$UPD/$f.json" ] && end "STOPPED: a lampOS update is under way ($f.json)"; done
systemctl is-active -q lamp-product-migration.service && end "STOPPED: the rename is under way"
PRE=lamp; [ -f "$U/pai.target" ] && [ ! -L "$U/pai.target" ] && PRE=pai
. "$H/bench-hold.sh" || end "STOPPED: no bench-hold.sh in $H"
bench_hold $PRE || end "STOPPED: $HELD_WHY"
echo "servo,speed,up,drops_up,down,drops_down,at,lost" > "$D/result.csv"; n=0; export WIRE_FREE=$D/free.json
step() {   # PASSES SPEED SERVOS
  n=$((n + 1)); say "servo ${3//,/, } alone, $((($2 * 360 + 2048) / 4096)) degrees a second, $1 times each way"
  WIRE_CSV="$D/reads-$n.csv" python3 -u "$H/wire-slow.py" "$ID" "$1" "$2" "$3" > "$D/step-$n.log" 2>&1; r=$?
  grep -E 'DROP|stopped|NOT|not |in its way|free room' "$D/step-$n.log" | sort -u; sed -n 's/^ROW //p' "$D/step-$n.log" >> "$D/result.csv"; gzip -f "$D/reads-$n.csv" 2>/dev/null
  [ $r = 0 ] || end "STOPPED: $(grep -E 'stopped|only|not |another' "$D/step-$n.log" | tail -1 | cut -c1-200)"
}
[ "$HOW" = quick ] || step 3 100 4,5,1,2,3
step 8 600 4,5,1,2,3
bad=$(awk -F, 'NR>1 && $4+$6>0 {print $1}' "$D/result.csv" | sort -u | paste -sd, -)
if [ -n "$bad" ]; then for s in 200 300 450; do step 3 $s "$bad"; done; fi
rc=0
if [ -z "$bad" ]; then end "GOOD: no servo lost its power"
else end "LOOSE WIRE: the power of servo $(awk -F, 'NR>1 && $8 {gsub(/\+/," and ",$8); print $8}' "$D/result.csv" | sort | uniq -c | sort -rn | awk 'NR==1 {$1=""; print substr($0,2)}') drops when servo ${bad//,/ or } turns, from $(awk -F, 'NR>1 && $4+$6>0 {printf "%.0f\n", $2*360/4096}' "$D/result.csv" | sort -n | head -1) degrees a second on"; fi
