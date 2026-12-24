#!/bin/bash
# servo-bench-loop.sh ID — on the lamp, as root, as the unit servo-bench-loop: servo-bench.sh blocks of 25 min, one after
# another, without the processor load, until the file "stop" is there (bench/servo-bench.sh ID IP stop). The lamp's body and
# updates stay off for the whole loop and after it, until the next boot: hands may be on the arm once it is let go (24 Dec:
# lifting the hold at the end made the body try to start three times under a hand). After each block its log is summed up (blocks.csv), then packed.
# A servo at its heat limit: the arm lies let go until all five are under COOL_C, then the loop goes on; three in a row end it.
# A servo that loses its 12 V for a moment (a loose wire): the arm folded and let go, the loop goes on after CUT_WAIT s, the
# drop-out is one line in cuts.log; ten blocks in a row ended by one, or a servo that does not come back, end the loop.
# Anything else that stops a block (a strain, a swing held up, a servo that does not answer) ends the loop: a person looks first.
ID=$1; H=${BENCH_HOME:-/home/orangepi}; R=${BENCH_DIR:-/var/lib/lamp-test/servo-bench}; U=${BENCH_UNITS:-/etc/systemd/system}; RUN=${BENCH_RUN:-/run}; UPD=${BENCH_UPD:-/var/lib/lampos-update}
COOL_C=45
[ "$(hostname)" = "lamp-$ID" ] || { echo "this is $(hostname), not lamp-$ID"; exit 1; }
mkdir -p "$R"; rm -f "$R/stop" "$R/next"
st() { echo "$(date '+%F %T') $*" >> "$R/loop.log"; echo "$*" > "$R/loop-status"; }
held() { grep -q 'NOT folded' "${D:-}/run.log" 2>/dev/null && echo "; the arm is NOT folded: it stands and is held, look before a hand is in it"; }   # after the last block
st "WAITING for the block that is on"
while systemctl is-active -q servo-bench; do sleep "${BENCH_STEP:-5}"; done
[ -e "$R/stop" ] && { st "ENDED before the first block"; exit 0; }
# never stopped in the middle of an update: the third cut in a row and lampOS refuses that build for good
for f in journal self migration-active; do [ -e "$UPD/$f.json" ] && { st "PROBLEM: a lampOS update is under way ($f.json): nothing stopped, nothing moved"; exit 1; }; done
systemctl is-active -q lamp-product-migration.service && { st "PROBLEM: the rename is under way: nothing stopped, nothing moved"; exit 1; }
B=lamp-body; [ -f $U/pai.target ] && [ ! -L $U/pai.target ] && B=pai-body
BF=$RUN/lamp-test/hold-body; BH=$RUN/systemd/system/$B.service.d/zz-bench-hold.conf
systemctl stop lamp-update
mkdir -p "${BF%/*}" "${BH%/*}"; : > "$BF"; printf '[Unit]\nConditionPathExists=!%s\n' "$BF" > "$BH"; systemctl daemon-reload
systemctl stop $B
n=0; heat=0; cut=0
if [ -z "${BENCH_NO_FEEL:-}" ] && grep -q '^ALL=1' "$R/mode" 2>/dev/null; then   # nobody may have seen the place: 5 min slow first
  st "FEELING its way: 5 min slow over all the moves"; BENCH_HELD=1 CPU=0 FEEL=1 /bin/bash "$H/servo-bench.sh" "$ID" 5
  D=$(readlink "$R/last"); why=$(grep -m1 '^RECORD SERVO_STRESS=' "$D/run.log" 2>/dev/null | cut -d= -f2- | cut -c1-160); nice gzip -f "$D/trace.csv" 2>/dev/null; chmod -R a+rX "$R"
  case $why in PASS*) st "FELT its way: nothing touched" ;; *) [ -e "$R/stop" ] || { st "PROBLEM while it felt its way: ${why:-no result, see $D/run.log}$(held)"; exit 1; } ;; esac
fi
while [ ! -e "$R/stop" ]; do
  n=$((n + 1)); st "BLOCK $n running"
  BENCH_HELD=1 CPU=0 /bin/bash "$H/servo-bench.sh" "$ID" 25
  D=$(readlink "$R/last"); why=$(grep -m1 '^RECORD SERVO_STRESS=' "$D/run.log" 2>/dev/null | cut -d= -f2- | cut -c1-160)
  if [ -s "$D/trace.csv" ]; then
    nice python3 "$H/servo-bench-sum.py" "$D/trace.csv" "$D/summary.json" "$R/blocks.csv" > "$D/summary.txt" 2>&1
    nice gzip -f "$D/trace.csv"
  fi
  chmod -R a+rX "$R"
  [ -e "$R/stop" ] && break
  if [ -e "$R/next" ]; then   # only a block that was told to stop: a fault is a fault, new mode or not
    rm -f "$R/next"; [ -n "$(held)" ] || case $why in *"stopped (SIGTERM)"*|PASS*) st "BLOCK $n cut short for a new mode"; continue ;; esac
  fi
  case $why in
    *"power lost"*) cut=$((cut + 1)); heat=0; st "POWER CUT $cut in a row, block $n: $why"
      echo "$(date '+%F %T') $(grep -m1 'power lost' "$D/run.log" | cut -c10-240)" >> "$R/cuts.log"
      grep -q 'NOT folded' "$D/run.log" && { st "PROBLEM after a power cut, the arm is not folded: $why"; exit 1; }
      [ $cut -ge 10 ] && { st "PROBLEM: ten power cuts in a row, the last: $why"; exit 1; }
      sleep "${BENCH_CUT_WAIT:-60}" ;;
    PASS*) heat=0; cut=0; st "BLOCK $n done: $why" ;;
    *" C at rest"*) heat=$((heat + 1)); st "COOLING after block $n: $why"
      [ $heat -ge 3 ] && { st "PROBLEM: three heat stops in a row, the last: $why$(held)"; exit 1; }
      end=$(( $(date +%s) + 3600 ))
      while [ ! -e "$R/stop" ] && [ "$(date +%s)" -lt $end ]; do
        sleep "${BENCH_COOL_STEP:-60}"; t=$(python3 "$H/servo-temps.py" 2>/dev/null); [ -n "$t" ] && [ "$t" -lt $COOL_C ] && break
      done ;;
    *) st "PROBLEM in block $n: ${why:-no result, see $D/run.log}$(held)"; exit 1 ;;
  esac
done
[ -z "$(held)" ] || { st "PROBLEM: stopped after $n blocks$(held)"; exit 1; }
st "ENDED by the stop, after $n blocks; the arm is folded and let go; the lamp's own body and updates stay off until the next boot"
