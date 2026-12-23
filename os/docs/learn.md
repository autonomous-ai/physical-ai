# pai-learn: what happened next

Every act the lamp does ends with one `robot/outcome`. `pai-learn` watches what
the person does in the ten seconds after it, and says one note for the act on
`learn/notes`. The stream (`pai-thought`) reads the notes into each moment
(`pai-choice` did until it was retired). This is Brain v3's
"that went wrong" (the anterior cingulate row in [brain-v3.md](brain-v3.md)),
and the [contract](brain-v3-contract.md) fixes the shapes.

It reads `robot/outcome`, `hearing/line` and `world/events`. `pai-learn` reads
only the lines said to the lamp, and never the words `hearing/line` carries.

## The notes

| Note | When | `within_ms` |
|---|---|---|
| `cut_in` | The act was cut, and a line said to the lamp began while it ran, or within 1 s of its end (a cut can be told before the line that made it) | from the act's start to the line's start |
| `repeated` | The act was dropped or failed, and a line said to the lamp began within 10 s of its end | from the act's end to the line's start |
| `left` | `world/events` said `left` within 10 s of the act's end | from the act's end to the leaving |
| `went_on` | None of these in the 10 s after `pai-learn` took the outcome | 10000 |
| `corrected`, `thanked` | Not said yet: they need the words, which come with `mind/thread` | |

Each act is noted once, by the first of these to happen. An outcome told again while
its act is watched is the same act. Some acts are not
watched: an act with no `cause` by `pai-body` or `pai-light` (a reflex nobody
asked for). A line counts only when `called.open` is true (said to the lamp),
and only once, by its id. A line counts for every act it answers.

Bounds: at most 64 acts are watched at once, and past that the oldest goes
unnoted (`let_go` in its report). The last 16 lines are kept, for an outcome
told after the line that cut it.

## Running it

The product unit `pai-learn.service` starts `pai-learn --bus-root /run/pai-bus`
as `pai`, with `pai.target`, after `pai-world`. It reports on `diagnostics`
once a second as `learn`, with `received`, `unreadable`, `failing`, `noted`,
`watching` and `let_go`, and it says that it stops on purpose on SIGTERM.

The virtual lamp (`pai-sim run`) starts it the same way when `pai-learn` is
beside `pai-sim`, as it starts `pai-world`, `pai-posture`, `pai-gate` and
`pai-attention`, so a `pai-bus record-all` of a scene holds its notes beside
what they came from.

**On a scene's clock** (`--clock-file FILE --boot-id ID`, the virtual lamp's
`DIR/scene-clock` and `pai-sim-scene`), its notes and reports carry the scene's
time and boot id, and the ten seconds are the scene's. An outcome from a part
still on the host's clock is dated when it is read, with its own `took_ms`. A
line or a world event not stamped as the scene's is passed over, and counted as
`other_clock` in the report: its time can't be set against the scene's. A clock
file that can't be read ends the start. These are the rig's flags, and the
product unit passes neither.

## Replaying a recording

```sh
pai-bus record-all desk.jsonl --seconds 600
pai-learn replay desk.jsonl           # one line per note it would say
pai-learn replay desk.jsonl --check   # status 1 if the recording's own learn/notes differ
```

The replay takes the recording's three topics at the time the recorder took
each message (`recv_us`), with no bus and no clock. The test
`crates/learn/tests/replay.rs` runs a desk through it in `record-all`'s own
lines: one act left, one asked again, one cut in on and one let be, plus a
reflex, a line not said to the lamp, and a message that is not its type.
