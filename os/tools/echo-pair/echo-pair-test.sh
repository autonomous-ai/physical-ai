#!/bin/sh
# on-lamp.sh against stand-ins for systemctl, aplay and the rest: no lamp, no sound. `sh echo-pair-test.sh`
set -u
cd "$(dirname "$0")" || exit 1
T=$(mktemp -d) || exit 1
trap 'rm -rf "$T"' EXIT
mkdir "$T/bin"
stub() { printf '#!/bin/sh\n%s\n' "$2" > "$T/bin/$1"; chmod +x "$T/bin/$1"; }
stub systemctl 'echo "systemctl $*" >> "$T/did"; case "$1" in is-active) grep -q "^systemctl stop.*$2" "$T/did" && ! grep -q "^systemctl start.*$2" "$T/did" && echo inactive || echo active;; esac'
stub systemd-run 'echo "guard $*" >> "$T/did"'
stub amixer 'echo "  Mono: Playback 35 [35%] [-20dB]"'
stub arecord 'for f; do :; done; echo "record $f" >> "$T/did"; [ -z "${NO_MIC2:-}" ] || case $f in *mic2*) exit 1;; esac; : > "$f"; exec sleep 30'
stub aplay 'echo "play" >> "$T/did"; if [ -n "${MUTES:-}" ]; then echo "{\"muted\":true}" > "$T/gate"; exec /bin/sleep 5; fi; [ -z "${NO_PLAY:-}" ]'
stub sleep '[ "$1" = 30 ] && exec /bin/sleep 30; exec /bin/sleep 0.2'
export T PATH="$T/bin:$PATH" ECHO_PAIR_MUTE="$T/mute $T/gate"
bad=0
check() { if eval "$2"; then echo "ok   $1"; else echo "FAIL $1"; bad=1; fi; }
run() { rm -rf "$T/d" "$T/did"; mkdir "$T/d"; echo x > "$T/d/story.wav"; : > "$T/did"; sh on-lamp.sh 60 "$T/d" > "$T/out" 2>&1; rc=$?; }

OPEN='{"version":1,"clock_id":"c1","muted":false,"through_us":70}'
GUARDED='{"version":1,"clock_id":"c1","muted":true,"through_us":70}'
alone() { check "$1" '[ $rc -ne 0 ] && ! grep -Eq "^systemctl stop|^record|^play" "$T/did"'; }
run; alone "no record of the voice's: left alone"
echo "$GUARDED" > "$T/mute"; run; alone "a muted lamp is left alone"
printf 'c1\n70\n' > "$T/mute.restart-guard"; run
check "a running voice's own guard is nobody's mute" '[ $rc -eq 0 ] && grep -q "^play" "$T/did"'
printf 'c1\n71\n' > "$T/mute.restart-guard"; run; alone "a mute that isn't the guard's own"
printf 'c1\n70\n' > "$T/mute.restart-guard"; echo '{"version":1,"clock_id":"c1","muted":true,"through_us":70,"reason":"sleep"}' > "$T/mute"; run; alone "asleep: left alone"
echo "$GUARDED" > "$T/mute"; echo '{"muted":true}' > "$T/gate"; run; alone "the gate's mute, beside the voice's guard"
rm "$T/gate" "$T/mute.restart-guard"; echo "$OPEN" > "$T/mute"; MUTES=1; export MUTES; run; unset MUTES
check "a mute while it records ends it, put back" '[ $rc -ne 0 ] && grep -q "somebody muted" "$T/out" && grep -q "start pai-voice pai-ears" "$T/did"'
rm -f "$T/gate"; run
check "plays, records both, says when" '[ $rc -eq 0 ] && grep -q "^story	" "$T/out" && [ "$(grep -c ^record "$T/did")" = 2 ]'
check "guard armed before the stop" '[ "$(grep -En "^guard|stop pai-voice" "$T/did" | head -1 | grep -c guard)" = 1 ]'
check "both started again, guard off" 'grep -q "start pai-voice pai-ears" "$T/did" && grep -q "stop zz-echo-pair-guard.timer" "$T/did"'
NO_PLAY=1; export NO_PLAY; run; unset NO_PLAY
check "a story that fails still puts back" '[ $rc -ne 0 ] && grep -q "start pai-voice pai-ears" "$T/did"'
NO_MIC2=1; export NO_MIC2; run; unset NO_MIC2
check "no mic2: nothing played, put back" '[ $rc -ne 0 ] && ! grep -q "^play" "$T/did" && grep -q "start pai-voice" "$T/did"'
exit $bad
