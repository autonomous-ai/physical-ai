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

**On a lamp, it says which lines are answered:** the voice follows it (below),
and it holds a step's answer to a line. Its
unit is `deploy/product/pai-call.service`, user `pai`: `pai-choice` takes
`call/verdict` from that unit alone (`CallVerdict::WRITERS`), and lets a
step's `talk` that answers a line go only if this verdict called it (the
PM, #11876, 23 Dec 05:05). Its rules are the voice's base ones, the name, a
tap or the window, which are faster than a thought. **For any other line the
brain decides, not a rule** (the product owner, the PM on #12464, 23 Dec
09:08 and 09:12). Until the detector alone is enough, the voice keeps sending
every line to be transcribed, so "Hey Lamp" in the words still calls a line
the detector missed: the bridge.

| Reads | For |
|---|---|
| `hearing/turn` | a line's start: the first state seen of a line's id, at its `since_us`. A line first seen already ended is not judged. A called line's end starts the call's carry |
| `name/heard` | the lamp's name, from `pai-name`: its score, and when it began (read time less `ago_ms`) |
| `name/near` | a hearing of it under the bar, for a line whose words nearly open with the call |
| `controls/touch` | a tap of the head, or a press of the main button let go under its hold, with when its hand came and when it was let go |
| `voice/state` | whether the lamp speaks, and where its words ended, played to their end or cut, by the time the voice stamps on it: a line begun over its words goes on with them, and a tap while it speaks stops it |
| `body/now`, `body/posture`, `body/lease`, `skills/events` | whether it does what somebody or something set going: a move that plays, standing up or folding, a computer that holds the body and moves it, a skill. A stop is for that too, never for its breath (contract 0.128). The first and the third from `pai-body` alone |
| `lamps/plan` | whether it agreed to do something with other lamps that isn't off or over: a stop is for that before it starts too. From `pai-lamps` alone |
| `voice/line` | which ask a line that is no reply is said for, as it begins: a hello, a remark, a skill's words. `voice/state` never shows these as speech. Never the words |
| `robot/outcome` | that an act of the voice's was cut: it ends the carry of a call by name. And where such a line's words ended, played to their end or cut. Not where an answer's did: this comes seconds after a cut |
| `stop/heard` | a stop or a pause, from the stop model (`word`; without one, a pause, `unsure`). From `pai-stop` alone, which holds its bar |
| `hearing/line` | the final line's words: the backup when no model heard the name, a stop or a pause. Never kept or logged |
| `thought/listening` | whether the brain took a line as said to the lamp (`for_me`). From `pai-thought` alone, no words |

On a verdict of kind `pause`, `pai-voice` cuts the lamp's speech at once and
`pai-mind` holds the answer ([mind.md](mind.md), "A pause holds the answer").

It says `call/verdict` as `{line, called: {open, why}, score, waited_ms,
at_us, kind, settled}`. **Early ones** come from the sound, to act on at once:
the call, a stop or a pause, and the name when it is heard in a line something
else called first. **One `settled: true`** follows for every line (contract
0.114), once its final `hearing/line` is read and its call is known: what the
line was, for good. It repeats what was said before it and cuts nothing: a
stop or a pause always has a verdict of its own first, so who acts on one passes
over a settled one (`pai-gate`, `pai-mind`, the voice's cut); who asks whether a
line was called takes it (`pai-voice`, `pai-act`, `pai-tasks`). A line only the
stream can call gets an early verdict, not called and with no `kind`, once its
words are read, so the voice doesn't hold its turn; a line that asked for a stop or a
pause gets none. It is settled by the
stream's yes or no, or, with neither, 14 s after its end. It also says two facts for the model that
answers the line (contract 0.122): `over`, what the lamp was at as the line was
said (`words`, `move`, both, or absent), and `stop_sound`, that `pai-stop` heard
what may be a stop in it or just before it; and `ended_us`, when the line ended.
The voice hands them to `pai-mind` with the line ([mind.md](mind.md)). The journal
marks it "settled:", and `called` and `not_called` on `diagnostics` count
these, each line once.

**If `pai-call` stops,** the voice asks for no answer until it is back; the button still
stops the lamp. systemd starts it again 5 s after each failure and never gives up.
Each start is a line in its journal ("pai-call: started"), beside systemd's own
"restart counter is at N", so a health read can count them.

## The rules

A line is called, in this order:

1. **`touch`**: a tap let go no more than 8 s before the line began, or
   no more than 3.3 s after it began. A tap whose hand came while the
   lamp spoke, or within 40 ms after it was last seen speaking, stopped it
   and is no call. One read more than 2 s after it was let go is not taken.
2. **`window`**: the line began while the lamp spoke, or within 20 s of
   where its words ended, played to their end or cut: a stop keeps the
   window (the product owner, 27 Nov 2026: "any conversation has a 20s
   window"). The voice cuts its words for a line 1.5 to 8 ms before that line
   begins, so where they ended is taken from `voice/state`, by the voice's own
   clock. Until 25 Dec it was taken from `robot/outcome`, 2 to 7 s late: "go on"
   to a story just cut began "before the words ended", and got no answer. A line
   said for an ask that `voice/state` never shows as speech has its end on
   `robot/outcome` alone, and that one counts. Or it began within 15 s of the end of a line with its name
   in it, whatever called that line, or called by a tap, before the lamp spoke ("Hey Lamp, what's the weather" …
   "in Hanoi"). A stop ends that carry. **Only something said goes on with a
   talk.** The call is made as the sound begins, so the voice loses no time; if
   the line is then over with no word in it, its settled verdict is "not
   called". On 24 Dec at 16:55 at least 26 such sounds were settled as called in
   8 minutes: each asked for an answer, and each answer opened the window again.
3. **`name`**: `pai-name` heard the name at 0.9 or more, begun no earlier
   than 1.5 s before the line and no later than 2.5 s into it ("Hey, …
   Lamp." was heard 1.93 s in on 26 Nov). One name opens one line: one said
   in the line before is that line's, and one begun after a line is over is
   not in it. Or the line's words open with
   "Hey Lamp", "Hi Lamp" or "Hello Lamp" ("lamb" and "lam" count), when
   the detector missed it. **Or both nearly have it:** a hearing of 0.8 or
   more in the same place, and words that open with "hey", "hi" or "hello" and
   then end, or go on with a word begun "la" ("Hey, Lap, what time is it?"). On lamp-dbda on 24 Dec, 4
   of 16 "Hey Lamp"s scored 0.850 to 0.869 and waited 4.7 to 8.7 s, or got no
   answer. "Hey man" and "Hello Max" are no call; "Hey, Lan" said beside the
   lamp is one, if the name scores 0.8. The verdict's `kind` is `start`, and
   so is that of a line called by a tap or the window with the name in it: the
   lamp turns to who said it.

4. **`for_me`**, any other line: the brain says so (`thought/listening`,
   `for_me`): a step's `listening` answer started with `for me:`. `pai-mind`
   starts its answer on the settled verdict. The stream answers for each line once, so its no,
   or its word that no step judged the line, ends the wait. No rule of this program's
   weighs it: the brain has read the words and sees who faces it. **So a
   line it takes wrongly as its own is answered.**

A line with no word in it that none of the first three calls is settled at once
as not called: there is nothing to judge. Its name heard in it, or a tap, still
calls it. A sound that cut the lamp's answer is asked about all the same
(`mind/hear`'s `cut`), for that asks no call, only no stop.

Any other line none of the first three calls waits for the stream's answer. With none,
it is not called 14 s after its end: its words come up to 3 s after its end, and the
step under way ends before the one that answers it begins, each up to 4.9 s on
24 Dec. (It was 8 s: a yes after that came too late, and the lamp said nothing.) What the lamp says, and a tap, that come
while it waits are for the next line, never this one. `score` is the
best hearing of the name in the line's window, at the bar or not, so a near
miss shows: real calls scored 0.56 to 0.93 on the base microphone on
21 Dec, against the 0.9 bar. When a line with such a miss ends, the journal
says what kind of opening its words have ("a greeting and another word"),
never the words.

The numbers of the first three are the voice's own. A turn a paired computer opened, and one the
lamp opened itself, are told by the line's `opened`.

**The voice answers by it, and by nothing else** (contract 0.114; `pai-voice`'s
`settled.rs`). The voice says a line's words first, then the turn waits for the
line's settled verdict. A line called by its name, the window, a touch or a
computer goes to the mind. A stop ends what the lamp was saying or doing; a
stop, a pause and a line not called go no further. A line called `for_me` is
answered by `pai-mind`, which starts on the settled verdict by itself, so once `pai-call` says only the stream can
still call a line (an early verdict, not called, with no `kind`), its turn ends
and leaves the lamp's voice free. A sound with no words that opened no line is
no line, and waits for nothing. While `pai-call` is not running nobody else
judges: the turn waits, and the voice says every line not settled yet again as
soon as a new `pai-call` is on `diagnostics`. A mute or the slide drops them.

A line whose words or verdict come after a newer one has begun is still asked if
it was called, once, in the newer line's turn (`second_provider/overtaken.rs`):
beside it as a line of its own (`mind/hear`'s `earlier`), or alone when that one
isn't called or had none. It is asked while the newer sound is still open, and
said over it once the answer can begin, if that sound has no word of its own so
far. A line in a care turn waits for the newer line's end. A stop, a pause or a
mute lets the older one go.
A sound that cut an answer in its middle, and is itself overtaken before it is
judged, hands the rest on: the newer line asks the mind what is said now. If
the first sound had words after all, the rest is let go. The mind is asked while the
noise is still heard, once speech to text has listened to it and found no word,
and goes on over it.
Words of self-harm are asked whatever their verdict, and the turn that asks them
is a care turn.

The voice also keeps its own stop by words until this one is shown on a lamp.

## Stop and pause

The product owner's design (the PM on #12464, 23 Dec 09:34): each is heard
by a model, with the words as backup, and `pai-call` decides.

- **While the lamp speaks**, and a stop also while it is paused. At any
  other time "stop" and "wait" are ordinary words. **"While it speaks" means the
  line began over its words,** not only that it speaks when the model hears the
  word: the voice cuts its words at the person's first sound, so by the end of
  "stop" it is listening already (the owner's first stop, 23 Dec 11:24).
  A line that is only "stop", begun within 20 s of its last words, counts
  too: it asks nothing (the owner's third).
- **And while it does, without a word, what somebody or something set going**
  (the PM's 15:46 on #12464, 23 Dec; contract 0.128): a move plays (`body/now`),
  it stands up or folds (`body/posture`), a computer that holds the body moves
  it (`body/lease`), a skill runs (`skills/events`), or a plan with other lamps
  is agreed and not off or over (`lamps/plan`). A line during it, or
  begun up to 1 s after, takes a stop or a pause the same way. What the body
  does by itself at rest is none of these: its breath, a small shift, following
  a face. A "stop" said then is ordinary talk. It asks nothing of the voice: it opens no window, and a line
  that only sounded like a stop is judged as any other, so talk beside a
  moving lamp is not answered for it.
- **By the model** (`stop/heard`): said at once, even before the voice is
  sure someone speaks. Its verdict then has no `line`, and the
  line it opened is not called.
- **A hearing that doesn't name its word** (the one-score model can't tell
  "stop" from "wait") is a pause with `unsure` (contract 0.67, the PM's
  rulings at 13:07 and 13:16 on #12464, 23 Dec). The voice goes quiet and
  `pai-gate` holds the motors at once. The line's words then make it a stop,
  or end the doubt with one more verdict: a line that asks more is called, and
  a "wait" gets one with no `kind`, never a second pause. With no words, or one
  written wrong, the pause stands and the motors' hold ends after 3 s, unless
  that word is the lamp's name. "Hey Lamp" itself sets the stop model off (4 of
  8 calls on a test lamp on 24 December), so a stop word heard up
  to 0.5 s before the name's start is the name itself: the pause is taken back
  as soon as the name is heard, before the words. One heard after that start is
  a stop, as in a quick "Hey Lamp, stop". As a line with a stop word heard
  in it ends, the journal says how many words it came with and whether the
  pause stands, never the words.
- **By the words** (`src/asked.rs`): only when the whole line asks nothing
  else. "Lamp, stop." and "that is enough" stop; "wait" and "hold on a
  second" pause; "stop the timer" and "wait, is that it" are requests.
  **Where the model heard a stop too,** a line of up to 4 words that ends in
  one is it, whatever the rest was written as ("Hey land, stop"), but not
  "Hey, don't stop" or, with the name right, "Hey Lamp, bus stop": its words
  don't take the pause back.
  Words come after the line, so they don't stop what the lamp began to say
  since.
  A line that cuts into the lamp's words can come with no turn before its
  words. A stop the model heard up to 3 s before them is that line's, so one
  odd word ("Top.") is never answered.
- **Only `pai-call` turns a pause into a stop,** by the line's words. A stop word
  that asks nothing, the lamp neither speaking, moving nor running a skill, or
  paused already, is said in the journal.
- **The verdict** has the `kind`, and `open: false`: it is acted on, never
  answered. `pai-gate` asks a stop on `act/request`; the pause is the talker's.
- **The newest verdict on a line stands.** A line over the lamp's words is
  called by the window as it begins, then stopped. If its words then ask
  more ("stop, what time is it?"), or the model was wrong, one more verdict
  calls it.
- A line begun within 20 s of a pause goes on with the conversation.
  One whose words are only "wait" again keeps the pause: it gets a verdict of
  kind `pause` of its own, and no answer.

**The lamp's own voice** can set the model off when a story has "stop" or
"wait" in it. Nothing here tells that apart: it is for `pai-stop` to measure.

## How fast

From the line's start to its verdict:

- **A tap or the window**: as soon as the line's first `hearing/turn` is
  read (the voice says it every 100 ms while a line is open), plus at most
  10 ms of rest in the loop.
- **The name**: as soon as `pai-name`'s hearing is read, which comes as the
  name ends, plus at most 10 ms.
- **A near hearing and the words**: with the line's words, which the voice
  waits for before it answers any line, so it costs an answer no time.
- **`for_me`**: as soon as the stream's answer is read, plus at most 10 ms. How
  long that takes is the stream's: its next step may be 5 s away.
- **A stop or a pause**: as soon as `stop/heard` is read, plus at most 10 ms: 11
  to 24 ms from the hearing to the verdict on a Mac. By the words, as
  soon as the final `hearing/line` is.
- **Not called**: as soon as the stream's no is read, plus at most 10 ms; with no
  answer of the stream's, 14 s after its end. Nothing waits on it but a step's talk
  that answers the line, which goes only on a yes. **If the voice is ever to
  hold a line until its verdict, it can wait only on the first three:** the
  brain needs the words.

The voice is to hold a line's sound until its verdict and send what it held
first, so a called line loses no words. None of this is measured on a lamp
yet: the real-person session measures it, with the share of real calls
heard and the false calls over a day.

## The code

- **`src/lib.rs`**: the decider, with no bus in it. `Call` takes `turn()`,
  `heard()`, `stop_heard()`, `words()`, `tapped()`, `said()` and `thought()`, and `take(now_us)` gives the verdicts
  due, in the order the lines began. `src/asked.rs` reads the words. `voice()` is told what
  the voice does. It keeps at most 32 lines, 16 hearings and 8 taps.
- **`src/main.rs`**: the program. It reads the eight topics, feeds the
  decider, says each verdict and logs it, and says how it is on
  `diagnostics` once a second (with `called`, `not_called` and `waiting`).
  It stops on SIGTERM or SIGINT and says so.
- **`src/tests.rs`**: each rule, its edges, the order and the bounds.
  `tests/program.rs` runs the program on a bus, off Linux. All with
  `cargo test --locked -p pai-call` from `os/`. `call/verdict`'s shape is
  held by `pai-msgs`' contract test.

## A typed line

A line typed on the lamp itself comes on `hearing/line` already called, with
its words (`why: "typed"`, final at once, the voice's `typed_line`). It skips
the name: `pai-call` calls it at once, for `typed`, and it opens the
conversation as a call by name does. The voice answers it without waiting
for that verdict.

## Not yet

- No place in the product build: on a lamp it runs as Brain v3's added part
  (the arm's NEW), from its crate's unit. The virtual lamp runs it
  (`pai-sim`), on the scene's clock (`--clock-file`, `--boot-id`).
- The voice doesn't read the verdict. Reading it is the voice's change,
  after that session. Holding a line's sound until it, and sending it to be
  transcribed only then, comes once the detector alone is shown enough.
- `hearing/line`'s `opened` (`computer`, `touch`, `typed`) is read here, and
  calls the line; the voice doesn't send it yet. A computer's line has its
  settled verdict alone.
