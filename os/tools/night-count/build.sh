#!/bin/bash
set -eu
cd "$(dirname "$0")/../.."
: "${CARGO_TARGET_DIR:?use a private target}"
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0
cargo +1.96.0 build --locked --offline -j 3 --features pai-bus/sim-paths,pai-sim/sim-paths -p pai-sim -p pai-body -p pai-control -p pai-skills -p lamp-bridge -p pai-schedule -p pai-expression -p pai-controls -p pai-world -p pai-posture -p pai-gate -p pai-light -p pai-attention -p pai-mind -p pai-memory -p pai-setup -p pai-bus -p pai-update -p pai-thought -p pai-act
bin="$CARGO_TARGET_DIR/debug"
if [ ! -d "$bin/builtin-skills" ]; then
  "$bin/lamp-update" product-skills --skills "$PWD/../skills" --out "$bin/builtin-skills"
fi
rustc +1.96.0 --edition=2024 -O -L "dependency=$bin/deps" --extern "pai_bus=$bin/libpai_bus.rlib" tools/night-count/watch.rs -o "$bin/night-watch"
