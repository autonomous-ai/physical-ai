#!/bin/sh
# rooms.sh MODELS_DIR EXAMPLES_DIR: "Stop" over a story through the lamp's own canceller, and pai-stop's model on each output.
# Run in an empty folder on a Mac, about a minute. MODELS_DIR: melspectrogram.onnx, embedding_model.onnx, and stop.onnx as name.onnx.
# EXAMPLES_DIR: target/release/examples after, from os/:
#   cargo build --release --locked -p pai-audio --example cancel -p pai-name --example name_replay
set -e
here=$(cd "$(dirname "$0")" && pwd)
python3 "$here/rooms.py"
"$2/cancel" $(for m in *.mic; do n=${m%.mic}; echo "$m $n.ren $n.out"; done)
for f in *.out *.linear *.mic; do mv "$f" "$f.pcm"; done
ls *.pcm | xargs -P 4 -n 9 "$2/name_replay" "$1" --step-ms 40 --scores > scores.txt
python3 "$here/rooms_score.py"
