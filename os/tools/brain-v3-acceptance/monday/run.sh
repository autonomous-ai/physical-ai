#!/bin/bash
# Run from the same source tree used by build.sh. Each attempt has a fresh home.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
bin=${CARGO_TARGET_DIR:?First run build.sh}/debug
[ -x "$bin/measure-monday" ]
git rev-parse HEAD HEAD^{tree}
failed=0
if [ "$#" -eq 0 ]; then
    set -- story soft find um both box knock phone
fi
# Keep at most four lamps active at once, including each one's own model.
for attempt in 1 2 3; do
    echo "attempt=$attempt"
    for ((start=1; start<=$#; start+=4)); do
        pids=()
        for kind in "${@:start:4}"; do
            python3 -B "$here/play.py" "$bin" "$kind" &
            pids+=("$!")
        done
        for pid in "${pids[@]}"; do
            wait "$pid" || failed=1
        done
    done
done
exit "$failed"
