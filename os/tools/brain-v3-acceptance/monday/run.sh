#!/bin/bash
# Run from the same source tree used by build.sh. Each attempt has a fresh home.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
bin=${CARGO_TARGET_DIR:?First run build.sh}/debug
[ -x "$bin/measure-monday" ]
git rev-parse HEAD HEAD^{tree}
failed=0
for attempt in 1 2 3; do
    echo "attempt=$attempt"
    pids=()
    for kind in story soft find um; do
        python3 "$here/play.py" "$bin" "$kind" &
        pids+=("$!")
    done
    for pid in "${pids[@]}"; do
        wait "$pid" || failed=1
    done
done
exit "$failed"
