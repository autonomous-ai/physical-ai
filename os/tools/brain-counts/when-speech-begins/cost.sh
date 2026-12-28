#!/bin/sh
# cost.sh FOLDER [SILERO.onnx] : what the ear's speech detectors cost where this runs. FOLDER holds `lines_of` (pai-hear) and `silero_bench`
# (pai-eyes), both examples, and gets two files of its own. Ten minutes of noise go through the older detector alone, then through both.
# What it costs doesn't go by what is heard. It reads no microphone and tells no program anything.
set -eu
at=$1
model=${2:-/opt/pai/eyes/models/silero_vad_16k_op15.onnx}
[ -f "$at/noise.raw" ] || head -c 19200000 /dev/urandom > "$at/noise.raw"
[ -f "$at/own.tsv" ] || yes no | head -30000 > "$at/own.tsv"
for way in older both; do
    [ $way = older ] && set -- "$at/noise.raw" "$at/own.tsv" || set -- "$at/noise.raw" "$at/own.tsv" "$model"
    for round in 1 2 3; do
        from=$(date +%s%N)
        "$at/lines_of" "$@" > /dev/null
        to=$(date +%s%N)
        echo "$way: $(((to - from) / 1000000)) ms for 600 s of sound, $(((to - from) / 18750000)) us for each 32 ms"
    done
done
"$at/silero_bench" "$model" 60
