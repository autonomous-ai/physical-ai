# Count sitting restarts

Run on the machine holding the record. With a prebuilt executable, Python 3
and the two scripts are enough. Use the same executable for both commands.

```sh
python3 -IB test_replay.py --binary "$BINARY" --sha256 "$SUM"
python3 -IB replay.py --binary "$BINARY" --sha256 "$SUM" --day 2026-12-28 --from 09:55 --to 18:20 "$RECORD"
```

To build from source, run from this directory in a full checkout with Cargo. The first build seeds an ignored
Cargo.lock from the OS lockfile. It compiles the checkout's pai-seen library.

```sh
python3 -IB test_replay.py
python3 -IB replay.py --day 2026-12-28 --from 09:55 --to 18:20 "$RECORD"
```

Pass one or more files in recording order. Both plain and gzip JSON lines work
with either bus format (`t/at/b` or `header/payload_b64`). Times are UTC+7,
start inclusive and end exclusive. Run each day separately. Only counts leave
the reader. Every envelope is parsed before the topic filter, including
escaped topic names. A truncated line, malformed input on a selected topic,
missing required topic or no openings fails the run and withholds the totals.
Use the result only when the command exits with status 0.
Out-of-order messages apply at the latest time reached and are counted.

## Read the numbers

Use **fresh / openings**. The bar is at most 1 in 10 at each of four offsets
of the same 100 ms loop. Report the four rows separately. They replay the
same visits, so adding them would count the same evidence four times.

An opening is the first open desk step after the sitting was held with nobody
in view. Waiting for the world to identify the face still counts as held.

* **same** kept the previous sitting. **saved_other** recovered another sitting
  already set aside. **fresh** started a new one. These sum to openings.
* **later_back** counts fresh openings that recovered the previous sitting
  before another gap, hard end or unknown gate. They stay in fresh.
* The last three columns partition fresh. They count the first direct
  `again` or `unlike` link between the passing face IDs on either side,
  from reopening until the returning face disappears. Unresolved includes
  missing IDs and indirect matches. These are the eyes' readings, not labels.
* Expirations, stand-ups or forgets during a gap, unknown returns and an
  unfinished gap at the end stay outside the denominator.

## What is replayed

The counter passes the latest tracked faces, presence and world numbers
through Readings, the desk gate and Seat. It includes stood-up and forget
events. Each new Sitting gets its birth tick as a unique tag. A restored
Sitting keeps its original tag. This measures sitting continuity only.
It does not reconstruct elapsed drink times, posture holds, process restarts
or bus delivery delays. It cannot establish who physically sat there.

The fixture feeds 40 openings in each format. Expect 10 same, 19 saved,
11 fresh and 10 later returns at every offset. One expiration and two
hard ends are excluded.

## Does the first opening predict the desk clocks?

Run `cargo test -- --nocapture` here after the build. This test replays 24
synthetic sequences at four loop offsets. A second Seat takes the same
readings with an arrival at zero and a drink at 590 s. The camera goes
empty at 599 s, reopens at 600 s and the clocks are read at 606 s.
The four delayed cases each run with delays of 0.25, 0.5, 1, 2 and 4 s.
The direct clock values below are seconds since break, drink and meal.

| World reports on return | First open step | Clocks at 606 s | Drink mark |
|---|---|---|---|
| Same, immediately or after a hold | same | 606, 16, 606 | kept |
| Different with unlike, immediately or after a hold | fresh | 6, 6, 6 | gone |
| Same, then corrected to different with unlike | same | 6, 6, 6 | gone |
| Different number, then recognised as original | fresh and later_back | 606, 16, 606 | kept |
| Different number without comparison | fresh | 606, 606, 606 | gone |
| Original returns after a third face had the desk | saved_other | 606, 16, 606 | kept |

The opening fraction measures new Sitting objects at first release.
It cannot by itself measure whose drink was retained or how often desk
time actually went back to zero. A late correction can also clear a
sitting first counted as same. The bar and executable output stay unchanged.
