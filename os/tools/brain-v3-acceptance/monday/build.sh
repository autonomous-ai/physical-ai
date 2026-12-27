#!/bin/bash
# From the tree being tested. Use a clean, dedicated target for each build.
set -eu
: "${CARGO_TARGET_DIR:?Choose a dedicated absolute target directory}"
case $CARGO_TARGET_DIR in /*) ;; *) exit 2 ;; esac
here=$(cd "$(dirname "$0")" && pwd)
export CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0
git rev-parse HEAD HEAD^{tree}
(
    cd os
    cargo build --locked --features pai-bus/sim-paths -p pai-sim -p pai-body -p pai-control -p pai-skills -p pai-gate -p pai-expression \
        -p pai-world -p pai-posture -p pai-light -p pai-attention -p pai-mind -p pai-thought -p pai-act \
        -p pai-memory -p pai-schedule -p pai-controls -p pai-bus -p lamp-bridge -p pai-update
    out=$CARGO_TARGET_DIR/debug
    cd "$out/deps"
    # Refuse a stale mix of crates built with different options.
    lib() {
        if [ "$#" != 1 ] || [ ! -f "$1" ]; then echo "Need a dedicated target directory" >&2; exit 1; fi
        echo "$1"
    }
    rustc --edition 2024 "$here/trace.rs" -L dependency=. \
        --extern pai_sim="$(lib libpai_sim-*.rlib)" --extern pai_eyes="$(lib libpai_eyes-*.rlib)" \
        --extern jpeg_encoder="$(lib libjpeg_encoder-*.rlib)" \
        --extern pai_msgs="$(lib libpai_msgs-*.rlib)" --extern pai_bus="$(lib libpai_bus-*.rlib)" \
        --extern serde_json="$(lib libserde_json-*.rlib)" -o "$out/measure-monday"
)
