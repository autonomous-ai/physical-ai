#!/bin/bash
# The lamp's own voice as its microphones hear it, beside what its speaker was given: the pair an echo canceller is
# judged on. The running voice can't record it: `pai-voice serve` refuses raw sound, and `mic2/audio` comes after the
# canceller.
#
#   PAI_HOST=... ./echo-pair.sh LABEL        # settings as tools/played/lamp_ssh; take the lamp's lock first
#
# STORY=story-names.txt reads another one, 313 s long. For its first 149 s the lamp's name, "stop" and "wait" come again
# and again, and what is left of them after the canceller must be nobody's call. Then the usual story, for a person's
# "stop" over it: so let the other player begin 150 s after GO.
#
# STORY=/path/own.wav plays that sound as it is (24 kHz, 16 bits, mono, 320 s at most): the lamp's own voice, for one.
#
# Takes about 5 minutes. The lamp's voice is off meanwhile. Another player may speak over the story: it is 20 s alone at
# first, and the line GO says when it begins. Only on a test lamp, with nobody else in the room: the raw sound is kept.
# It lands in ~/lamp-voice-data/echo/pairs/LABEL (0700) on this Mac and is removed from the lamp:
#   mic1.pcm, mic2.pcm   16 kHz, 16 bits, mono, before any canceller
#   story.wav            what the speaker was given, 24 kHz
#   times.tsv            what, the lamp's uptime clock, its wall clock
set -euo pipefail
cd "$(dirname "$0")"
LABEL=${1:-}
case "$LABEL" in '' | *[!A-Za-z0-9._-]*) echo "usage: echo-pair.sh LABEL (letters, digits, . _ -)" >&2; exit 2 ;; esac
STORY=${STORY:-story.txt}
[ -f "$STORY" ] || { echo "no $STORY in $PWD" >&2; exit 2; }
OUT=$HOME/lamp-voice-data/echo/pairs/$LABEL
[ ! -e "$OUT" ] || { echo "$OUT is there already" >&2; exit 2; }
lamp() { ../played/lamp_ssh "$@"; }
umask 077
mkdir -p "$OUT"
case "$STORY" in
*.wav)
  python3 - "$STORY" <<'PY'
import sys, wave
w = wave.open(sys.argv[1])
if (w.getframerate(), w.getnchannels(), w.getsampwidth()) != (24000, 1, 2) or w.getnframes() > 320 * 24000:
    sys.exit("the sound must be 24 kHz, mono, 16 bits, 320 s at most")
PY
  cp "$STORY" "$OUT/story.wav"
  ;;
*)
say -v "${VOICE:-Samantha}" -r 110 -f "$STORY" -o "$OUT/raw.wav" --file-format=WAVE --data-format=LEI16@24000
# At -18 dBFS while it speaks, about what a speech service gives, and never over full scale.
python3 - "$OUT/raw.wav" "$OUT/story.wav" <<'PY'
import array, math, sys, wave
w = wave.open(sys.argv[1]); x = array.array("h", w.readframes(w.getnframes())); rate = w.getframerate()
n = rate // 50
p = [sum(s * s for s in x[i:i + n]) / n for i in range(0, len(x) - n, n)]
top = max(p); loud = [v for v in p if v > top / 316]
gain = min(32768 * 10 ** (-18 / 20) / math.sqrt(sum(loud) / len(loud)), 32000 / max(map(abs, x)))
y = array.array("h", (int(s * gain) for s in x))
o = wave.open(sys.argv[2], "wb"); o.setnchannels(1); o.setsampwidth(2); o.setframerate(rate); o.writeframes(y.tobytes()); o.close()
print(f"story: {len(y) / rate:.0f} s, gain {20 * math.log10(gain):.1f} dB")
PY
rm "$OUT/raw.wav"
  ;;
esac
LONG=$(python3 -c 'import sys,wave; w=wave.open(sys.argv[1]); print(w.getnframes()//w.getframerate()+8)' "$OUT/story.wav")
DIR=/run/echo-pair
lamp "sudo -n sh -c 'umask 077; mkdir $DIR && cat > $DIR/story.wav'" < "$OUT/story.wav"
trap 'lamp "sudo -n rm -rf $DIR" </dev/null' EXIT
lamp "sudo -n sh -c 'umask 077; cat > $DIR/on-lamp.sh'" < on-lamp.sh
rc=0
lamp "sudo -n sh $DIR/on-lamp.sh $LONG $DIR" </dev/null | while IFS= read -r line; do
  case "$line" in story"$(printf '\t')"*) echo "GO $line" ;; *) echo "$line" ;; esac
done || rc=1
lamp "sudo -n tar -C $DIR -cf - mic1.pcm mic2.pcm times.tsv" </dev/null | tar -C "$OUT" -xf - || rc=1
ls -l "$OUT"
exit $rc
