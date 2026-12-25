#!/bin/bash
# One command: run.sh <checkout directory | commit on GitHub> [port]
# Builds that head, starts a silent virtual lamp and plays scene.py against it with the released rc14 SDK.
# Needs a head on which a program can call 'dance' (skills/call), cargo, and python3 3.11 or later with pip.
# PRIOR=1: the same person calls once before the stop. CALL_AFTER=1.5: call that many seconds after the stop (else some 17 s).
# Own build folder and clone: CAS_WORK (default ~/.cache/call-after-stop). Takes some 6 min to build, 5 to play.
set -e -o pipefail
[ -n "$1" ] || { sed -n 2,6p "$0"; exit 2; }
here=$(cd "$(dirname "$0")" && pwd); port=${2:-29111}
work=${CAS_WORK:-$HOME/.cache/call-after-stop}; mkdir -p "$work"
umask 022; ulimit -n 65536
if [ -d "$1" ]; then tree=$(cd "$1" && pwd); else
  tree=$work/src
  [ -d "$tree/.git" ] || GIT_LFS_SKIP_SMUDGE=1 git clone -q --no-checkout https://github.com/autonomous-ai/physical-ai "$tree"
  git -C "$tree" config filter.lfs.process ""; git -C "$tree" config filter.lfs.smudge cat; git -C "$tree" config filter.lfs.required false
  git -C "$tree" fetch -q origin "$1" && git -C "$tree" checkout -q -f FETCH_HEAD
fi
echo "head $(git -C "$tree" rev-parse HEAD)"
if ! pkg-config --exists alsa; then
  # no ALSA development package: link the system library through a stub of our own
  mkdir -p "$work/alsa"
  printf 'Name: alsa\nDescription: link stub\nVersion: 1.2.11\nLibs: -lasound\nCflags:\n' > "$work/alsa/alsa.pc"
  ln -sf "$(PATH=$PATH:/sbin:/usr/sbin ldconfig -p | awk '/libasound.so.2 /{print $NF; exit}')" "$work/alsa/libasound.so"
  export LIBRARY_PATH=$work/alsa PKG_CONFIG_PATH=$work/alsa
fi
# a build folder per head: in a shared one cargo takes an older-dated checkout for built and keeps another head's binaries
export CARGO_TARGET_DIR=$work/target-$(git -C "$tree" rev-parse --short=10 HEAD) CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS:-6}
nice -n 10 python3 "$here/build.py" "$tree" > "$work/build.log" 2>&1 || { tail -30 "$work/build.log"; exit 1; }
export BIN=$CARGO_TARGET_DIR/release
# the sums of the programs that answer a call: which head's they are stands beside the result
echo "programs $(cd "$BIN" && sha256sum pai-act pai-attention | awk '{printf "%s=%s ", $2, substr($1,1,16)}')"
[ -d "$work/sdk/pai" ] || python3 -m pip install -q --target "$work/sdk" physical-ai-sdk==0.1.113rc14
mkdir -p -m 700 "$HOME/.lampsim"; run=$(mktemp -d "$HOME/.lampsim/casXXXX"); mkdir -p "$run/h"
HOME=$run/h XDG_RUNTIME_DIR= PATH=$BIN:$PATH PAI_SIM_SPEAKER=silent "$BIN/pai-sim" run "$run" --kit=$port --full --brain --listen 127.0.0.1:$((port+1)) > "$run/sim.log" 2>&1 &
sim=$!; trap 'kill $sim 2>/dev/null; wait $sim 2>/dev/null || true' EXIT; sleep 14
RUNDIR=$run TOOLS=$tree/os/tools/brain-v3-acceptance PYTHONPATH=$work/sdk timeout 600 python3 -s -P -u "$here/scene.py" 127.0.0.1:$port 2>&1 | cut -c1-600
echo "run folder $run"
