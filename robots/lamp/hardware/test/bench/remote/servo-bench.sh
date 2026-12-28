#!/bin/bash
# servo-bench.sh ID MINUTES — on the lamp, as root, as the unit servo-bench (bench/servo-bench.sh starts it):
# servo-stress.py with SERVO_STRESS_FULL=1,4,5 and every read logged. The hostname first: a wrong lamp is never moved.
# BENCH_HELD=1: servo-bench-loop.sh already keeps lampOS's own parts off (bench-hold.sh; HELD is lamp-names.sh's). CPU=0: without the processor load.
ID=$1; MIN=$2; H=/home/orangepi
[ "$(hostname)" = "lamp-$ID" ] || { echo "this is $(hostname), not lamp-$ID"; exit 1; }
D=/var/lib/lamp-test/servo-bench/$(date +%Y%m%d-%H%M%S); mkdir -p "$D" && ln -sfn "$D" /var/lib/lamp-test/servo-bench/last
exec >>"$D/run.log" 2>&1
say() { echo "$(date '+%H:%M:%S') $*"; echo "$*" > /var/lib/lamp-test/servo-bench/status; }
. $H/lamp-names.sh || { say "STOPPED: ${MIXED:-no lamp-names.sh in $H}"; exit 1; }
B=$PRE-body
for f in journal self migration-active; do [ -e /var/lib/lampos-update/$f.json ] && { say "STOPPED: a lampOS update is under way ($f.json)"; exit 1; }; done
systemctl is-active -q lamp-product-migration.service && { say "STOPPED: the rename is under way"; exit 1; }
if [ "${BENCH_HELD:-0}" != 1 ]; then
  . $H/bench-hold.sh || { say "STOPPED: no bench-hold.sh in $H"; exit 1; }
  bench_hold $PRE || { say "STOPPED: $HELD_WHY"; exit 1; }
fi
systemctl is-active -q $B && { say "STOPPED: $B did not stop"; exit 1; }
echo "lampOS $(jq -c '[.installed.sequence]' /var/lib/lampos-update/state.json 2>/dev/null), $B stopped; SoC $(cat /sys/class/thermal/thermal_zone0/temp 2>/dev/null)"
grep -h -E '^(HAT|SERVO_CAL|SERVO_FIRMWARE|SERVO_MAX_ACCEL|BODY_POSES)=' /var/lib/lamp-test/factory.env; grep BODY_POSES $ENV_FILE
# how it moves: servo-bench/mode (bench/servo-bench.sh ID IP mode ...), read at the start of each block
ALL=0; SPEED=600; ACCEL=40; TALL=1; STILL=; SHARE=1; [ -f /var/lib/lamp-test/servo-bench/mode ] && . /var/lib/lamp-test/servo-bench/mode
[ "${FEEL:-0}" = 1 ] && SPEED=100   # the loop's first minutes: slow over all the moves, a light touch ends it
say "RUNNING $MIN min$([ $ALL = 1 ] && echo ", all five at once at $SPEED counts a second$([ $TALL = 0 ] && echo ", without the tall pose")$([ $TALL = hold ] && echo ", the arm still at the high stand")$([ -n "$STILL" ] && echo ", servo $STILL still")$([ "$SHARE" = 1 ] || echo ", $SHARE of the whole range")")"
SERVO_STRESS_CPU=${CPU:-1} SERVO_STRESS_RING=${CPU:-1} SERVO_STRESS_ALL=$ALL SERVO_STRESS_SPEED=$SPEED SERVO_STRESS_ACCEL=$ACCEL SERVO_STRESS_TALL=$TALL SERVO_STRESS_STILL=$STILL SERVO_STRESS_SHARE=$SHARE SERVO_STRESS_FULL=1,4,5 SERVO_STRESS_CSV=$D/trace.csv BODY_V2=yes python3 $H/servo-stress.py "$MIN"; rc=$?
tail -400 /var/lib/lamp-test/servo-stress.log > "$D/servo-stress.log"
chmod -R a+rX /var/lib/lamp-test/servo-bench
# The result belongs to the lamp, whoever ran it: into its factory record too, which goes with every later factory run (the hardware
# lead, 25 Dec: b3dd had passed here in the morning, and nothing of it was in its record).
r=$(sed -n 's/^RECORD SERVO_STRESS=//p' "$D/run.log" | tail -1); REC=${BENCH_REC:-/var/lib/lamp-test/factory.env}
if [ -n "$r" ]; then
  touch "$REC"; sed -i -E '/^BENCH_STRESS(_CPU|_AT)?=/d' "$REC"
  { echo "BENCH_STRESS=$r"; echo "BENCH_STRESS_CPU=$(sed -n 's/^RECORD SERVO_STRESS_CPU_RESULT=//p' "$D/run.log" | tail -1)"
    echo "BENCH_STRESS_AT=$(date '+%F %T %z') ($MIN min, $([ $ALL = 1 ] && echo "all five at once" || echo "one after another"), $(basename "$D"))"; } >> "$REC"
fi
say "DONE exit $rc: $(grep -m1 'RECORD SERVO_STRESS=' "$D/run.log" | tail -1 | cut -c1-300)"
