#!/bin/bash
# Today's two programs' own listeners over 5 minutes of made noise, one core: CPU time a second of sound, and peak memory.
set -e
python3 - <<'PY'
import random, struct, wave
random.seed(29)
for name, s in (("/tmp/short.wav", 2), ("/tmp/long.wav", 302)):
    with wave.open(name, "wb") as w:
        w.setparams((1, 2, 16000, 0, "NONE", ""))
        for _ in range(s):
            w.writeframes(struct.pack("<16000h", *(int(random.gauss(0, 1000)) for _ in range(16000))))
PY
mkdir -p /tmp/m && cp /tmp/melspectrogram.onnx /tmp/embedding_model.onnx models/name/name.onnx /tmp/m/
(cd os && cargo build --release --locked -p pai-name --example name_replay && cargo build --release --locked -p pai-stop --example room)
x=os/target/release/examples
for k in 1 2 3; do
  for f in short long; do
    /usr/bin/time -f "name $f %U %S %M" taskset -c 1 $x/name_replay /tmp/m --step-ms 10 /tmp/$f.wav > /dev/null
    /usr/bin/time -f "stop $f %U %S %M" taskset -c 1 $x/room /tmp/m /tmp/$f.wav > /dev/null
  done
done 2> /tmp/times.txt
grep -E "^(name|stop) " /tmp/times.txt
awk '/^(name|stop) (short|long) /{c[$1" "$2]+=$3+$4; if ($5>m[$1]) m[$1]=$5} END {for (p in m) printf "TODAY %s: %.1f ms of one core per second of sound, %.0f MB at most\n", p, (c[p" long"]-c[p" short"])/3/300*1000, m[p]/1024}' /tmp/times.txt
