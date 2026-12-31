#!/bin/bash
# pai.world, a look of about two minutes, READING ONLY.   bash os/tools/pai-world-look/begin.sh HOST [SECONDS, 100]
# On a computer in the robot's own network (HOST = the robot), or on the robot itself (HOST = 127.0.0.1).
# The SDK is the one of the tree this file lies in. Installs nothing, changes no setting. If the robot's bridge isn't on, it says so and ends.
set -u; HERE=$(cd "$(dirname "$0")" && pwd) || exit 2; SDK=$HERE/../../../sdk/python; HOST=${1:?which robot: name or address}; S=${2:-100}
for p in python3.13 python3.12 python3.11 python3.10 python3 python3.14; do
  command -v $p >/dev/null && $p -c 'import sys; sys.exit(sys.version_info < (3, 10))' && { PY=$p; break; }; done
[ -n "${PY:-}" ] || { echo "no Python 3.10 or newer here"; exit 2; }
[ -f "$SDK/src/pai/_world.py" ] || { echo "no pai.world in this tree's SDK"; exit 2; }
T=$(mktemp -d) || exit 2; trap 'rm -rf -- "$T"' EXIT
HOME=$T PAI_HOME=$T/pai XDG_CONFIG_HOME=$T PYTHONDONTWRITEBYTECODE=1 PYTHONPATH=$SDK/src:$SDK/vendor $PY "$HERE/look.py" "$HOST" "$S"
