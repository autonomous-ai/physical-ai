#!/bin/bash
# Supermemory's server v0.0.9 and its own embedding model, fetched by their sums; the server itself never gets a way out.
#
#   run.sh prepare FOLDER [x64|arm64]    what SM_AT of arms/supermemory.py names: the program and models/, 0.9 GB. The kind of this Mac without one; starts nothing
set -u; H=$(cd "$(dirname "$0")" && pwd)
[ "${1:-}" = prepare ] && [ -n "${2:-}" ] || { sed -n '2,4p' "$0"; exit 1; }
K=${3:-$(uname -m | sed 's/x86_64/x64/')}; P=supermemory-server-darwin-$K; B=models/Xenova/bge-base-en-v1.5
umask 077; mkdir -p "$2/$B/onnx" && cd "$2" || exit 1
[ -s "$P" ] || curl -fsSL --retry 3 -o "$P" "https://github.com/supermemoryai/supermemory/releases/download/server-v0.0.9/$P" || exit 1
for f in config.json tokenizer.json tokenizer_config.json special_tokens_map.json onnx/model_quantized.onnx onnx/model.onnx; do
  [ -s "$B/$f" ] || curl -fsSL --retry 3 -o "$B/$f" "https://huggingface.co/Xenova/bge-base-en-v1.5/resolve/4d6cd88e18e51a5e020c2c305726d76ada9c03cf/$f" || exit 1
done
grep -E "  ($P|models/.*)$" "$H/files.sha256" | shasum -a 256 -c - || exit 1
chmod 700 "$P" && ln -f "$P" supermemory-server && echo prepared
