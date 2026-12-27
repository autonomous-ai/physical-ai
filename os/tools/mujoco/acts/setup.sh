#!/bin/sh
# One Python and one set of meshes just for the acts preview.
set -eu
cd "$(dirname "$0")"
py=.venv/bin/python
[ -x "$py" ] || uv venv -q -p 3.12 .venv
if "$py" -c 'import platform, sys; sys.exit((sys.platform, platform.machine()) != ("darwin", "x86_64"))'; then
  # MuJoCo 4 has no wheel for Intel macOS. Keep this fallback local to the preview.
  echo "Intel Mac: using MuJoCo 3.3.7 for acts"
  uv pip install -q -p "$py" --only-binary :all: mujoco==3.3.7 numpy pillow trimesh scipy fast-simplification networkx
else
  uv pip install -q -p "$py" -r ../requirements-build.txt
fi

glb=../../../../robots/lamp/hardware/cad/glb/lamp.glb
if [ "$(wc -c < "$glb")" -lt 1000 ]; then
  # A Git LFS pointer. Leave both the checkout and Git's index alone.
  glb=$("$py" model.py "$glb" out)
fi
echo "Building the 3D lamp. This may take a minute."
"$py" ../lamp/build_assets.py --glb "$glb" --out out/lamp
"$py" strip.py peek
