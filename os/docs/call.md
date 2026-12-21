# Was the lamp called? (`pai-call`, `call/verdict`)

Scope: `crates/call`. Brain v3's call, first version: a skeleton
([brain-v3.md](brain-v3.md), the PM's item after the "Hey Lamp" bridge,
21 Dec). Its rules are the contract's, under "When a line is called"
([brain-v3-contract.md](brain-v3-contract.md)).

`pai-call` answers one question for each line a person begins: was it
meant for the lamp? It answers **before the line's words are known**, so
the voice can send a line to be transcribed only once it is called. A line
said near the lamp to someone else then never leaves the lamp. Today the
voice sends every line to be transcribed and judges it afterwards, partly
on "Hey Lamp" in the words (the PM, 08:10: cost, privacy and time).

**It decides nothing on a lamp yet.** No unit starts it and no reader acts
on it. The voice keeps its own check until a real-person session has shown
this one hears the lines it should, because it decides which lines are
heard.

| Reads | For |
|---|---|
| `hearing/turn` | a line's start: the first state seen of a line's id, at its `since_us`. A line first seen already ended is not judged |
| `name/heard` | the lamp's name, from `pai-name`: its score, and when it began (read time less `ago_ms`) |
| `controls/touch` | a tap on the head (`source: head`, `gesture: tap`, touch on), at read time |
| `robot/outcome` | how the lamp's own words ended: the voice's `say` or `say.<skill>`, `did` or `cut` |

It says `call/verdict` once for each line: `{line, called: {open, why},
score, waited_ms, at_us}`.

## The rules

A line is called, in this order:

1. **`touch`**: a tap on the head let go no more than 8 s before the line
   began, or while the line is still being judged.
2. **`window`**: the line began within 20 s of the lamp's words played to
   their end, with none of them cut since (the first line after a stop is no
   follow-on). Or it began within 15 s of a line called by its name or a tap
   ("Hey Lamp, what's the weather" … "in Hanoi").
3. **`name`**: `pai-name` heard the name at 0.9 or more, begun no earlier
   than 1.5 s before the line and no later than 2 s into it.

Otherwise it is not called, 2 s after its start. `score` is the best
hearing of the name in the line's window, at the bar or not, so a near miss
shows: real calls scored 0.56 to 0.93 on the base microphone on 21 Dec,
against the 0.9 bar.

The numbers are today's voice's own (`attention::TAPPED_BEFORE_US`,
`follows_on::WITHIN_US`, `CALL_CARRIES_FOR`, `second_look::LEAST_SCORE`,
`attention::NAME_BEFORE_US`). The 2 s wait is new, and it is a first value,
to set from the base microphone's recordings.

The voice's check for "Hey Lamp" in the transcribed words is the bridge
until the detector alone is good enough, and it stays in the voice, because
it needs the words that this verdict comes before.

## How fast

From the line's start to its verdict:

- **A tap or the window**: as soon as the line's first `hearing/turn` is
  read (the voice says it every 100 ms while a line is open), plus at most
  10 ms of rest in the loop.
- **The name**: as soon as `pai-name`'s hearing is read, which comes as the
  name ends, plus at most 10 ms.
- **Not called**: 2 s. Nothing is sent to be transcribed, so this costs no
  answer any time.

The voice is to hold a line's sound until its verdict and send what it held
first, so a called line loses no words. None of this is measured on a lamp
yet: the real-person session measures it, with the share of real calls
heard and the false calls over a day.

## The code

- **`src/lib.rs`**: the decider, with no bus in it. `Call` takes `turn()`,
  `heard()`, `tapped()` and `said()`, and `take(now_us)` gives the verdicts
  due, each line's once, in the order the lines began. It keeps at most 32
  lines, 16 hearings and 8 taps.
- **`src/main.rs`**: the program. It reads the four topics, feeds the
  decider, says each verdict and logs it, and says how it is on
  `diagnostics` once a second (with `called`, `not_called` and `waiting`).
  It stops on SIGTERM or SIGINT and says so.
- **`src/tests.rs`**: each rule, its edges, the order and the bounds.
  `cargo test --locked -p pai-call` from `os/`. `call/verdict`'s shape is
  held by `pai-msgs`' contract test.

## Not yet

- No unit, no package and no place on the virtual lamp: it ships only after
  a real-person session.
- The voice doesn't read the verdict: holding a line's sound until it, and
  sending it to be transcribed only then, is the voice's change, after that
  session.
- `pai-attention` doesn't read it: its focus's `called` still comes from
  `hearing/line`.
