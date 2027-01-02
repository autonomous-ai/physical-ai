#!/bin/sh
# Cognee for an Intel Mac with macOS 15 or newer: fetch.sh FOLDER puts its packages (by checksum) and its embedding model there.
# Takes about 2 GB. BENCH_CACHE is FOLDER/models for the arm.
set -eu
here=$(cd "$(dirname "$0")" && pwd); mkdir -p "$1"; to=$(cd "$1" && pwd)
uv venv -q --python 3.12 "$to/venv"
uv pip install -q --python "$to/venv/bin/python" --no-deps --require-hashes -r "$here/requirements.txt"
BENCH_CACHE="$to/models" "$to/venv/bin/python" -I "$here/../arms/cognee_graph.py" --prepare
du -sh "$to"
