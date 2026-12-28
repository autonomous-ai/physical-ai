# Does a new camera number begin a new visit?

Row 4 on [#13080](https://github.com/autonomous-ai/physical-ai/issues/13080#issuecomment-8158650583),
at `c456126940`. A controlled handoff between the actual Eyes tracker and
World. All inputs are invented. These counts do not estimate how often
a seat changes occupants on a real lamp.

## What happened

The same person kept one visit **30/30**. A replacement got a different
visit **26/30**. In each case all eight offsets of the print clock agreed on
the final result. The first matched look gave the replacement the previous
visit in **30/30**. Where corrected, the split came 2.25–4 s after the
first returning box.

| Input after gap | Camera ID changed | By place (`follows`) | By print (`again`) | Different (`unlike`) | Same World face number | Same track | Same visit |
|---|---:|---:|---:|---:|---:|---:|---:|
| No prints at either end | 26 | 4 | 0 | 0 | 8 | 30 | 30 |
| Same person | 26 | 4 | 26 | 0 | 8 | 30 | 30 |
| Same, first returning print wrong | 26 | 4 | 26 | 0 | 8 | 30 | 30 |
| Different person | 26 | 4 | 0 | 26 | 4 | 4 | 4 |

A matched camera ID is evidence about the box. It cannot establish who
is in the chair. A changed ID alone does not demonstrate a restarted visit.

- **Same position, five empty looks.** The next box comes 1.5 s after the
  last. [Ids::of](../../../crates/eyes/src/bus_out.rs) still matches the old
  box. Under one ID with several earlier readings, `Ids::printed` drops each
  contradictory print as a bad read. `Ids::unlike` compares different IDs
  only. No split reaches World, even after four distinct opportunities
  to measure the replacement. The same occurs with zero, one or three
  empty looks. The zero-gap case is an abrupt substitution control.
- **Same position, six empty looks.** At 1.75 s the ID is new. Even without
  `follows`, [World's lost face](../../../crates/world/src/view.rs) can keep
  the single missing track while somebody remains. Matching prints confirm
  the return. Contradictory prints give `unlike`, then `somebody_else`
  separates the visit. The old track and the old face number are distinct.
- **80 px across, five empty looks.** The new box overlaps too little for an
  ID match, yet is close enough for `follows`. This is still provisional.
  The same correction through `unlike` works.

The missing evidence for the four replacements is a change **within** an
unbroken camera track. One bad print also occurs in the control. A new
timeout or treating every changed print as a departure would trade one
error for another. This probe makes no runtime change.

## Reproduce

From this directory with the repository's Rust toolchain and Python 3.
The small standalone crate uses path dependencies and leaves the OS
workspace and lockfile alone. On a fresh checkout, start its ignored local
lockfile from the OS versions.

```sh
test -f Cargo.lock || cp ../../../Cargo.lock Cargo.lock
cargo run --quiet | python3 summarize.py
```

Each desk starts afresh. A 100 × 120 box in a 640 × 480 image is in view
for eight seconds at four looks per second. It disappears for 0, 1, 3, 5,
6, 7, 11, 15, 23 or 43 looks. Another eight seconds follow at the same
place or 80 or 150 px to the right. The presence input stays occupied.
No movement, audio, names, body links, saved identities or camera data are
supplied. Each pair uses the same unit vector, an orthogonal one, one
outlier before agreement, or no readings at all. The fixed print opportunity
uses the production two-second interval, at every possible phase. This is
a controlled schedule, with no detector quality or NPU delays.

`bus_out::message` performs matching with following enabled. As in Eyes,
the face message precedes the print for that look. The probe packages
`was` and `unlike` from the tracker into `FacesAged` and calls
`World::look`, `presence` and `view`. It compares the camera ID, face
number, track and `visit.id` at the first matched look and at the end.
No phase is counted as a separate sitting. See the CSV for individual
results. A blank separation time means the visit never split.

## Did the new measurement reach Eyes?

Run `cargo test` here. The test uses the same four gaps that kept one camera
ID, each of eight sampling phases, with four print opportunities on each
side. It queries the existing private `Ids::print_of` on the two periods
and across both. These boundaries are known to the probe only.

| Synthetic evidence under one ID | Before | After | Both together | Visit |
|---|---|---|---|---|
| A then A | A | A | A | kept |
| A then B four times | A | B | no answer | kept |
| A then one outlier followed by A | A | no answer | no answer | kept |
| No readings | no answer | no answer | no answer | kept |

All 128 trials agree. The four B readings reach the recent observations
in Eyes. They do not enter the old aggregate, and the visit never splits.
A failed combined query alone cannot distinguish a change of occupant from
a poor reading. This checks where information is lost, with no print or
identifier logged and no change to the message contract.
