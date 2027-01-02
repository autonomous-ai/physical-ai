# Was the lamp called? (`call/verdict`)

**It runs inside `pai-mind`,** on a thread of its own (the PM's 21:26 on 24 Dec 2026, #12831). Until
then it was a program of its own, `pai-call`. That name stays on its journal lines (`pai-call: …`, in
`pai-mind`'s journal) and `call` on `diagnostics`, and this page uses it for the judge. The name,
a tap and a stop need no model: a lamp with no key still hears those three, and answers no other line.

Scope: `crates/mind/src/call.rs`, `crates/mind/src/call/`. Brain v3's call, first version: a skeleton
([brain-v3.md](brain-v3.md), the PM's item after the "Hey Lamp" bridge,
21 Dec). Its rules are the contract's, under "When a line is called"
([brain-v3-contract.md](brain-v3-contract.md)).

`pai-call` answers one question for each line a person begins: was it meant for the lamp? The name and
a tap answer it at once, **before the line's words are known**. For any other line a model is asked,
once its words are in. (The product owner, 24 Dec, #12831: the model decides, in place of the 20 s
after the lamp's words, the 15 s after a call and the 14 s wait for the stream.) The voice sends every line to
be transcribed, so those words are there to ask about.

**While the lamp waits for an answer,** a second question goes out beside that one, to the stream's model: does this line answer what the
lamp asked ([mind.md](mind.md#was-it-said-to-me))? It waits from a question of its own, said to the end, until somebody says something or it speaks again; no time
ends it. A yes calls the line. What the first question takes for the lamp's isn't held up by the second.

**On a lamp, it says which lines are answered:** the voice follows it (below),
and it holds a step's answer to a line. Its
unit is `deploy/product/pai-mind.service`, user `pai`: `pai-act` takes
`call/verdict` from that unit alone (`CallVerdict::WRITERS`), and lets a
step's `talk` that answers a line go only if this verdict called it (the
PM, #11876, 23 Dec 05:05). Its rules are the voice's base ones, the name and a
tap, which are faster than a question. **For any other line the
brain decides, not a rule** (the product owner, the PM on #12464, 23 Dec
09:08 and 09:12). Until the detector alone is enough, the voice keeps sending
every line to be transcribed, so "Hey Lamp" in the words still calls a line
the detector missed: the bridge.

| Reads | For |
|---|---|
| `hearing/turn` | a line's start: the first state seen of a line's id, at its `since_us`. A line first seen already ended is not judged. A called line's end starts the call's carry |
| `name/heard` | the lamp's name, from `pai-name`: its score, and when it began (read time less `ago_ms`) |
| `name/near` | a hearing of it under the bar, for a line whose words nearly open with the call |
| `robot/online` | whether the internet can be reached: a line begun while it says no is called by a hearing of 0.8 |
| `controls/touch` | a tap of the head, or a press of the main button let go under its hold, with when its hand came and when it was let go |
| `act/request` | the stops `pai-gate` asks, and for which hand (`said_us`): that one calls nothing |
| `voice/state` | whether the lamp speaks or holds the rest back (`holds`, contract 0.455), and where its words ended, played to their end or cut, by the time the voice stamps on it: a line begun over its words goes on with them, and a press of the main button while it speaks stops it. It holds for 3 s (`VoiceState::LASTS`): a voice that is gone or hangs in the middle of its words speaks no more, and a press calls the lamp again |
| `body/now`, `body/lease`, `act/now`, `skills/events` | whether it does what somebody or something set going: a move that plays, standing up or folding, a computer that holds the body and moves it (`signals.now.arm`; where nobody says whether it moves, it does), an act somebody asked for or a program began (also one of light alone), a skill. A stop is for that too, never for its breath (contract 0.128). The first two from `pai-body` alone, the third from `pai-act` alone |
| `stop/heard` | a stop or a pause, from the stop model (`word`; without one, whichever the words tell), and what it was said over (`over`: words, a move, both or nothing). From `pai-stop` alone, which holds its bar and says it at once: `pai-gate` holds the motors by it, without this judge |
| `hearing/heard` | up to when `pai-hear` has decided what is in a line and what in none, and the open one: whose a stop word was, or nobody's. And of which line the last message is still to come: one that it has told whole, and whose end isn't here at two looks in a row, was lost on the way. It is taken as one that nobody could read, so it is settled as any other, and nothing waits for it for ever |
| `hearing/word` | what stands in the sound a stop word was heard in (contract 0.356): the model says what the word was, and no line is waited for. Over the lamp's own voice it is asked what they wanted, by their words alone, and whether it was that voice, with what the ears noticed (`stop_word.md`, `own_word.md`). That they wanted nothing settles it at once, for the arm stands still meanwhile; everything else needs both |
| `voice/saying`, `speaker/played` | which of its own words sounded while a line, or such a word, was heard: told right beside it. And what it had said before the line that isn't in `world/state` yet, as an answer comes there only once it is over: told last of what was said before |
| `gate/hold` | the word the lamp is held for (`word_us`): one never read here is a stop |
| `hearing/line` | the final line's words: the backup when no model heard the name, a stop or a pause. An open line's settled words so far: whether they open with the name (contract 0.350), and what is asked at a pause. Never kept or logged |
| `world/state` | the room and what was said before, for the question about a line nothing called |

**The hearing and the voice come out of `world/state`** (`call/hears.rs`, contract [0.604](contract/0.604.md)): `hearing/line`, `hearing/turn`, `hearing/heard` and `voice/state`, each step once, by its number in `signals.steps`. `hearing/word`, `act/now`, `body/now`, `body/lease` and `robot/online` come the same way out of `signals.now`, by when they were said. Their own topics are read beside it, as neither a stop nor a request may hang on `pai-world` alone: what one of them told and the world didn't within 150 ms (1.5 s for how far the hearing has listened) is taken from there, with a line in the journal, and all of it at once while the world has told no step for 3 s, as when it begins again. Whichever way it came, it is taken once. A finished line that came so is handed to the talk before its verdict (`Senses::heard_beside_the_world`): that is the one way back for both.

On a verdict of kind `pause`, `pai-speak` cuts the lamp's speech at once and
`pai-mind` holds the answer ([mind.md](mind.md), "A pause holds the answer").

It says `call/verdict` as `{line, called: {open, why}, score, waited_ms,
at_us, kind, settled}`. **Early ones** come from the sound, to act on at once:
the call, a stop or a pause, and the name when it is heard in a line something
else called first. The name in an open line's first words is one too (contract 0.350): `pai-hear`
reads the line better meanwhile, and the lamp looks up while they still speak. If the words then in, at a pause or at the end, don't bear
the call out, the line is judged like any that nothing called. Of a line begun while the lamp slept, one more says `name_read` (contract
[0.562](contract/0.562.md)): the name stands written in its words so far, and `pai-gate` wakes the lamp by it. Whether it stands there as a call the ears
know best, where they can tell (`greeted` on `name/heard`, [0.570](contract/0.570.md)). **One `settled: true`** follows for every line (contract
0.114), once its final `hearing/line` is read and its call is known: what the
line was, for good. It repeats what was said before it and cuts nothing: a
stop or a pause always has a verdict of its own first, so who acts on one passes
over a settled one (`pai-gate`, `pai-mind`, the voice's cut); who asks whether a
line was called takes it (`pai-hear`, `pai-act`, `pai-tasks`). A line the model
is asked about gets an early verdict, not called and with no `kind`, once its
words are read, so the voice doesn't hold its turn; a line that asked for a stop or a
pause gets none. It is settled by the model's answer (one for somebody else as soon as anybody speaks, or is asked about once more: rule 3), or at once when it can't be asked. It also says two facts for the model that
answers the line (contract 0.122): `over`, what the lamp was at as the line was
said (`words`, `move`, both, or absent), and `stop_sound`, that `pai-stop` heard
what may be a stop in it or just before it; and `ended_us`, when the line ended.
The voice hands them to `pai-mind` with the line ([mind.md](mind.md)). The journal
marks it "settled:", and `called` and `not_called` on `diagnostics` count
these, each line once.

**If `pai-mind` stops,** nobody judges: the voice asks for no answer until it is back; the button still
stops the lamp. When the judge ends, the program does, and systemd starts it again 5 s after each failure and never gives up.
Each start is a line in its journal ("pai-call: started"), beside systemd's own
"restart counter is at N", so a health read can count them.

## The rules

A line is called, in this order:

1. **`touch`**: a tap let go no more than 8 s before the line began, or
   no more than 3.3 s after it began. A tap that stopped the lamp is
   no call: one of the head that `pai-gate` asked a stop for, and a press of
   the main button begun while the lamp spoke. A hand on its last syllable,
   which the gate reads once the words are over, stops nothing and calls. One
   read more than 2 s after it was let go is not taken.
2. **`name`**: `pai-name` heard the name at 0.9 or more during the line
   or up to 1.5 s before it. **Offline** (`robot/online` false as the line began) 0.8 is enough, at once: no words will
   come to settle the sound, and the lamp would look up only at the line's end, or never (E25 on Kai, 30 Dec: 0.817 and
   0.851 waited 4.5 and 10.1 s). Not over the lamp's own words, and not asleep: there the bar stays 0.9. A caller can enter a radio's line at any time.
   When hearing separates the two, the sound belongs to the line that
   contains it, even if the earlier line was reported over much later.
   **The sound is the first sign, and the words say what it was.** At the sound the lamp looks up, at once. The line is a call if its name is
   written in one of its readings: "Lamp, wake up", "What's the weather, hey Lamp?". With words and no name it is a line like any other: whom
   it's for is asked, at a pause already. Where the judge has it for somebody else there, the call is taken back at once, by an early verdict that
   isn't open, and the lamp listens to them no longer. A mention
   such as "I bought a new lamp" is asked about as well. With
   no word in it the look was all, once the better reader has none either: until then nothing is settled. The piece up to the name, read by itself
   (contract 0.547), is one of its readings also there. Where nobody could read it, the sound still calls. There also the
   one that was surely the name only just behind the last sound of the line, as in a bare "Hey Lamp.": with the network gone whoever called had heard nothing (29 December). Until 29 December a sure sound called by itself: among
   people that was about seven answers an hour into their own talk, and the name was written in 1 of 15 such lines, against 210 of 214
   calls (hear-m2, #13080). Or the line's words open with
   "Hey Lamp", "Hi Lamp" or "Hello Lamp" ("lamb" and "lam" count), when
   the detector missed it. **Or both nearly have it:** a hearing of 0.8 or
   more in the same place, and words that open with "hey", "hi" or "hello" and
   go on with a word begun "la" ("Hey, Lap, what time is it?"). On lamp-dbda on 24 Dec, 4
   of 16 "Hey Lamp"s scored 0.850 to 0.869 and waited 4.7 to 8.7 s, or got no
   answer. A greeting with nothing behind it is asked about like any line: until
   30 December it called too, and that won none of 542 played calls and took "Hello?" from
   people (hear-m2, #13196). The same as with "Hey, Lap" where "Hey Lamp" itself is
   written behind other words: a reader makes one of a beep in front, "Yes. Hey Lamp, who am I?" (29 Dec). "Hey man" and "Hello Max" are no call; "Hey, Lan" said beside the
   lamp is one, if the name scores 0.8. The verdict's `kind` is `start`, and
   so is that of a line called by a tap with the name in it: the
   lamp turns to who said it.
   **Asleep** ([0.543](contract/0.543.md)) the ears tell only a line in which the name is written, there or in the piece up to it. One that had
   words and is told without them is no call, however sure the sound, and no model is asked. No word at all behind a sure sound is "Lamp?".

3. **`for_me`**, any other line: a model is asked, once, when the line's words are in, or at the pause
   that had the same words ("At a pause", below) ([mind.md](mind.md),
   "Was it said to me?"). It is told the words, who is in view, which voice said each line (by the face seen saying it, else by the voice's number, 0.215), how the one who spoke stood to the lamp and what was
   said before, with the lamp's own words, so "And tomorrow?" after an answer is known for what it is, and what the lamp itself was saying as the line was heard (contract 0.356). How long ago the lamp
   spoke calls nothing by itself. No rule of this program's weighs the answer. **So a line it takes
   wrongly as the lamp's is answered.** `pai-mind` starts its answer on the settled verdict.

**Who says hello first and then calls** ("Hi. Hey Lamp, what time is it?") opens with the call. Only the written name does that: "Hello? Hello?" on the phone, and "Hi. Hey Max", are a greeting and another word.

**Behind a greeting and another word** ("Hey, mom, what time is it?") a second question goes out beside that one: is this
word the lamp's name, written down wrong? Its yes counts only where the line is for the lamp, and calls nothing by itself. A line
for anybody else doesn't wait for it. Asked behind the first instead, it held a clear call for 1.5 s more on the test lamp on
28 December, 1.2 s after its words the lamp already knew that it was meant. It's asked only where the ear for
the name heard something like it in this line, or the name called it already: people who greet each other are no question for the model.

**What it says settles the line at once.** Until 28 December a line for somebody else waited 3.4 s, and was asked about once more if
nobody had answered it. In the lists played since the evening of the 27th that won 1 of 11 lines meant for the lamp and spoilt 86 of 265
others, all of them lines taken for a person's; those taken for a phone, a radio, a pet or each other's it never won (hear-m2, #13038).
Most of what people say in a room gets no answer, so silence says nothing about whom somebody meant.

**No answer is not a no.** With no key, no network, an error or a word it wasn't offered, nobody knows
whom the line was said to: it isn't called, and the journal says so ("no answer", or "nobody could be asked"). The
question's own time limit is the model client's; other lines are judged meanwhile.

A line with no word in it is settled at once as not called: there is nothing to ask about. A tap still calls it, and
its name does where nobody could read the line, or asleep. A sound that cut the lamp's answer is asked about all the same
(the mind starts on its verdict), for that asks no call, only no stop. A tap that comes while a line waits for its
answer is for the next line, never this one. `score` is the
strongest hearing of the name in the line. When the judge is asked, it sees
the score even for a strong detection of a line with "lamp" in it (without, it isn't told of a sure sound: told so, it took 3 of 7 lines of others' talk, else none), and where the sound began in milliseconds
relative to the start of the line. Real calls scored 0.56 to 0.93 on the base microphone on
21 Dec, against the 0.9 bar. When a line with such a miss ends, the journal
says what kind of opening its words have ("a greeting and another word"),
never the words.

The numbers of the first two are the voice's own. A turn a paired computer opened, and one the
lamp opened itself, are told by the line's `opened`.

**Following a verdict in Software V3.** [`pai-hear`](programs/pai-hear.md) publishes
`hearing/line` without waiting for a verdict. [`pai-mind`](programs/pai-mind.md) matches the
line to its decision by ID. The two messages can arrive in either order.
When a reply is called for, [`pai-speak`](programs/pai-speak.md) accepts the words
on `speak/say`. [`pai-gate`](programs/pai-gate.md) handles a stop.
The earlier handoff is recorded in [contract 0.114](contract/0.114.md).

## Stop and pause

The product owner's design (the PM on #12464, 23 Dec 09:34): each is heard
by a model, with the words as backup, and `pai-call` decides.

- **While the lamp speaks**. At any
  other time "stop" and "wait" are ordinary words. **"While it speaks" means the
  line began over its words,** not only that it speaks when the model hears the
  word: the voice cuts its words at the person's first sound, so by the end of
  "stop" it is listening already (the owner's first stop, 23 Dec 11:24).
  A line that is only "stop", begun within 20 s of its last words, counts
  too: it asks nothing (the owner's third).
- **And while it does, without a word, what somebody or something set going**
  (the PM's 15:46 on #12464, 23 Dec; contract 0.128): a move plays (`body/now`),
  it stands up or folds (`body/now`'s `stand_motion`), a computer that holds the body moves
  it (`body/lease`), a skill runs (`skills/events`), or an act that a person
  asked for, the talker marked in its words or a program began has its turn
  (`act/now`), also one of light alone, which turns no joint. Not the lamp's
  own idea. A look somebody asked for is none: it may be
  held long after it got there. A line during it, or
  begun up to 1 s after, takes a stop or a pause the same way. What the body
  does by itself at rest is none of these: its breath, a small shift, following
  a face. A "stop" said then is ordinary talk. It asks nothing of the voice: it opens no window, and a line
  that only sounded like a stop is judged as any other, so talk beside a
  moving lamp is not answered for it.
- **By the model** (`stop/heard`): said at once, even before the voice is
  sure someone speaks. Its verdict then has no `line`, and the
  line it opened is not called.
- **A hearing that doesn't name its word** (the one-score model can't tell
  "stop" from "wait") is not judged here before its words are read (contract
  [0.308](contract/0.308.md)): `pai-gate` holds the lamp's moves at once, by `stop/heard`
  itself. Its words go on until it is known to be a stop ([0.403](contract/0.403.md)). The line's words then say it once: a
  stop, a pause for a "wait", or a line like any other. Such a verdict has `stop_sound`.
  The hold ends once the word is known, which this judge says on `stop/settled` (contract
  [0.338](contract/0.338.md)), however long that takes. A sound that was the name, in a line that is settled, is known: what is
  still asked about it holds nothing, and a stop in that answer counts all the same. A line that goes on, beside a radio,
  needn't be over for it: at its next pause the model is asked whom the words so far were said to, told of the sound, and what it
  says of the word counts there and then. Where `hearing/heard` says that no line has it, nobody spoke, and
  it is known at once. A word nobody can judge any more (`pai-hear` is gone, or the gate holds for one that was never read
  here) is a stop, said with no line. With no word in the sound it was none (a click). Where nobody could read it in no line, or the model
  gave no answer, it is a stop over a move while the lamp says nothing, and none over its words ([0.403](contract/0.403.md)), but where a line was open in its sound whose own words nobody knows either (unread, or not told yet) and its name wasn't heard in it, it is a stop over its words too ([0.561](contract/0.561.md)): offline, whoever said "stop" over the trouble line was not heard (Kai, 29 Dec).
  **Where the words name neither** ("So." for a "Stop!" over a light show, the test lamp, 26 Dec),
  they are something else, or they are written wrong. Neither the sound nor the words can tell: the
  name said by itself scores as high as a stop does. So the model that is asked whom the line was said
  to is told what the sound was like, and may answer `stop` or `wait` too, or `own` for the lamp's own voice
  ([mind.md](mind.md#was-it-said-to-me)). The hold goes on until it has answered. With no answer it is a stop: a pause is only ever a "wait" that somebody said. Of a line that
  didn't sound like a stop, `stop` is no answer.
  "Hey Lamp" itself sets the stop model off (4 of
  8 calls on a test lamp on 24 December), so a stop word heard up
  to 0.5 s before the name's start is the name itself, whatever the first quick reading of its sound says: it is said to be none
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
  **"Stop that" is a stop too, and may mean the work in hand:** "that" right behind a stop word points at a thing
  (`points_at_a_thing`). While work somebody asked for is there, said over a move or to a still lamp, the talk hears it as a line for
  the lamp as well (`aloud.rs`, `asks_more`) and is told that it was a stop, and that what the lamp was doing has ended by it, so its `stop_agent_task` can stop that work (the Alex
  lamp, 1 Jan 2027, #13440: the work went on). Over the lamp's own words it is a stop alone: those they wanted no more of.
  So it is with no work there.
  "Stop it" and "stop" are a stop alone always.
  Words come after the line, so they don't stop what the lamp began to say
  since. A stop the model heard in the line was asked before that began, so the words that
  tell it end a remark begun meanwhile too (the test lamp, 26 Dec). Its verdict says when the line
  ended, and what answers a later line goes on.
  A line that cuts into the lamp's words can come with no turn before its
  words. A stop the model heard up to 3 s before them is that line's, so the model that is
  asked about one odd word ("Top.") is told of it.
- **Only `pai-call` turns a pause into a stop,** by the line's words or the model's. A stop word
  that asks nothing, the lamp neither speaking, moving nor running a skill, is said in the journal.
- **The verdict** has the `kind`, and `open: false`: it is acted on, never
  answered. `pai-gate` asks a stop on `act/request`, and a "wait" as well ([0.346](contract/0.346.md)).
- **The newest verdict on a line stands.** A line over the lamp's words is
  stopped as its word is heard. If its words then ask
  more ("stop, what time is it?"), or the model was wrong, it is
  judged as any other line.
- **Nothing here remembers that the lamp was told to wait** (0.308): a "wait" ends what runs, and `pai-gate`
  says on `gate/hold` that it was said, until somebody speaks to the lamp (0.346). Whom a "wait"
  or a "go on" was for with the lamp quiet, the model says, as of any line.

**The lamp's own voice** can set the model off when a story has "stop" or
"wait" in it. Nothing here tells that apart: it is for `pai-stop` to measure.

**Its own voice read as somebody's words.** Where the lamp was speaking, it is asked beside whom the line was for whether the words
are its own, come back. That holds from the line's start to its *end*, and not only to the last sound of whoever spoke: the words
are read from all of it. A noise had opened a line, the answer "One oh four at night" began behind that, was read as "104.", and
the lamp broke it off and said it once more (29 December). The judge itself isn't told of a voice that came behind their last sound.
Where words of the line had been read before the lamp said anything in it, they are somebody's, and that isn't asked: "Good night." is
theirs also when the lamp says it back before the line is over.
What it was saying is told from where the line's words were read (`read_from_us`, [0.623](contract/0.623.md)): beside its own voice that can be 3 s before the line began. Whether they answer the lamp, or spoke over it, goes by when they began.

## How fast

From the line's start to its verdict:

- **A tap**: as soon as the line's first `hearing/turn` is
  read (the voice says it every 100 ms while a line is open), plus at most
  10 ms of rest in the loop.
- **The name**: as soon as `pai-name`'s hearing is read, which comes as the
  name ends, plus at most 10 ms.
- **A near hearing and the words**: with the line's words, which the voice
  waits for before it answers any line, so it costs an answer no time.
- **`for_me`**: the words, then the model's one word, plus at most 10 ms. Each answer's time is
  in the journal ("asked, 310 ms"). A word its question allows is the answer as soon as it is written. Until 29 Dec the end
  of the answer's stream was waited for too: 78 ms in the middle at a pause, of 450 lines for the lamp (28 Dec).
- **A stop or a pause whose word is named**: as soon as `stop/heard` is read, plus at most 10 ms: 11
  to 24 ms from the hearing to the verdict on a Mac. By the words, as
  soon as the final `hearing/line` is.
- **Not called**: as `for_me`, or at once when nobody can be asked. **If the voice is ever to
  hold a line until its verdict, it can wait only on the name and a tap:** the
  model needs the words.

The voice is to hold a line's sound until its verdict and send what it held
first, so a called line loses no words. None of this is measured on a lamp
yet: the real-person session measures it, with the share of real calls
heard and the false calls over a day.

## The code

- **`call.rs`**: the decider, with no bus in it. `Call` takes `turn()`,
  `heard()`, `stop_heard()`, `words()`, `tapped()`, `said()` and `answered()`; `take(now_us)` gives the verdicts
  due, in the order the lines began, and `to_ask()` the lines to ask about. `call/asked.rs` reads the words. `voice()` is told what
  the voice does. It keeps at most 32 lines, 16 hearings and 8 taps.
- **`call/run.rs`**: its thread. It reads the topics above, feeds the
  decider, asks the model on the program's runtime (`for_me.rs`), says each verdict and logs it, and says how it is on
  `diagnostics` once a second (with `called`, `not_called` and `waiting`).
  It stops on SIGTERM or SIGINT and says so.
- **`src/tests.rs`**: each rule, its edges, the order and the bounds.
  `tests/program.rs` runs the program on a bus, off Linux. All with
  `cargo test --locked -p pai-mind call` from `os/`. `call/verdict`'s shape is
  held by `pai-msgs`' contract test.

## At a pause

The voice says the words so far of a line still open when whoever began it pauses (`hearing/line`'s
`until_us`). The judge then asks two short questions: whom did they say it to (`for_me.md`; not of a line its name or a hand
has called, nor of a stop: words that are "stop" or "wait" and nothing else, over what the lamp says or does, are told as that
at the pause, as at the line's end), and have they finished (`at_a_pause.md`). In a line that is called, and while a talk with the lamp is open, both go out
at once. In any other the second waits for the first, and is asked only of words for the lamp: 84 of 100 such questions were of what people said
to each other, where the answer changes nothing (29 Dec, #13122). That goes by each pause anew, so a call behind other words is asked
both at once from there on. Where nobody can say whom it was for, it is asked all the same, and nobody waits for it. A line in which its name was heard, and stands in no reading, goes the slower way too. Whether they have finished
goes to the voice on `call/pause`: the line ends there, or stays open. Until that is there, or the words turn out to be somebody else's, `call/pause` says
`asked`, at once and each half second, and the line waits for it. Of words said to nobody here "no" isn't said: how it sounded decides. In a talk with the lamp that is open without this line too (`turn.talk_without_it`, contract 0.560) half a sentence said "to a person" is held all the same:
the judge gave away the first half of a second question in 7 of 13 that were cut in the middle (29 Dec, #13165), so the whole of it is what counts. To nobody, by a radio or on the phone holds nothing, nor does anything with no talk open. It says "another" where a radio, or
somebody who talks to others, has spoken on after whoever called: the voice is told "no" with `others_follow`, and has the
caller's words cut out ([pai-hear.md](pai-hear.md), contract 0.450). That is said only of a line which is the lamp's, called or by its words
at that pause; where this is known only after it, it is said then. From then on it is asked whether they had finished by
their own words alone, those of the pause before the others, and told how long they themselves have been silent; the others' half a sentence is no
longer judged, and nobody is told that the model had said "middle" of it. Asked about all of it, a model said "no" 23 times while somebody waited 19.7 s
(29 Dec, 18:00:53). A "done" goes to the voice as a "yes" for that pause, also one that was said before the others were known. People
who talk pause sooner than a model answers, so in a line that calls the lamp what was asked of a pause is still heard once they have spoken on, and counts for
that pause alone: said of it, "another" is true of all that came behind it too, and the pause before it is asked about, back to the last one that is known to be
the caller's. Known once, it stays so for the line. Where nobody can say whether they had finished, the voice is told so of the pause it is in, and the sound
decides. Where the caller never paused before the others, all the words are judged as before. The first time it is asked of a pause, it is told how they
sounded as they stopped, by their voice alone (`sound.finished`, contract 0.546): "Is it all right to freeze" reads like a
sentence and doesn't sound like one. Where the ear couldn't say that by then, nobody waits for it. The journal says of an answer that the last words are another's, and that they had been done at a pause before, with fewer words. After a "no" it is asked
again while they stay quiet, and told how often it has waited and how long that has been. Where its answer had been that others spoke on, it is told that, and not that it had said "middle". That is told of the words it was said of: read better meanwhile, with others for the same sound, they get the first question. A sound without a word is no
answer to that: at the pause after it the silence still counts from their last word, and it is told how long ago the sound was. From then on two
questions are asked at once. One is the first one afresh, told how long the silence is now (or, where something sounded without a word, how long ago their last word and that sound were) and how they sounded, and nothing of what was answered before:
told that it had said "middle", the model repeated itself for 39 of 40 whole lines and didn't look at the words (29 Dec). A "done" to it ends the line.
The other has a third answer beside "done" and "go on waiting" (`at_a_longer_pause.md`): it is time to say something. The question says what a good listener knows: words that mean something as they stand are whole,
and whoever looks for a word mostly finds it when they are left alone. That ends the line as
"done" does, and the talk answers the words there are ("Who wrote what?"), so nobody who trails off, or whose last word
speech to text lost, stands before a silent lamp. With `--judge talk` both questions go to the talk's model, the
first in its own words (`at_a_pause_yours.md`): with the room's earlier lines before it the other one took whole questions for the
middle of a sentence, and went on saying so, and the line stayed open for up to half a minute. A "done" is about
the very words it was asked of: at a later pause of the line with no other word and no other voice it holds, and is said at
once (a radio that goes on in the line makes one pause after the other). That it is time to say something isn't kept so. When the
talk's model gives no answer to either question, the judge's own, the one the line in `robots/lamp/models` names, is asked at once, in the words counted
for that one; but not for the second look at a line nobody has answered, of which it takes nearly every one. The answer to whom is kept: a line over with the
same words is settled by it. With no model in reach it says `not_known`, and the sound decides.

Each question belongs to what it is about, and is closed with it, at the model too: the two of a pause as soon as the line pauses
again or is over with other words, whether they have finished once the line is over (a sound without a word leaves that one
open, as it was asked of the words), what its words so far seem once it is judged. So
no question that nobody waits for keeps a model busy beside the ones somebody does. Two run on to their end: whom a line that is over
was said to, which the talk remembers, and whether they have finished where the model has not taken the question or gave no answer
the last time, as only that tells whether it is in reach. The journal says "is asked no longer".

## While they still speak

A line nothing has called yet is asked about as its words come (`hearing/line` with words and no `until_us`): one question at
a time, always with the newest words, whom it was said to (`for_me.md`). The talk's model answers it, not the judge: asked on
part of a line, the judge took 20 of 28 lines between people for the lamp's, and the talk's model none or one. A yes is said
once, as `seems_for_it` on `call/verdict` (contract [0.399](contract/0.399.md)), and no more is asked. It calls nothing: the
light alone goes by it, until the line is settled or the judge knows that it is for somebody else. A no, or no answer, isn't said. With no talk there, nobody is asked.
**So is a line that only the sound of its name has called,** by the words that came since, but for the first ones: those are the name itself, often written as something else. A second sound of it behind them calls anew, though it be the softer one, and is asked about by the words behind it. Who talks on without a pause gives the judge no moment to say
whose they are, and the lamp took itself for spoken to until they were through, 62 s once (29 Dec, #13122). That it was for somebody else takes the call
back there, by an early verdict that isn't open. For nobody, or no answer, says nothing: half a sentence to the lamp is often taken for nobody's. With its
name written in any reading it isn't asked.

## A typed line

A person can type to the lamp from the page Inside the lamp. A typed line skips the name and the
words' hearing, and everything after it is the real path: the mind answers it aloud, its acts and
moves are asked, and the stream hears it.

- **Only from the lamp itself:** `pai-mind type '{"text":"…"}'`, run as root (the page runs the running
  mind's own program over its SSH session with `sudo -n`). It hands the line to the running mind over
  `/run/pai-mind/typed.sock`, `0600` in the mind's own `0700` folder, and on Linux only a root peer
  is heard. The text is 1 to 300 characters on one line.
- **One JSON line out:** `{"accepted":true,"line":"<hearing/line id>"}`, or
  `{"accepted":false,"line":null,"why":"bad_text"|"muted"|"paused"|"no_voice"|"not_root"}`;
  `no_voice` when nobody is there to take it. The exit code is 0 either way.
- **Taken once it is said on `hearing/line`,** which the mind itself does (`src/typed.rs`): final at
  once, called for `typed`, with no `who`. `call/verdict` calls it at once, and it opens the
  conversation as a call by name does. Nothing after that can refuse it. A muted lamp says nothing
  there and refuses (`muted`), and so does one the keeper has paused (`paused`), which would hold the
  answer back.
- **Its answer** is said when the lamp is free, so typing never talks over a person.
- **A typed "stop" or "wait" stops the lamp's words at once.** Its line goes on `hearing/line` as it
  comes, though the lamp speaks, and is judged as a spoken one is.
- **The journal:** `a typed line: taken` or `not taken (why)`, never the words.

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
