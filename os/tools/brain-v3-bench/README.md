# The A/B bench

Part of [Brain v3](../../docs/brain-v3.md)'s proof: the third proof, "the A/B bench on the main test lamp". It sets today's build (A) against Brain v3 (B) on a real lamp, with the real voice and lines played aloud. For each line it records:

- the turn's end;
- the first sound;
- whether the answer was played, held or cut;
- whether what was said holds what the line asks for;
- the act the line asks for: a light change, a look, or a reminder that is set, comes due and is said once.

The output is one table, A against B.

    os/tools/lamp-lock.sh lamp-XXXX run <you> <session> "A/B bench" -- \
      python3 -I os/tools/brain-v3-bench/bench.py run --lamp lamp-XXXX --trial /opt/pai-brain-trial \
        --call "Hey <the lamp's name>" --order A,B,A,B --out bench-out
    python3 -I os/tools/brain-v3-bench/bench.py table bench-out
    python3 -I os/tools/brain-v3-bench/bench-test.py

`round --arm A|B --pai-bus PATH` plays one round on whichever arm the lamp is on now, with no switch.

## How a run goes

The bench runs on the Mac beside the lamp, and the lines are played from that Mac's speakers with `say`. Each round goes like this:

1. **The guards.** In the lamp's nap hour no line is played. Before each round the bench reads `voice/mute` and `voice/privacy` on the lamp. A lamp that is muted, or not permitted to listen, voids the round, and the table says why.
2. **The switch.** To go to B, the bench runs the trial's own script, `barm-steps.sh on DIR`, then `barm-steps.sh check`. If the check fails, it runs `back`. To go back to A, it runs `barm-steps.sh back`, and a run that stops partway always ends on A. After a switch the bench waits 90 s before the first line: in the first rounds, the first line after a switch was not taken (#11876).
3. **The recorder.** `pai-bus record-all` runs on the lamp for the round. By default it is the copy in the trial's folder, since the B build carries `pai-bus` as a tool. Its file is under `/var/lib/pai-bench`, which only root can read (0700).
4. **The lines.** Each line in `lines.json` is played. The bench waits until the lamp has spoken and been quiet for 1.5 s. After the reminder line it waits until the reminder is due.
5. **The reading.** `lamp_side.py` runs on the lamp as root and reads the round there:
   - the recording;
   - the voice's and `pai-actions`' journal lines for the round.

   It prints only verdicts, times and counts. When the run ends, the round's recordings are removed from the lamp, unless `--keep` is given.

**Nothing people said leaves the lamp.** What was heard is compared on the lamp with what was played, and only a share comes back (`heard_pct`). What was said is checked on the lamp against the line's `expect`, and only a verdict comes back (`said_ok`) with a count (`said_n`). The test checks that no words are in the output.

## What each line reads, and where

| field | read from |
|---|---|
| `request`, `turn_end_ms` | the voice's "request N heard W words, the last T ms after the line ended": the first such line within 1.5 s before to 8 s after the played line's end |
| `first_sound_ms` | the turn's end plus "first answer audio N ms after the words were heard" |
| `outcome` | "its answer is played", "its answer is held back", "K of its answer's W words were played, … before it was cut", or none of these: `not taken` |
| `said_ok` | `voice/said`, finished: the request's own words, or, when they carry no request (the mind's words), every finished thing said before the next played line. The time must name the hour, by digits or by word; other lines must hold one of `said_any` |
| light | `light/state` changed after the line |
| look | A: the voice called `take_a_look`. B: a `robot/outcome` with `did` and a `what` that names a look. `act_by` says which |
| reminder | set: `pai-actions`' "set_timer/set_reminder: done", or a `robot/outcome` with `did` for one. Due: `schedule/due` within `due_within_s`. Said once: things said holding the reminder's words within 30 s of it coming due |
| `outcomes` | each `robot/outcome` in the line's window, counted by actor, act and how it went (the contract's topic: B's actors write it) |

The voice is the same program in A and B, so its lines read the same way in both. B's acts are read from the contract's `robot/outcome` (`docs/brain-v3-contract.md`).

## What the first rounds taught (#11876)

- **Other lamps in the room answer "Hey Lamp" and cut the test lamp's answers.** Give `--call` with the lamp's own name. A cut still shows as `cut K/W` in the table.
- **The first line after a switch was not taken.** The bench waits after a switch, and a line nobody took shows as `not taken`, not as slow.
- **The lamp keeps no copy of its words.** `voice/said` is an event, so it is read from the round's recording.
- **Times run from the end of the played line** to the lamp's first sound.

## Its test

`bench-test.py` reads a recorded round: `fixtures/round`, a `record-all` file and the journal's JSON rows, in the lamp's own formats. It checks each line's verdict:

- played, and naming the hour;
- words with no request, taken by their window;
- a light change;
- a held answer, with its look done;
- a wrong answer that was cut;
- a reminder set, come due and said once;
- a line nobody took.

It also checks:

- B's acts by `robot/outcome`;
- the table, A against B, with a void round;
- that no words leave the lamp.
