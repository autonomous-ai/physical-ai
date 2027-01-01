#!/bin/bash
# A released SDK against first/brain-v3's virtual lamp, one command: what works, what is silent, what breaks.
# usage: run.sh [COMMIT|latest] [SDK_VERSION]
#   BIN=folder   the lamp's programs, already built or unpacked, in place of the kept build of COMMIT
#   SDK=folder   an unpacked SDK (pai/ and websockets/ in it), in place of SDK_VERSION from PyPI
#   OUT=folder   where the results go; WORK=folder (short, your own) the virtual environment and the lamp's files
# The programs are GitHub's own build of that commit (the scenes' workflow keeps it one day); nothing is built here.
# It runs the programs of COMMIT on your machine, as you: only a commit you trust. No real lamp is met. It stops only what it started.
set -u; here=$(cd "$(dirname "$0")" && pwd); repo=$(git -C "$here" rev-parse --show-toplevel) || exit 2
slug=autonomous-ai/physical-ai; sdk=${2:-0.1.113rc15}; sha=${1:-latest}
work=${WORK:-$HOME/.sdk-on-v3}; mkdir -p -m 700 "$work"; exec 9>"$work/one-lamp.lock"; flock -w "${LAMP_WAIT:-900}" 9 || { echo "another one of these runs here"; exit 8; }
[ "$sha" = latest ] && sha=$(git -C "$repo" ls-remote origin refs/heads/first/brain-v3 | cut -f1); s=${sha:0:10}
out=${OUT:-$work/results/$s-$(date +%d%H%M)}; mkdir -p "$out"; bin=${BIN:-$work/bin/$s}
if [ ! -x "$bin/pai-sim" ]; then
  id=$(gh run list -R $slug -c "$sha" -w "lampOS brain v3 scenes" --json databaseId -q '.[0].databaseId'); [ -n "$id" ] || { echo "no run of the scenes for $s"; exit 3; }
  mkdir -p "$bin" && gh run download "$id" -R $slug -n brain-v3-virtual-lamp -D "$bin" && tar -xzf "$bin/virtual-lamp.tgz" -C "$bin" && rm "$bin/virtual-lamp.tgz" || { echo "no build is kept for $s"; exit 3; }
fi
if [ -n "${SDK:-}" ]; then
  sdk="from a folder"; py=$work/py-folder; [ -x "$py/bin/python" ] || python3 -m venv --without-pip "$py" || exit 4
  printf '#!/bin/sh\nexec "%s" -m pai "$@"\n' "$py/bin/python" > "$py/bin/pai"; chmod +x "$py/bin/pai"
else
  py=$work/py-$sdk; [ -x "$py/bin/pai" ] || { python3 -m venv "$py" && "$py/bin/pip" install -q "physical-ai-sdk==$sdk"; } || exit 4
fi
# The lamp and the programs get a home of their own, and nothing of your environment (no key that lies in it).
lamp=$work/l$$; mkdir -m 700 "$lamp" || exit 5
home=$work/home; mkdir -p -m 700 "$home"
read -r kit door < <(python3 -I -c 'import socket
a = [socket.socket() for _ in "ab"]
[x.bind(("127.0.0.1", 0)) for x in a]; print(*[x.getsockname()[1] for x in a])')
umask 022
env -i HOME="$home" PATH="$bin:/usr/bin:/bin" LANG=C.UTF-8 "$bin/pai-sim" run "$lamp" --kit=$kit --full --brain --listen 127.0.0.1:$door > "$out/sim.log" 2>&1 & P=$!
trap 'kill $P 2>/dev/null; wait $P 2>/dev/null' EXIT
node=$(command -v node) && node=:$(dirname "$node")
clean() { env -i HOME="$home" PAI_HOME="$home/pai" LANG=C.UTF-8 PATH="$py/bin:/usr/bin:/bin$node" ${SDK:+PYTHONPATH="$SDK"} ROBOT=127.0.0.1:$kit DIR="$lamp" BIN="$bin" "$@"; }
up=; for _ in $(seq 60); do kill -0 $P 2>/dev/null || { echo "the lamp ended:"; tail -5 "$out/sim.log"; exit 5; }; clean pai topic ls > "$out/topics.txt" 2>&1 && { up=1; break; }; sleep 1; done
[ -n "$up" ] || { echo "the lamp didn't answer in a minute:"; tail -3 "$out/topics.txt"; exit 5; }
echo "commit $s, SDK $sdk" | tee "$out/what.txt"; sleep 8
clean timeout 600 python -u "$here/cases.py" 2> "$out/cases.err" | tee "$out/cases.jsonl"
clean timeout 900 "$here/examples.sh" "$repo" "$out" 2>&1 | tee "$out/examples.txt"
echo "results: $out"
