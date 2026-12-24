#!/bin/bash
# servo-bench.sh ID MINUTES — on the lamp, as root, as the unit servo-bench (bench/servo-bench.sh starts it):
# servo-stress.py with SERVO_STRESS_FULL=1,4,5 and every read logged. The hostname first: a wrong lamp is never moved.
# BENCH_HELD=1: servo-bench-loop.sh already keeps the lamp's body and updates off (HELD is lamp-names.sh's). CPU=0: without the processor load.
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
systemctl stop lamp-update
# the lamp's own body off by a condition on a hold file (a runtime mask does not work on lamps), so nothing starts it mid-run, nor after it
# while hands may be on the arm: both files are under /run, and the next boot clears them
BF=/run/lamp-test/hold-body; BH=/run/systemd/system/$B.service.d/zz-bench-hold.conf
mkdir -p "${BF%/*}" "${BH%/*}"; : > $BF; printf '[Unit]\nConditionPathExists=!%s\n' $BF > "$BH"; systemctl daemon-reload
systemctl stop $B
fi
systemctl is-active -q $B && { say "STOPPED: $B did not stop"; exit 1; }
echo "lampOS $(jq -c '[.installed.sequence]' /var/lib/lampos-update/state.json 2>/dev/null), $B stopped; SoC $(cat /sys/class/thermal/thermal_zone0/temp 2>/dev/null)"
grep -h -E '^(HAT|SERVO_CAL|SERVO_FIRMWARE|SERVO_MAX_ACCEL|BODY_POSES)=' /var/lib/lamp-test/factory.env; grep BODY_POSES $ENV_FILE
# how it moves: servo-bench/mode (bench/servo-bench.sh ID IP mode ...), read at the start of each block
ALL=0; SPEED=600; ACCEL=40; TALL=1; STILL=; [ -f /var/lib/lamp-test/servo-bench/mode ] && . /var/lib/lamp-test/servo-bench/mode
[ "${FEEL:-0}" = 1 ] && SPEED=100   # the loop's first minutes: slow over all the moves, a light touch ends it
say "RUNNING $MIN min$([ $ALL = 1 ] && echo ", all five at once at $SPEED counts a second$([ $TALL = 0 ] && echo ", without the tall pose")$([ -n "$STILL" ] && echo ", servo $STILL still")")"
SERVO_STRESS_CPU=${CPU:-1} SERVO_STRESS_RING=${CPU:-1} SERVO_STRESS_ALL=$ALL SERVO_STRESS_SPEED=$SPEED SERVO_STRESS_ACCEL=$ACCEL SERVO_STRESS_TALL=$TALL SERVO_STRESS_STILL=$STILL SERVO_STRESS_FULL=1,4,5 SERVO_STRESS_CSV=$D/trace.csv BODY_V2=yes python3 $H/servo-stress.py "$MIN"; rc=$?
tail -400 /var/lib/lamp-test/servo-stress.log > "$D/servo-stress.log"
chmod -R a+rX /var/lib/lamp-test/servo-bench
say "DONE exit $rc: $(grep -m1 'RECORD SERVO_STRESS=' "$D/run.log" | tail -1 | cut -c1-300)"
