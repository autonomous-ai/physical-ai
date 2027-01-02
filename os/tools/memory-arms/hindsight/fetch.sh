#!/bin/bash
# Hindsight 1.4.1 without a container, for an Intel Mac: its package by requirements.txt, each file by its checksum, and the two models of its image as ONNX.
#
#   fetch.sh FOLDER     some 440 MB from PyPI and 330 MB from Hugging Face; FOLDER/venv and FOLDER/models come of it. Nothing is built, nothing is run
#
# `--no-deps`, as the list is whole and holds the one package that is older than asked for (SETTINGS.md).
# requirements.txt: MACOSX_DEPLOYMENT_TARGET=15.0 uv pip compile requirements.in --override overrides.in --python-version 3.13 --python-platform x86_64-apple-darwin --only-binary :all: --generate-hashes
set -eu; H=$(cd "$(dirname "$0")" && pwd); [ -n "${1:-}" ] || { sed -n '2,7p' "$0"; exit 1; }
mkdir -p "$1"; F=$(cd "$1" && pwd)
[ -x "$F/venv/bin/python" ] || uv venv -q --python 3.13 "$F/venv"
uv pip install -q --python "$F/venv/bin/python" --only-binary :all: --no-deps --require-hashes -r "$H/requirements.txt"
while IFS=$'\t' read -r repo commit file size sum; do
  to="$F/models/${repo##*/}/$file"; mkdir -p "$(dirname "$to")"
  right() { [ -f "$1" ] && case $sum in git:*) [ "git:$(git hash-object --no-filters "$1")" = "$sum" ];; *) [ "$(shasum -a 256 "$1" | cut -d' ' -f1)" = "$sum" ];; esac; }
  right "$to" && continue
  curl -fsSL --retry 3 -o "$to.part" "https://huggingface.co/$repo/resolve/$commit/$file"
  right "$to.part" || { echo "$repo $file: not the file it should be"; exit 1; }
  mv "$to.part" "$to"
done < "$H/models.tsv"
echo "fetched: HINDSIGHT=$F/venv/bin/hindsight-api HINDSIGHT_MODELS=$F/models"
