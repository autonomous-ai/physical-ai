#!/bin/bash
set -eu
here=$(cd "$(dirname "$0")" && pwd)
cd "${CARGO_TARGET_DIR:?}/debug/deps"
rustc --edition 2024 "$here/people.rs" -L dependency=. \
 --extern pai_eyes="$(ls libpai_eyes-*.rlib)" --extern pai_msgs="$(ls libpai_msgs-*.rlib)" \
 --extern pai_bus="$(ls libpai_bus-*.rlib)" --extern serde_json="$(ls libserde_json-*.rlib)" -o ../hour-people
