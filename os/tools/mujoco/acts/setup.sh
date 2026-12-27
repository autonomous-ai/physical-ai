#!/bin/sh
# Once: the lamp's 3D model and a Python that draws it. Needs uv, curl and python3; about two minutes.
set -eu
cd "$(dirname "$0")"
glb=../../../../robots/lamp/hardware/cad/glb/lamp.glb
if [ "$(wc -c < "$glb")" -lt 1000 ]; then  # a pointer to the repository's large-file store
  oid=$(sed -n 's/^oid sha256://p' "$glb"); size=$(sed -n 's/^size //p' "$glb")
  url=$(curl -fsS -H 'Accept: application/vnd.git-lfs+json' -H 'Content-Type: application/vnd.git-lfs+json' \
    --data "{\"operation\":\"download\",\"transfers\":[\"basic\"],\"objects\":[{\"oid\":\"$oid\",\"size\":$size}]}" \
    https://github.com/autonomous-ai/physical-ai.git/info/lfs/objects/batch |
    python3 -c 'import json,sys; print(json.load(sys.stdin)["objects"][0]["actions"]["download"]["href"])')
  curl -fsS -o lamp.glb.new "$url"
  python3 -c 'import hashlib,sys; sys.exit(hashlib.sha256(open("lamp.glb.new","rb").read()).hexdigest() != sys.argv[1])' "$oid"
  mv lamp.glb.new "$glb"; git update-index --assume-unchanged "$glb"
fi
[ -x .venv/bin/python ] || uv venv -q -p 3.12 .venv
uv pip install -q -p .venv/bin/python -r ../requirements-build.txt
(cd ../lamp && ../acts/.venv/bin/python build_assets.py)
.venv/bin/python strip.py peek
