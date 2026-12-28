#!/bin/bash
# servo-bench.sh ID IP [MINUTES=25] — the servo benchmark on one test lamp (README, "Servo benchmark"): yaw, roll and head
# pitch over their whole range, shoulder and elbow as in the v2 stress, every read logged and copied to this Mac.
#   servo-bench.sh ID IP loop    blocks of 25 min one after another, on the lamp by itself, until "stop"; only on a lamp that never ships
#   servo-bench.sh ID IP mode one              one joint at a time (the start)
#   servo-bench.sh ID IP mode all [SPEED] [ACCEL] [low] [still=N]   all five at once ("low": without the tall pose; still=4: that servo holds still), 600 and 40; over 600 only with the base clamped or
#                                3 kg on it (the lamp can tip): CLAMPED=yes says that a person has seen to it
#                                arm-still: the arm goes up to the high stand and stays, and yaw, roll and the head's whole nod swing. Up to 3400, all a servo
#                                has, without a clamp: 25 mm of the 76 to the edge by the mass model (45 with all five at 600; the arm at full speed 120)
#                                straight: on its way up the arm stands straight, the highest it gets (its head 50 cm over the desk), for 2 s
#                                half: yaw, roll and the nod take half of their whole range, round the high stand's pose
#   CPU=0 / FEEL=1 before a run of MINUTES: without the processor load / slow, a light touch ends it (first, when nobody has seen the place)
#   servo-bench.sh ID IP stop    the arm folds and lets go, the loop ends, its logs are copied here
#   servo-bench.sh ID IP watch   says each new state; ends when the loop has ended, has a problem or is not reached for 15 min
#   servo-bench.sh ID IP pull    copies the logs here, the loop goes on
#   servo-bench.sh ID IP send    the last run's result to the Device Tests API, if it is not there yet (a run sends its own)
ID=${1:?ID}; IP=${2:?IP}; MIN=${3:-25}; D=$(cd "$(dirname "$0")" && pwd); T=$D/../tools
O="-o UserKnownHostsFile=/dev/null -o StrictHostKeyChecking=no -o LogLevel=ERROR -o ConnectTimeout=8"
on() { "$D/sshpass" -p orangepi ssh $O orangepi@"$IP" "$@"; }
h=$(on hostname) || { echo "lamp-$ID does not answer at $IP"; exit 1; }
[ "$h" = "lamp-$ID" ] || { echo "$IP is $h, not lamp-$ID: nothing done"; exit 1; }
put() { on "cat > /home/orangepi/$(basename "$1").new && mv /home/orangepi/$(basename "$1").new /home/orangepi/$(basename "$1")" < "$1" || { echo "copy failed"; exit 1; }; }   # a running script keeps its own file
root() { on "echo orangepi | sudo -S -p '' $*"; }
B=/var/lib/lamp-test/servo-bench; R=~/.factory-lamp/records/lamp-$ID/servo-bench; mkdir -p "$R"
# one program at a time on the servo wire: whatever of these is on (the same as remote/start.sh asks) ends a start here
free() { local u; u=$(on "for u in $*; do systemctl is-active -q \$u && echo \$u; done"); [ -z "$u" ] || { echo "lamp-$ID: $(echo $u) is on already, nothing started"; exit 1; }; }
pull() { on "cd $B && tar cz --exclude=trace.csv ." | tar xz -C "$R" 2>/dev/null; echo "logs: $R ($(tail -n +2 "$R/blocks.csv" 2>/dev/null | awk -F, '$3==1' | wc -l | tr -d ' ') blocks summed up)"; }
# One finished run to the Device Tests API, as every factory run is (the hardware lead, 25 Dec). Once: its answer stays in the run's
# folder here as api-sent. Not one that was stopped by hand: it says nothing about the lamp.
send() {   # the run's folder
  local d=$R/$1 r p o s e; [ -s "$d/run.log" ] && [ ! -e "$d/api-sent" ] || return 0
  r=$(sed -n 's/^RECORD SERVO_STRESS=//p' "$d/run.log" | tail -1); case $r in ""|*"stopped (SIG"*) return 0 ;; esac
  o=fail; case $r in PASS*) o=pass ;; esac; grep -q '^RECORD SERVO_STRESS_CPU_RESULT=FAIL' "$d/run.log" && o=fail
  p=$(mktemp); sed -n -E 's/^RECORD //p; /^(HAT|SERVO_CAL|SERVO_FIRMWARE|SERVO_MAX_ACCEL)=/p' "$d/run.log" |
    jq -Rn --arg w "servo benchmark, not a factory run: servo-bench/$1" '[inputs | capture("^(?<key>[A-Z][A-Z0-9_]*)=(?<value>.*)$")?] | from_entries + {WHERE: $w}' > "$p"
  s=$(date -j -f %Y%m%d-%H%M%S "$1" +%s 2>/dev/null || date -d "${1:0:8} ${1:9:2}:${1:11:2}:${1:13:2}" +%s); e=$(stat -f %m "$d/run.log" 2>/dev/null || stat -c %Y "$d/run.log")
  r=$(DEVICE_TESTS_MAC=lamp-$ID DEVICE_TESTS_BUILD=$(sed -n 's/^lampOS \[\([0-9]*\)\].*/\1/p' "$d/run.log" | head -1) DEVICE_TESTS_ENDED=$e bash "$T/device-tests.sh" check servo-stress $o "$p" "$s"); rm -f "$p"; echo "$r"
  case $r in DEVICE_TESTS_SENT=no*|DEVICE_TESTS_SENT=FAIL*|"") echo "NOT in the API: servo-bench.sh $ID $IP send sends it again" ;; *) echo "$r" > "$d/api-sent" ;; esac
}
# Whether this lamp is marked as one that never ships: in its own record, or by its board in this Mac's list (as reset-lamp.sh asks).
internal() {
  root "grep -q '^INTERNAL_USE=.' /var/lib/lamp-test/factory.env" 2>/dev/null && return 0
  local e; e=$(on cat /sys/class/net/end0/address 2>/dev/null); [ -n "$e" ] && grep -qi "^$e " "${STATE:-$HOME/.factory-lamp}/lists/internal-lamps.txt" 2>/dev/null
}
case $MIN in
loop)
  # it goes on until the lamp breaks, so no lamp that ships does it (the hardware lead, 25 Dec: "only a024 for test")
  internal || { echo "lamp-$ID is a lamp to ship: the endless run wears a lamp out, and only one marked as internal does it (INTERNAL_USE in its record, or its board in ~/.factory-lamp/lists/internal-lamps.txt). Nothing started"; exit 1; }
  free servo-bench-loop wire-test factory-run lamp-burn-in   # a block that is on, it waits for
  for f in "$T/servo-stress.py" "$T/lamp-names.sh" "$T/servo-bench-sum.py" "$T/servo-temps.py" "$D/remote/bench-hold.sh" "$D/remote/servo-bench.sh" "$D/remote/servo-bench-loop.sh"; do put "$f"; done
  root "systemd-run --unit=servo-bench-loop --collect /bin/bash /home/orangepi/servo-bench-loop.sh $ID" || exit 1
  sleep 4; echo "$(on "cat $B/loop-status")"; exit ;;
mode)
  case ${4:-} in one) m="ALL=0" ;; all) m="ALL=1 SPEED=${5:-600} ACCEL=${6:-40} TALL=1 STILL="; for w in "${@:7}"; do case $w in low) m="${m/TALL=1/TALL=0}" ;; arm-still) m="${m/TALL=1/TALL=hold}" ;; straight) m="${m/TALL=1/TALL=straight}" ;; half) m="${m/ STILL=/ SHARE=0.5 STILL=}" ;; still=[145]) m="${m%STILL=*}STILL=${w#still=}" ;; *) echo "not known: $w"; exit 1 ;; esac; done ;; *) echo "mode one, or mode all [SPEED] [ACCEL] [low] [arm-still] [straight] [half] [still=N]"; exit 1 ;; esac
  if [ "${4:-}" = all ] && [ "${5:-600}" -gt 600 ] && [ "${CLAMPED:-}" != yes ] && [[ $m != *TALL=hold* ]]; then echo "over 600 the lamp can tip: clamp its base or put 3 kg on it, then CLAMPED=yes"; exit 1; fi
  free factory-run   # its stress is this very program
  for f in "$T/servo-stress.py" "$T/lamp-names.sh" "$T/servo-bench-sum.py" "$D/remote/bench-hold.sh" "$D/remote/servo-bench.sh"; do put "$f"; done
  # the folder is not there before a lamp's first run; a mode that was not written would let the loop run another test, and not feel its way
  on "echo $m | tr ' ' '\n' > /home/orangepi/servo-bench-mode" && root "sh -c 'mkdir -p $B && install -m 644 /home/orangepi/servo-bench-mode $B/mode && touch $B/next'" || { echo "the mode was NOT written on lamp-$ID: run this again before a loop"; exit 1; }
  echo "lamp-$ID, from its next block on: $m"
  on 'pgrep -f "python3 /home/orangepi/servo-stress.py" >/dev/null' && root 'pkill -TERM -f "python3 /home/orangepi/servo-stress.py"' && sleep 25
  on "cat $B/loop-status $B/status 2>/dev/null"; exit 0 ;;
stop)
  root "touch $B/stop"; on 'pgrep -f "python3 /home/orangepi/servo-stress.py" >/dev/null' && root 'pkill -TERM -f "python3 /home/orangepi/servo-stress.py"'
  for i in $(seq 40); do s=$(on "cat $B/loop-status"); case $s in ENDED*|PROBLEM*) break ;; esac; sleep 3; done; echo "$s"; pull; exit ;;
pull) pull; exit ;;
send) pull; send "$(on "readlink $B/last" | xargs basename)"; bash "$D/save.sh" "$ID" "$IP"; exit ;;
watch)
  last=; miss=0
  while :; do
    if s=$(on "cat $B/loop-status; systemctl is-active servo-bench-loop" 2>/dev/null) || [ -n "$s" ]; then
      miss=0; a=$(tail -1 <<<"$s"); s=$(head -1 <<<"$s"); [ "$s" != "$last" ] && { echo "$(date '+%F %T') $s"; last=$s; }
      case $s in ENDED*|PROBLEM*) pull; exit ;; esac
      [ "$a" = active ] || { echo "the loop is not on any more (the last: $s)"; pull; exit 1; }
    else miss=$((miss + 1)); [ $miss -ge 15 ] && { echo "lamp-$ID not reached for 15 min (the last: $last)"; exit 1; }; fi
    sleep 60
  done ;;
esac
free servo-bench servo-bench-loop wire-test factory-run lamp-burn-in
for f in "$T/servo-stress.py" "$T/lamp-names.sh" "$D/remote/bench-hold.sh" "$D/remote/servo-bench.sh"; do put "$f"; done
on "echo orangepi | sudo -S -p '' systemd-run --unit=servo-bench --collect --setenv=CPU=${CPU:-1} --setenv=FEEL=${FEEL:-0} /bin/bash /home/orangepi/servo-bench.sh $ID $MIN" || exit 1
last=; end=$(( $(date +%s) + MIN * 60 + 600 ))
while [ "$(date +%s)" -lt $end ]; do
  sleep 15; s=$(on 'cat /var/lib/lamp-test/servo-bench/status; tail -1 /var/lib/lamp-test/servo-stress.log' 2>/dev/null) || continue
  [ "$s" != "$last" ] && { echo "$(date +%T) $(tr '\n' ' ' <<<"$s" | cut -c1-420)"; last=$s; }
  grep -q -E '^(DONE|STOPPED)' <<<"$s" && break
done
on 'cd /var/lib/lamp-test/servo-bench && tar cz "$(readlink last | xargs basename)"' | tar xz -C "$R" && { l=$(on "readlink $B/last" | xargs basename); echo "logs: $R/$l"; send "$l"; bash "$D/save.sh" "$ID" "$IP"; }
