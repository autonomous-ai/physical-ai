# Replaying a protective seat

Run these ignored tests on this count branch from `os/`. Each step reads what the previous one wrote into a fresh temporary directory.

```sh
export SEAT_COUNT="$(mktemp -d)"
cargo test --locked -p pai-body --lib count_virtual_seats -- --ignored --nocapture &&
cargo test --locked -p pai-thought --test senses_told count_virtual_notices -- --ignored --nocapture &&
cargo test --locked -p pai-mind --lib count_virtual_talks -- --ignored --nocapture
```

Each of three recoveries runs ten times. The second overload starts at successive seconds from 80 to 89. The body runs its guard against in-memory motors and a virtual clock. It records the actual `body/now` changes and heartbeats in `body.json`. For heat it either stands on cooling or has automatic recovery disabled and waits for a head-pad hold. For strain it waits for a hold. Every run must return to full height.

The second test feeds these reports to World and polls the thought stream. It checks the joint, cause and recovery, then copies the single talk request into a `MindTalk` alongside the world snapshot in `turn.json`. The final test checks that Mind gives those facts to the wording model once and speaks once to the test stage. It records the model input in `words.json`.

The count uses a scripted model and a test voice. It exercises neither the separate act scheduler nor live audio or physical hardware.
