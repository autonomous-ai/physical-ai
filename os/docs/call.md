# Was the lamp called? (`pai-call`, `call/verdict`)

Scope: `crates/call`. Brain v3's call, first version: a skeleton
([brain-v3.md](brain-v3.md), the PM's item after the "Hey Lamp" bridge,
21 Dec). Its rules are the contract's, under "When a line is called"
([brain-v3-contract.md](brain-v3-contract.md)).

`pai-call` answers one question for each line a person begins: was it
meant for the lamp? It answers **before the line's words are known**, by
the voice's own rules under the product's simple call. Once the detector
alone is shown to be good enough, the voice sends a line to be transcribed
only when it is called, and a line said near the lamp to someone else never
leaves the lamp. (A line with no name,
no tap and no conversation going on waits for the stream, which has read the words.) Today the voice sends every line to be transcribed and
judges it afterwards, partly on "Hey Lamp" in the words (the PM, 08:10:
cost, privacy and time).

**On a lamp, it holds a step's answer to a line, and nothing else.** Its
unit is `crates/call/pai-call.service`, user `pai`: `pai-choice` takes
`call/verdict` from that unit alone (`CallVerdict::WRITERS`), and lets a
step's `talk` that answers a line go only if this verdict called it (the
PM, #11876, 23 Dec 05:05). Its rules are the voice's base ones, the name, a
tap or the window, which are faster than a thought. **For any other line the
brain decides, not a rule** (the product owner, the PM on #12464, 23 Dec
09:08 and 09:12). The voice doesn't read it: the voice keeps its own check until a real-person session has shown
this one hears the lines it should, because it decides which lines are
heard. Until the detector alone is enough, the voice also keeps sending
every line to be transcribed, so "Hey Lamp" in the words still calls a line
the detector missed: the bridge.

| Reads | For |
|---|---|
| `hearing/turn` | a line's start: the first state seen of a line's id, at its `since_us`. A line first seen already ended is not judged. A called line's end starts the call's carry |
| `name/heard` | the lamp's name, from `pai-name`: its score, and when it began (read time less `ago_ms`) |
| `controls/touch` | a tap of the head, or a press of the main button let go under its hold, with when its hand came and when it was let go |
| `voice/state` | whether the lamp speaks: a line begun over its words goes on with them, and a tap while it speaks stops it |
| `robot/outcome` | where the lamp's words ended: any act of the voice's (an answer, a fixed line, an asked line), played to its end or cut |
| `thought/step` | what the stream took a line for: its `listening` answer, and the line its `talk` answers. From `pai-thought` alone |

It says `call/verdict` once for each line: `{line, called: {open, why},
score, waited_ms, at_us}`.

## The rules

A line is called, in this order:

1. **`touch`**: a tap let go no more than 8 s before the line began, or
   no more than 3.3 s after it began. A tap whose hand came while the
   lamp spoke, or within 40 ms after it was last seen speaking, stopped it
   and is no call. One read more than 2 s after it was let go is not taken.
2. **`window`**: the line began while the lamp spoke, or within 20 s of
   where its words ended, played to their end or cut: a stop keeps the
   window (the product owner, 27 Nov 2026: "any conversation has a 20s
   window"). Or it began within 15 s of the end of a line called by its
   name or a tap, before the lamp spoke ("Hey Lamp, what's the weather" …
   "in Hanoi"). A stop ends that carry.
3. **`name`**: `pai-name` heard the name at 0.9 or more, begun no earlier
   than 1.5 s before the line and no later than 2.5 s into it ("Hey, …
   Lamp." was heard 1.93 s in on 26 Nov).

4. **`for_me`**, any other line: the brain says so in one step. Its
   `listening` answer starts with `for me:` (any case), and its `talk`
   answers this line. `pai-thought` gives a talk that names no line the
   newest one, so the talk alone is not enough. No rule of this program's
   weighs it: the brain has read the words and sees who faces it. **So a
   line it takes wrongly as its own is answered.**

A line none of the first three calls waits for the stream, up to 8 s after
its end, and is then not called. What the lamp says, and a tap, that come
while it waits are for the next line, never this one. `score` is the
best hearing of the name in the line's window, at the bar or not, so a near
miss shows: real calls scored 0.56 to 0.93 on the base microphone on
21 Dec, against the 0.9 bar.

The numbers of the first three are the voice's own. A turn a paired computer opened, and one the
lamp opened itself, have no topic `pai-call` reads yet, so the voice calls
those lines itself.

The voice's check for "Hey Lamp" in the transcribed words stays in the
voice, because it needs the words that this verdict comes before.

## How fast

From the line's start to its verdict:

- **A tap or the window**: as soon as the line's first `hearing/turn` is
  read (the voice says it every 100 ms while a line is open), plus at most
  10 ms of rest in the loop.
- **The name**: as soon as `pai-name`'s hearing is read, which comes as the
  name ends, plus at most 10 ms.
- **`for_me`**: as soon as the stream's step is read, plus at most 10 ms. How
  long that takes is the stream's: its next step may be 5 s away.
- **Not called**: 8 s after its end. Nothing waits on it but a step's talk
  that answers the line, which goes only on a yes. **If the voice is ever to
  hold a line until its verdict, it can wait only on the first three:** the
  brain needs the words.

The voice is to hold a line's sound until its verdict and send what it held
first, so a called line loses no words. None of this is measured on a lamp
yet: the real-person session measures it, with the share of real calls
heard and the false calls over a day.

## The code

- **`src/lib.rs`**: the decider, with no bus in it. `Call` takes `turn()`,
  `heard()`, `tapped()`, `said()` and `thought()`, and `take(now_us)` gives the verdicts
  due, each line's once, in the order the lines began. `voice()` is told what
  the voice does. It keeps at most 32 lines, 16 hearings and 8 taps.
- **`src/main.rs`**: the program. It reads the six topics, feeds the
  decider, says each verdict and logs it, and says how it is on
  `diagnostics` once a second (with `called`, `not_called` and `waiting`).
  It stops on SIGTERM or SIGINT and says so.
- **`src/tests.rs`**: each rule, its edges, the order and the bounds.
  `tests/program.rs` runs the program on a bus, off Linux. All with
  `cargo test --locked -p pai-call` from `os/`. `call/verdict`'s shape is
  held by `pai-msgs`' contract test.

## Not yet

- No place in the product build or on the virtual lamp: on a lamp it runs
  as Brain v3's added part (the arm's NEW), from its crate's unit.
- The voice doesn't read the verdict. Reading it is the voice's change,
  after that session. Holding a line's sound until it, and sending it to be
  transcribed only then, comes once the detector alone is shown enough.
- A computer's turn and the lamp's own turn: no topic carries them yet.
- `pai-attention` doesn't read it: its focus's `called` still comes from
  `hearing/line`.
