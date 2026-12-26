#!/usr/bin/env bash
# run.sh OUT.jsonl [QUESTIONS.json]: the look-up questions asked of the real mind, search and proxy (README.md).
# PAI_RELAY_KEY: the relay's key, read from the environment alone. PAI_LOOK_RELAY: another address for the proxy's search.
# PAI_LOOK_SETTINGS: other model settings than the product's, with no key in them.
# PAI_LOOK_AREA: the area a person set in the app, as the talk has it ("Thao Dien, Thu Duc").
# PAI_LOOK_BIN: a folder with pai-search, look_count and forwarder already built, in place of building them.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
os="$(cd "$here/../.." && pwd)"
[ $# -ge 1 ] || { echo "usage: PAI_RELAY_KEY=... $0 OUT.jsonl [QUESTIONS.json]" >&2; exit 2; }
[ -n "${PAI_RELAY_KEY:-}" ] || { echo "look-count: PAI_RELAY_KEY is not set" >&2; exit 2; }
out="$(cd "$(dirname "$1")" && pwd)/$(basename "$1")"
questions="${2:-$here/questions.json}"
if nc -z 127.0.0.1 7741 2>/dev/null; then echo "look-count: something already listens on 127.0.0.1:7741, pai-cloud's port" >&2; exit 1; fi
[ -z "${PAI_LOOK_BIN:-}" ] || PAI_LOOK_BIN="$(cd "$PAI_LOOK_BIN" && pwd)"
cd "$os"
if [ -n "${PAI_LOOK_BIN:-}" ]; then
  search="$PAI_LOOK_BIN/pai-search" count="$PAI_LOOK_BIN/look_count" forwarder="$PAI_LOOK_BIN/forwarder"
else
  # As the virtual lamp's own builds: a private service knows its callers by the parts' table.
  cargo build -j "${JOBS:-4}" --release --locked --features pai-bus/sim-paths \
    -p pai-search -p pai-mind -p pai-cloud --bin pai-search --example look_count --example forwarder
  bin="${CARGO_TARGET_DIR:-$os/target}/release"
  search="$bin/pai-search" count="$bin/examples/look_count" forwarder="$bin/examples/forwarder"
fi
work="$(mktemp -d /tmp/look-count.XXXXXX)"
chmod 700 "$work"
pids=()
finish() { for pid in "${pids[@]:-}"; do [ -z "$pid" ] || kill "$pid" 2>/dev/null || true; done; rm -f "$work/key"; rm -rf "$work"; }
trap finish EXIT
trap 'exit 130' INT TERM
mkdir -p -m 700 "$work/bus" "$work/cred"
(umask 077; printf %s "$PAI_RELAY_KEY" > "$work/key")
settings="${PAI_LOOK_SETTINGS:-$os/deploy/product/settings/second.json}"
install -m 600 "$settings" "$work/second.json"
"$forwarder" --state "$work/state" ${PAI_LOOK_RELAY:+--relay-base "$PAI_LOOK_RELAY"} 2> "$out.proxy.log" & pids+=($!)
for _ in $(seq 100); do [ -s "$work/state/search-token" ] && nc -z 127.0.0.1 7741 2>/dev/null && break; sleep 0.1; done
[ -s "$work/state/search-token" ] || { echo "look-count: the proxy did not start:" >&2; cat "$out.proxy.log" >&2; exit 1; }
install -m 600 "$work/state/search-token" "$work/cred/search-token"
unset PAI_RELAY_KEY
CREDENTIALS_DIRECTORY="$work/cred" "$search" --bus-root "$work/bus" 2> "$out.search.log" & search_pid=$!; pids+=("$search_pid")
"$count" --bus-root "$work/bus" --search-pid "$search_pid" --second-config "$work/second.json" --key-file "$work/key" \
  --questions "$questions" --out "$out"
