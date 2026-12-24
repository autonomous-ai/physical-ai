# pai-learn: what happened next

Every act the lamp does ends with one `robot/outcome`. `pai-learn` watches what
the person does in the ten seconds after it, and says one note for the act on
`learn/notes`. The stream (`pai-thought`) reads the notes into each moment
(`pai-choice` did until it was retired). This is Brain v3's
"that went wrong" (the anterior cingulate row in [brain-v3.md](brain-v3.md)),
and the [contract](brain-v3-contract.md) fixes the shapes.

It reads `robot/outcome`, for each act as its actor reports it, and
`world/state`'s `happened`, the one list `pai-world` keeps of what just happened:
the lines heard, whether each was for the lamp, and someone leaving. Each entry
counts once, by its number, and those from before `pai-learn` started not at all.
The acts come from their actors and not from that list, which doesn't say when an
act began and leaves out one whose words it has. Of `world/state`'s `signals` it reads
`turn`, the line being said. For the notes,
`pai-learn` takes only the lines said to the lamp, and none of the words the list
carries. Its second job, the list of what it has learned about
the people (below, "The list"), reads the talk from `pai-memory`.

## The notes

| Note | When | `within_ms` |
|---|---|---|
| `cut_in` | The act was cut, and a line said to the lamp began while it ran, or within 1 s of its end (a cut can be told before the line that made it) | from the act's start to the line's start |
| `repeated` | The act failed, or was dropped and a person's line had asked for it (its `cause`), and a line said to the lamp began within 10 s of its end. A dropped act nobody asked for isn't watched: nobody saw it | from the act's end to the line's start |
| `left` | Someone left within 10 s of the act's end | from the act's end to the leaving |
| `went_on` | None of these in the 10 s after `pai-learn` took the outcome. A line that began in time and is still being said, or not judged yet, is waited for | 10000 |
| `corrected`, `thanked` | Not said yet: they need the words, which come with `mind/thread` | |

Each act is noted once, by the first of these to happen. An outcome told again while
its act is watched is the same act. Some acts are not
watched: an act with no `cause` by `pai-body` or `pai-light` (a reflex nobody
asked for). A line counts only once it is known to have been said to the lamp (`called.open`),
and only once, by its id. A line counts for every act it answers.

Bounds: at most 64 acts are watched at once, and past that the oldest goes
unnoted (`let_go` in its report). The last 16 lines are kept, for an outcome
told after the line that cut it.

## Running it

The product unit `pai-learn.service` starts `pai-learn --bus-root /run/pai-bus
--second-config /etc/pai/voice/second.json` as root, with `pai.target`, after
`pai-world`. It runs as root, as `pai-thought` does, to read the voice's
private settings and key for the list's model, with `/etc/pai/voice` read-only
and the network allowed. Without `--second-config` it says the notes alone. It reports on `diagnostics`
once a second as `learn`, with `received`, `unreadable`, `failing`, `noted`,
`watching` and `let_go`, and it says that it stops on purpose on SIGTERM.

The virtual lamp (`pai-sim run`) starts it the same way when `pai-learn` is
beside `pai-sim`, as it starts `pai-world`, `pai-posture`, `pai-gate` and
`pai-attention`, so a `pai-bus record-all` of a scene holds its notes beside
what they came from.
The scene `thought-learned` checks a call that cuts a move (`cut_in`), a move he
stays after (`went_on`), and that the stream is told both.

**On a scene's clock** (`--clock-file FILE --boot-id ID`, the virtual lamp's
`DIR/scene-clock` and `pai-sim-scene`), its notes and reports carry the scene's
time and boot id, and the ten seconds are the scene's. An outcome from a part
still on the host's clock is dated when it is read, with its own `took_ms`.
`pai-sim run` passes both on a scene. A
`world/state` not stamped as the scene's is passed over, and counted as
`other_clock` in the report: its time can't be set against the scene's. A clock
file that can't be read ends the start. These are the rig's flags, and the
product unit passes neither.

## Replaying a recording

```sh
pai-bus record-all desk.jsonl --seconds 600
pai-learn replay desk.jsonl           # one line per note it would say
pai-learn replay desk.jsonl --check   # status 1 if the recording's own learn/notes differ
```

The replay takes `robot/outcome` and `world/state` from the recording, at the time the recorder took
each message (`recv_us`), with no bus and no clock. The test
`crates/learn/tests/replay.rs` runs a desk through it in `record-all`'s own
lines: one act left, one asked again, one cut in on and one let be, plus a
reflex, a line not said to the lamp, and a message that is not its type.

## The list

The second half of learning (the PM's 23:28 point 4 on #12464): what the lamp has learned
about the people it talks with, as a short list of plain sentences. Who the person is, their
things, their days, and what they like and don't like from the lamp. Its whole contract is
"read what's new, write the list", so another engine (Mem0, for one) can take its place.

**On the lamp** (contract 0.100), with `--second-config`, a thread of its own
makes the list. It runs after 60 s with no line heard (any `hearing/line`), at
most once every 5 minutes, and once at the start, so it never holds up a reply:
- **A list for each person** memory has an id for, made from that person's own lines alone, and
  one for the room, from the lines of nobody known and the day's notes. Every one with
  something new is made in the same round, one after another, and one that fails holds up no other.
- **What's new** is the talk `pai-memory` journalled under that person, or the room, after the last
  exchange the last list read (`memory/recall`'s `exchanges_after`, 100 at a
  time, at most 6,400), each line with its time where the lamp stands, and
  for the room, today's page's notes not read yet (`memory/page`'s `today`, `- HH:MM what`
  lines). The first list after a start reads only the newest 200 lines: the
  ones before were read by the lists before it. With nothing new it asks no
  model.
- **A conversation at a time** (a pause of over 5 min ends one; at most 40
  lines), since small pieces are learned better, oldest first, each asked with the list the one
  before made and the notes with the last, so a busy day loses no line.
- **The list as it is** is `memory/page`'s `learned` page (with `who`, that person's), and the new one
  replaces it by `memory/remember`'s `{op: "learned", from, list}` (with `person`, theirs), written after
  each conversation, so one that fails loses none before it
  ([memory.md](memory.md), "The pages").
- **A failure** (memory not answering, no key, the model's refusal, no list in
  its answer or an entry that isn't text) leaves the list as it was and tries
  again 5 minutes later, said once in the journal until it changes. **An empty
  list never replaces one:** one bad answer must not empty it.
- **A conversation the model never answers** is passed over after two rounds
  that got no further, but only once a later one is answered (at most three in a
  round), so while the model is out of reach nothing is lost.
- **A forget** of one thing or everything that removed any talk
  removes every list in `pai-memory` itself, since it can't be told which entry
  came from what was forgotten; one of a person removes theirs and the room's. Each moves
  the lists' one mark on. `pai-learn` takes
  the mark (`{op: "learned", begin: true}`) before it reads the talk and gives it
  back with the list, so memory refuses a list made across a forget
  (`forgotten`). When it finds the mark moved, or memory started again, it reads
  the newest 200 lines of each again as at a start, so the lists come back from what's
  left. Each round that made any is one journal line:
  how many entries, from how many lines and notes, in how many ms; never a
  word.
- **Not yet:** a reader of a person's own list (the mind and the thinking read the room's), the lamp's feeling for each line, and the virtual lamp,
  which passes no settings.

**Off the lamp**, the engine runs once, off the bus:

```sh
pai-learn list --second-config second.json [--model NAME] < new.json > list.json
```

**In (stdin, JSON, at most 4 MiB):**

```json
{"now": "Wed 23 Dec 2026 23:40",
 "list": ["The person is called Sam."],
 "talk": [{"at": "Wed 23 Dec 21:10", "heard": "My dog is called Biscuit", "said": "What a lovely name!", "feeling": "happy"}],
 "notes": [{"at": "Wed 23 Dec 21:30", "text": "Sam leaned back and sighed", "feeling": "caring"}]}
```

Every field may be left out. `list` holds strings. `talk` lines carry `heard` and `said`, and
`notes` carry `text`. `at` and `feeling` are passed on as text when given, and any other field
is dropped. A line or note with no words is dropped. Each side is cut at 1,000 characters,
each kept entry at 200, and only the newest 200 lines and 200 notes are sent.

**Out (stdout, JSON):** `{"list": ["...", ...]}`. It holds at most 40 entries of at most 200
characters each, with empty and repeated entries dropped. When the model's answer holds no
such list, the status is 1, nothing is written, and the old list stands. Status 2 is the usage
line. One line on stderr gives how many entries came back, from which model, and how long it
took, never the words.

**The model** is asked as `pai-mind` asks its own, from the second route's settings file
(`docs/second-voice.md`, "The configuration"). On a lamp that's DeepSeek through the relay,
`deepseek-flash` unless the file's `deepseek_model` names another, with thinking off; a
`deepseek_base_url` in the file takes DeepSeek there instead. With neither, it's the file's
`llm_*` chat. `--model` overrides the name. It's asked at
temperature 0.2 with no tools, and its whole answer is waited for up to 120 s. The
instructions are `crates/learn/src/list-prompt.md`, sent as they are; the input goes as the
user's message, in the shape above.
