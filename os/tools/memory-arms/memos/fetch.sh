#!/bin/bash
# MemOS 2.0.33 without a container, for an Intel Mac: its package, the two databases of its own docker-compose.yml, and a Java for one of them. Each file by its checksum.
#
#   fetch.sh FOLDER     some 1.4 GB on the disk; FOLDER/venv, neo4j, qdrant and java come of it. Only `jieba`, words and plain Python, is built; nothing is run, nothing is removed
#   ARCH=arm64 fetch.sh FOLDER     the same for a newer Mac, its packages by version alone: to try the arm, not to measure
#
# requirements.txt: MACOSX_DEPLOYMENT_TARGET=15.0 uv pip compile requirements.in --python-version 3.11 --python-platform x86_64-apple-darwin --only-binary :all: --no-binary jieba --generate-hashes
set -eu; H=$(cd "$(dirname "$0")" && pwd); [ -n "${1:-}" ] || { sed -n '2,7p' "$0"; exit 1; }
mkdir -p "$1"; F=$(cd "$1" && pwd)
[ -x "$F/venv/bin/python" ] || uv venv -q --python 3.11 "$F/venv"
if [ "${ARCH:-x86_64}" = arm64 ]; then
  uv pip install -q --python "$F/venv/bin/python" -r "$H/requirements.in"
  Q=aarch64 QS=c8404af1727aab1ccb0a7dd4c644091954d056ec4e4ec898987fc0647f5128c6 J=aarch64 JS=848feb1906c7de79de4f8391636042193fbd46eff86e26299506c4656f62c260
else
  uv pip install -q --python "$F/venv/bin/python" --only-binary :all: --no-binary jieba --require-hashes -r "$H/requirements.txt"
  Q=x86_64 QS=9ddaa9dd670431b15a42f868582fffd1291f3898d28c9c7185c357e62f393e1b J=x64 JS=10cee6ba4cd83fd4613a3f0bb3ef9dddd68c68d5f3ccfcc7e456707c9e1eafe0
fi
get() { # its folder, address, checksum, how many folders to take off
  [ -d "$F/$1" ] && return
  curl -fsSL --retry 3 -o "$F/$1.tgz" "$2"
  [ "$(shasum -a 256 "$F/$1.tgz" | cut -d' ' -f1)" = "$3" ] || { echo "$1: not the file it should be"; exit 1; }
  mkdir -p "$F/$1.new"; tar xzf "$F/$1.tgz" -C "$F/$1.new" --strip-components "$4"; mv "$F/$1.new" "$F/$1"
}
get neo4j https://dist.neo4j.org/neo4j-community-5.26.6-unix.tar.gz b5227fa3cf5c94b7da8186ded58dbd1937cad46bec08c7f862cfc402b03ff42f 1
get qdrant "https://github.com/qdrant/qdrant/releases/download/v1.15.3/qdrant-$Q-apple-darwin.tar.gz" "$QS" 0
get java "https://api.adoptium.net/v3/binary/version/jdk-21.0.13.1%2B2/mac/$J/jre/hotspot/normal/eclipse" "$JS" 1
# its text splitter asks for this one by the name "gpt2" as it starts, and has to find it here
G=607a30d783dfa663caf39e06633721c8d4cfcd7e; T="$F/hf/hub/models--gpt2/snapshots/$G"; mkdir -p "$T" "$F/hf/hub/models--gpt2/refs"; printf %s $G > "$F/hf/hub/models--gpt2/refs/main"
[ -f "$T/tokenizer.json" ] || curl -fsSL --retry 3 -o "$T/tokenizer.json" "https://huggingface.co/openai-community/gpt2/resolve/$G/tokenizer.json"
[ "$(shasum -a 256 "$T/tokenizer.json" | cut -d' ' -f1)" = 8414cab924d8b9b33013f0d221c5862f365ee9be39c5c2bfae8a5a9e970478a6 ] || { echo "gpt2: not the file it should be"; exit 1; }
echo "fetched: MEMOS=$F"
