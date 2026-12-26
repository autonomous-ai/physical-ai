ROW | pai-world | right 45 of 45 | virtual 45, lamp 0 | kinds: air 15/15, right after a forget 15/15, full room 15/15 | build c2dbd01bae

# What the virtual lamp saw

One complete run on Mac 1, build 4 (`c2dbd01bae64119c754750444d89f51e8516ea36`).
The driver times each change until it receives the first matching, valid `world/state`
from `lamp_world` on the private bus. A message stamped before the change cannot count.
The limit is 2,000 ms in real time. No model, device, or runtime edits.

| Change | Right | Median ms | Slowest ms |
| --- | ---: | ---: | ---: |
| Air | 15/15 | 53.378 | 55.652 |
| Forget | 15/15 | 1.075 | 4.064 |
| Full room | 15/15 | 255.447 | 270.750 |

- Air timing starts before launching `pai-sim air`. Both ppm and feel must match,
  including both sides of 800, 1,200 and 2,000 ppm, clearing the reading and returning.
- Forgets start with a visible completed line, a reply, and partial speech on a live
  turn. The driver sends typed events on the simulator bus. Timing starts at
  `memory/forgot` for everyone or one person, or `memory/forgot_one` for a fact,
  five each. The exact `forgot_us` stamp must arrive, both completed lines and
  partial words must disappear while the turn is fresh, and fresh speech must
  then appear without restoring old words. This measures the world's response
  to memory's notification. Storage deletion is outside this test.
- The driver first verifies one, two, or three people, then times `pai-sim people`
  from launch for four through eight. It checks the total, faces turned toward
  the lamp, all face ids, four distinct nearby tracks, and no invented recognition.

The first trial had 30 matches and 15 setup misses. A separate diagnostic reproduced
the setup miss. I had sent partial words without their matching `hearing/turn`.
The filter in `os/crates/world/src/signals.rs` requires the turn. None of those
attempts reached the forget notification. I corrected the driver and ran the full
set again. The table and raw rows below cover that single corrected run.
The simulator was stopped by SIGTERM after the driver exited successfully.
The simulator reports exit 1 on this signal and pai-world logged a deliberate stop.

## Reproduce from this branch

From `os/`, use a fresh private directory with a short path. Use an unused
loopback port. Wait for the simulator's startup line before running the example.

```sh
unset XDG_RUNTIME_DIR
export CARGO_TARGET_DIR="$PWD/target"
cargo build --locked --features pai-bus/sim-paths,pai-sim/sim-paths \
  -p pai-sim -p pai-bus -p pai-world -p pai-body -p pai-control -p pai-light \
  -p pai-memory -p pai-gate -p pai-actions -p pai-skills -p pai-act -p pai-attention \
  -p pai-expression -p pai-posture -p pai-mind -p pai-thought -p pai-schedule
cargo build --locked -p pai-world --example world_plays --features pai-bus/sim-paths
desk=$(mktemp -d "$HOME/.wXXXXXXXX")
target/debug/pai-sim run "$desk" --bin-dir "$PWD/target/debug" --listen 127.0.0.1:17731 &
lamp=$!
# Once pai-sim says it is up
target/debug/examples/world_plays "$desk"
kill -TERM "$lamp"
wait "$lamp"
```

## Received times

```csv
kind,play,case,elapsed_us
air,1,co2_ppm=420-Fresh,47889
air,2,co2_ppm=799-Fresh,52547
air,3,co2_ppm=800-Fine,50268
air,4,co2_ppm=1199-Fine,54204
air,5,co2_ppm=1200-Stuffy,54488
air,6,co2_ppm=1999-Stuffy,53344
air,7,co2_ppm=2000-VeryStuffy,53378
air,8,co2_ppm=3100-VeryStuffy,54224
air,9,co2_ppm=760-Fresh,54033
air,10,temperature=22-Unknown,55070
air,11,co2_ppm=1350-Stuffy,50426
air,12,co2_ppm=900-Fine,53865
air,13,co2_ppm=2400-VeryStuffy,50021
air,14,co2_ppm=1010-Fine,44887
air,15,co2_ppm=510-Fresh,55652
forget,1,all,1764
forget,2,person,781
forget,3,one,1858
forget,4,all,680
forget,5,person,930
forget,6,one,2442
forget,7,all,878
forget,8,person,1703
forget,9,one,1031
forget,10,all,1075
forget,11,person,734
forget,12,one,1175
forget,13,all,3273
forget,14,person,961
forget,15,one,4064
room,1,1-to-4,88761
room,2,1-to-5,249899
room,3,1-to-6,256957
room,4,1-to-7,255753
room,5,1-to-8,251091
room,6,2-to-4,263917
room,7,2-to-5,251333
room,8,2-to-6,254253
room,9,2-to-7,242708
room,10,2-to-8,260839
room,11,3-to-4,265406
room,12,3-to-5,255447
room,13,3-to-6,265078
room,14,3-to-7,254487
room,15,3-to-8,270750
```
