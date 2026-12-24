# Which servo's move drops the power

For a servo that goes silent and comes back by itself. That is most often a
loose wire or plug, not a worn servo. One servo moves at a time while the
other four hold still, and each loss of the 12 V is written down with its
angle. Made on 24 Dec 2026 on lamp-a024 at the hardware lead's word: "make
movement slow, each servo a time, check when in drop".

## Before

- **A lamp with the v2 arm.** The test reads that from the arm itself (how far
  the head pitch servo can go) and refuses a v1 arm before anything moves.
- The lamp on a flat desk, 40 cm free all around, also behind it: the arm
  reaches 29 cm from the middle of the base. Without a person there it still
  feels its way: at a light touch the base or the wrist stops and from then on
  stays 10 degrees short of that place ("free room"); any other servo ends the
  test. So never run `quick` in a place nobody has seen.
- Lamps that stand side by side: one after the other, never two at once.
- A lamp that stands is folded first.
- Hands off until it says that the arm is folded. It moves by itself.
- The lamp's ID and address on a network this Mac reaches.

## Run it

```sh
bench/wire-test.sh ID IP          # about 10 minutes, 12 with a loose wire
bench/wire-test.sh ID IP quick    # 4 minutes: only the part at the test's speed
```

1. Slow, 9 degrees a second: each servo over its range, 3 times each way.
2. At the arm stress's speed, 53 degrees a second: 8 times each way.
3. Each servo that dropped the power: at 18, 26 and 40 degrees a second, to
   see from which speed on it happens.

At a drop the moving servo stops there. The test measures how long the power
stays away while nothing moves, lifts the limp servos back and goes on. A drop
on a servo's way back to its place counts for it as well. A servo
that only missed some answers but kept its torque is counted apart: HAT v2 lamps
miss 85 to 2,700 answers in 25 minutes with nothing wrong. In the
end, whatever stopped it, the arm and the head are down with torque off. The
lamp's own body, voice, controls and updates are off from the start until the
next boot, so its button does nothing meanwhile. With something under
the arm it stands still instead and is held: it says `NOT folded`. The last line
is the answer:

| It says | It means |
|---|---|
| `GOOD` | no servo lost its power in this test |
| `LOOSE WIRE` | which servos lose it, which servo's move does it, and from which speed on |
| `STOPPED` | it did not finish, and why. That is not a pass |

The logs go to `~/.factory-lamp/records/lamp-ID/wire-test/`, never into this
repository.

## What it showed on lamp-a024

The elbow (3) and the head pitch (5) lost their 12 V together and came back
limp, usually after about a second. Servos 1, 2 and 4 kept it.

| Moving alone, head raised | Degrees a second | Drops |
|---|---|---|
| Wrist roll (4) | 9, 18, 26 | 0 in 9 turns |
| Wrist roll (4) | 40 | 1 in 3 |
| Wrist roll (4) | 53 | 2 in 4 |
| Each of the other four | 9 | 0 in 3 |
| Each of the other four | 53 | 0 in 4 |

- Every drop had the wrist between 30 degrees to one side and its middle, and
  in all but the last it was turning up (13 drops that evening, the longer runs
  included). The last came with the wrist still and the arm at its tall pose.
- **The slow part alone would have missed it.** Moving slowly proves nothing.
- With the head down and the arm limp the same turn dropped nothing in 20.
- The place is a guess until someone has opened it: a wire or plug at the wrist.

This ran step by step with `tools/wire-slow.py`. The one command above does the
same with more turns. It was tested with stand-ins, not yet on a lamp.

## When it says LOOSE WIRE

1. Photograph the plugs of the servos that lost their power and of the servo
   that was moving, and the cable between them. Then reseat them.
2. Run the test again. Only `GOOD` ends it.

## Then the endless run, on a lamp whose wires are good

```sh
bench/servo-bench.sh ID IP mode all 600 40   # all five at once, up to the tall pose
bench/servo-bench.sh ID IP loop              # blocks of 25 minutes until "stop"
bench/servo-bench.sh ID IP watch             # says each change, ends when it ends
```

- Over 600 a loose lamp can tip: clamp the base or put 3 kg on it first.
- A power cut stops all five where they are. The arm goes down only once all
  five have their power again. If one stays without it, the arm stays up and is
  held, and the loop ends.
- The README's "Servo benchmark" has the rest.
