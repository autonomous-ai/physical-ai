#!/bin/sh
# Runs ON THE LAMP, as root, sent there by echo-pair.sh: `sh on-lamp.sh SECONDS DIR`.
# Stops pai-voice and pai-ears, which hold the speaker and the two microphones, plays DIR/story.wav and records both
# microphones raw beside it, then starts again what it stopped. It changes no volume and no setting.
#
# - A person's mute stands, the voice's or the gate's: nothing is recorded then, nor with a record that can't be read or
#   no voice's record at all. A mute that comes while it records ends it.
# - A timer on the lamp (zz-echo-pair-guard) starts the two again by itself if this shell or the Mac is lost.
set -u
SECONDS_LONG=$1 DIR=$2
MUTE=${ECHO_PAIR_MUTE:-"/var/lib/pai/voice/mute/record.json /var/lib/pai-gate/mute.json"}  # others only in the test
GUARD=zz-echo-pair-guard
say() { echo "echo-pair: $1"; }
fail() { say "$1" >&2; exit 1; }
# The next two are tools/brain-v3-arm/barm-steps.sh.in's own, as they are there.
# A running voice keeps its restart guard in its record: muted, with record.json.restart-guard
# naming the record's clock_id and through_us (pai-voice's hand_controls.rs). That's no one's mute.
voices_guard() {   # $1 the record, $2 what it holds
  [ -f "$1.restart-guard" ] || return 1
  { read -r clock; read -r through; } < "$1.restart-guard" || return 1
  [ -n "$clock" ] && [ -n "$through" ] || return 1
  echo "$2" | grep -Eq "\"clock_id\"[[:space:]]*:[[:space:]]*\"$clock\"" &&
    echo "$2" | grep -Eq "\"through_us\"[[:space:]]*:[[:space:]]*$through([^0-9]|\$)" &&
    ! echo "$2" | grep -q '"reason"'
}
mute_now() {   # the strongest record's: muted, asleep or open; one that can't be read is a mute
  w=open
  for f in $MUTE; do
    [ -e "$f" ] || continue
    if ! t=$(cat "$f" 2>/dev/null); then w=muted; continue; fi
    echo "$t" | grep -Eq '"muted"[[:space:]]*:[[:space:]]*true' || continue
    if voices_guard "$f" "$t"; then continue; fi
    # The gate says a sleep as sleep: true, the voice as reason: "sleep".
    if echo "$t" | grep -Eq '"sleep"[[:space:]]*:[[:space:]]*true|"reason"[[:space:]]*:[[:space:]]*"sleep"'; then [ $w = muted ] || w=asleep; else w=muted; fi
  done
  echo $w
}

case "$SECONDS_LONG" in '' | *[!0-9]*) fail "SECONDS must be a whole number" ;; esac
[ "$SECONDS_LONG" -le 330 ] || fail "at most 330 s"
[ -s "$DIR/story.wav" ] || fail "no story in $DIR"
command -v aplay >/dev/null && command -v arecord >/dev/null || fail "no aplay or arecord here"
[ -s "${MUTE%% *}" ] || fail "no mute record of the voice's; nothing done"
[ "$(mute_now)" = open ] || fail "the lamp is $(mute_now); nothing done"
[ "$(systemctl is-active pai-voice)" = active ] || fail "pai-voice isn't active; nothing done"
STOPPED=pai-voice
[ "$(systemctl is-active pai-ears)" = active ] && STOPPED="pai-voice pai-ears"

put_back() {
  trap '' HUP INT TERM PIPE
  [ -n "${A:-}" ] && kill "$A" 2>/dev/null
  [ -n "${B:-}" ] && kill "$B" 2>/dev/null
  [ -n "${P:-}" ] && kill "$P" 2>/dev/null
  # shellcheck disable=SC2086
  systemctl start $STOPPED
  sleep 3
  for unit in $STOPPED; do say "$unit is $(systemctl is-active "$unit")"; done
  if [ "$(systemctl is-active pai-voice)" = active ]; then
    systemctl stop $GUARD.timer 2>/dev/null
    systemctl reset-failed $GUARD.timer $GUARD.service 2>/dev/null
  else
    say "pai-voice did NOT come back; the guard tries again within $((SECONDS_LONG + 60)) s"
  fi
}
# shellcheck disable=SC2086
systemd-run -q --unit=$GUARD --on-active=$((SECONDS_LONG + 60)) systemctl start $STOPPED || fail "no guard timer; nothing done"
trap 'exit 129' HUP INT TERM PIPE
trap put_back EXIT
# shellcheck disable=SC2086
systemctl stop $STOPPED || fail "could not stop $STOPPED"
amixer -c allwinnerhdmi sget Speaker 2>/dev/null | grep -o '\[[0-9]*%\]' | head -1 | sed 's/^/echo-pair: speaker /'
now() { printf '%s\t%s\t%s\n' "$1" "$(cut -d' ' -f1 /proc/uptime)" "$(date +%s.%N)" | tee -a "$DIR/times.tsv"; }
arecord -q -D plug:device_micro2 -t raw -f S16_LE -r 16000 -c 1 "$DIR/mic2.pcm" & A=$!
arecord -q -D plug:device_micro1 -t raw -f S16_LE -r 16000 -c 1 "$DIR/mic1.pcm" & B=$!
now recording
sleep 3
kill -0 $A 2>/dev/null || fail "mic2 did not open"
kill -0 $B 2>/dev/null || { say "mic1 did not open; mic2 alone"; B=; }
now story
aplay -q -D plug:device_speaker "$DIR/story.wav" & P=$!
while kill -0 $P 2>/dev/null; do
  [ "$(mute_now)" = open ] || fail "somebody muted the lamp; the recording ends"
  sleep 1
done
wait $P || fail "the story did not play"
P=
now story_over
sleep 3
