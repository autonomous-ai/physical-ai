# bench-hold.sh — sourced on the lamp, as root, by servo-bench.sh, servo-bench-loop.sh and wire-test.sh: lampOS's own parts that
# could get into a run nobody stands by, held off until the next boot: the updater, the voice, the controls and the body.
#   body      it moves the arm, and hands may be on it once a run has let it go
#   controls  a button or a touch pad held 5 to 15 s switches the lamp off, 3 s sends it to sleep. A renamed HAT v2 lamp that has
#             no wiring of its own yet reads a touch pad on its head as that button
#   voice     without the controls it hears nothing, and it counts their loss as a fault while it runs
#   updater   it takes a voice that does not run for a quiet moment and starts an update. So it stops first
# By a condition on one hold file (a runtime mask does not work on lamps). In place before the reload, which can have lampOS start
# every stopped part of a set-up lamp again. All of it is under /run, which the next boot empties.
bench_hold() {   # lamp or pai, the lamp's names; 1 when a part does not stop, and HELD_WHY says which
  local run=${BENCH_RUN:-/run} u units="lamp-update ${VOICE:-$1-voice} $1-controls $1-body"   # VOICE: lamp-names.sh's, one program or four
  mkdir -p "$run/lamp-test" && : > "$run/lamp-test/hold-body" || { HELD_WHY="no hold file in $run/lamp-test"; return 1; }
  for u in $units; do
    mkdir -p "$run/systemd/system/$u.service.d"
    printf '[Unit]\nConditionPathExists=!%s\n' "$run/lamp-test/hold-body" > "$run/systemd/system/$u.service.d/zz-bench-hold.conf"
  done
  systemctl daemon-reload
  for u in $units; do
    systemctl stop "$u"
    systemctl is-active -q "$u" && { HELD_WHY="$u did not stop"; return 1; }
  done
  return 0
}
