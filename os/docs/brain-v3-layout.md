# Brain v3: the 17:00 layout, topic by topic

> **Version note.** The early Brain v3 builds below used the old voice service. See [current program names and bus topics](voice-path.md).

This page lists every topic, service and program that comes, goes or changes writer in the layout being built for 17:00 on 23 Dec 2026. The plan is the PM's 09:40 post on #12464, and the shapes are rows 14 to 19 of the design page. Each piece's own PR changes its rows in [the contract](brain-v3-contract.md) and takes its number in the version line. This page is the checklist that keeps the numbers apart and gives every topic one writer, and it records which pieces have landed. It is piece K (first-hey), read by Reviewer 1 or 4.

**The layers' names** (the product owner, PM 11:31): **the shared world** (`pai-world`, once "the shared picture"), **the shared action** (`pai-act`), and **actions** (once "acts": basic actions, skills and tasks). Programs and topics keep their names.

**When this page and a merged contract row disagree, the contract row is right**, and this page is corrected. A shape below that is still open is marked **open**, with the person who settles it.

## The contract's numbers

| Number | What it covers | Piece | Owner | PR | Merged |
|---|---|---|---|---|---|
| 0.49 | `thought/step` comes nonstop while awake: the next as soon as the last ends | B | Core Loop-140c | #12525 | yes, `429430c191` |
| 0.50 | `stop/heard`, from `pai-stop`, the stop model as its own sense | E | Stop (Dec 23) | #12621 | yes, #12796 |
| 0.51 | the record's `timer` kind (`{kind: timer, what: label, args: {seconds}}`), sent on as a `schedule/call` set | B | core-loop-m2 | #12547 | yes, `659358c09f` |
| 0.52 | `pai-act`, the shared action, and its two topics: `act/request` (what the lamp's minds ask; stays on the lamp) and `act/turns` (each turn's `id`, `cause`, `from`, device, given, cut, busy or held, code and time, with no `what`, `args` or `answers`, so it may leave the lamp; PM 10:46 item 4); `pai-choice` goes | A | Quiet 2 (lead, #12573); Core Loop-140c (`pai-thought`'s side, #12568) | #12568, #12573 | yes, #12789 |
| 0.53 | `thought/listening`, the brain's "for me" answer for a line | D | Hearing (Dec 22) | #12542 | yes, `170409c80b` |
| 0.54 | `thought/state`, awake or asleep, from `pai-thought`: **for a while only**, landed with #12537 and went with #12577 (PM 11:46) | B, C | Mood (Dec 22), Core Loop-140c | #12537 | yes, `a473fd2aec` |
| 0.55 | `thought/mood`, the feeling, from `pai-thought`: **for a while only**, as 0.54 | B, C | Mood (Dec 22), Core Loop-140c | #12537 | yes, `a473fd2aec` |
| 0.56 | `call/verdict` gains `kind` (`start`, `stop`, `pause` or none), and `why: faced` becomes `for_me`. Builder 4 adds the field to `pai_msgs` with the gate; Hearing's `pai-call` writes it | D, G | Hearing (Dec 22), Builder 4 | #12542 | yes, `170409c80b` |
| 0.57 | `gate/stop`, a new topic `pai-gate` alone writes: a person's stop, said once. Every output's act under way ends at once, a person's own included, and `gate/hold` holds `all`, why `stop`, until someone speaks to the lamp or touches it, 3 s at the least | G | Builder 4 | #12577 | yes, `170409c80b` |
| 0.58 | `memory/note`, a private service: `pai-memory` provides it, `pai-act` alone calls it, `{id: <step>-<n>, cause: <step>, what, about?}` gives `{taken}` or `{taken: false, why}`, onto today's page or the person's. Memory reads notes from `thought/step` until then, so nothing is lost or written twice | I | Builder 2b | #12563 | yes, #12796 |
| 0.59 | `body/lease`, kept, on change and each second (good for 3 s), from `pai-body` alone: `{state: "free" \| "held" \| "suspended", why, since_us}`, the lease `lease.rs` already keeps. `pai-act` reads it: while the SDK holds the head, ranks 3 to 6 are `busy` for the head and a stop still goes through. The SDK's hold stays while someone talks to the lamp; only the voice's care hold suspends it (PM 10:46 item 3; #12566 closes into it) | H | Builder 4 | #12570 | yes, #12789 |
| 0.60 | `search/ask`, served by `pai-search` (user `pai`), the mind's `web_search` (#12287, carried to the tip; its old draft number 0.34 goes back) | the B build | Builder 2b, Core Loop-140c | #12578 (carries #12287) | yes, #12801 |
| 0.61 | **`mood/state` stays the one mood topic, now from `pai-thought`**, in the same shape (the feeling, `awake`, `energy`, `warmth`, `asleep` from the stream's own sleep rule), so the SDK's `mood_state` and `pai-expression` change nothing. `pai-mood`, the needs and `mood/impulses` go; `thought/state` and `thought/mood` came out with it (PM 11:46) | C, M | Mood (Dec 22), Core Loop-140c | #12577 | yes, `170409c80b` |
| 0.62 | `memory/routines`, a private service: `pai-memory` provides it, `pai-tasks` alone calls it. It writes a person's `## Routines` section whole, in the fixed form ("coffee, around 9:30, weekdays"; `pai_msgs::routines`, #12575): a fact for the moment, never a rule (PM 11:16) | I | Builder 2b | #12584 | no |
| 0.63 | `mind/hear`'s `cut`: the answer the voice cut last and how much of it was heard, so the talker can go on after a pause | F | World | #12569 | yes, `170409c80b` |
| 0.64 | the curious moves by name on `body/move` | Q | Builder 2 (#2) | #12592 | yes, `32f2f1eff5` |
| 0.65 | `body/move` names fifteen of v1's recorded moves by v1's own file names | Q | Builder 2 (#2) | #12606 | yes, `14dc5210c0` |
| 0.66 | `eyes/saw`, `pai-eyes` says in words what a look saw, for `pai-thought` (the frames to the stream, 0.73, take over from it) | the 23 Dec build | core-loop-m2 | #12612, dropped for 0.73 | no |
| 0.67 | the unsure stop: `call/verdict`'s pause may say `unsure: true`, and `gate/hold` gets the move `maybe_stop` | D, G | Hearing (Dec 22) | #12617 | yes, `170409c80b` |
| 0.68 | `pai-light` takes a `light/request` that names a paired computer only from `pai-control.service` | the 23 Dec build | Peter-actor | #12634 | yes, #12789 |
| 0.69 | `body/move` names v1's `goodbye` and `playful` too | Q | Builder 2 (#2) | #12640 | yes |
| 0.70 | a light its own asker replaces ends `did` when the ring showed it and nothing was over it | the 23 Dec build | World (Dec 22) | #12627 | yes, `67d8664181` |
| 0.71 | the whole-arm looks by name on `body/move`: `aim_desk`, `aim_user`, `aim_wall`, `aim_left`, `aim_right` | the 23 Dec build | Builder 2 (#2), Builder 4 | #12656 | yes |
| 0.72 | turning to someone: `pai-attention` writes `act/request` (`what: look`, `args.why` `called`, `arrived` or `speaking`, `args.lasts_ms`) | the 23 Dec build | Builder 4 | #12671 | yes, #12798 |
| 0.73 | `camera/glimpse`, a private call from `pai-thought.service` alone: `pai-eyes` answers with its newest frame as a sealed JPEG | the 23 Dec build | core-loop-m2 | #12667, in #12773 | yes, #12798 |
| 0.74 | falling asleep and waking: the fold and the deep, slow light, then the light and a stretch | C | Mood (Dec 22) | #12665 | no |
| 0.75 | `hearing/line`'s `called.why` may be `typed`, a line typed on the lamp's own page | the 23 Dec build | Builder 2b | #12673, in #12806 | yes |
| 0.76 | `act/turns` gains the codes `before_ended` and `not_a_turn` (the turn's other half; 0.72 is attention's ask) | the 23 Dec build | Quiet 2 | #12651 | yes, #12789 |
| 0.77 | `light/show` gains a reader, `pai-thought`: each moment says what the light shows now | the 23 Dec build | Core Loop-140c | #12687 | yes, `2a18252679` |
| 0.78 | `hearing/turn`'s `ended` says whether the line had words, a yes or no, never the words | the 23 Dec build | World (Dec 22) | #12693 | yes, #12801 |
| 0.79 | `gate/stop` gains its readers `pai-skills` (every run under way ends on it) and `pai-act` | E, G | Stop (Dec 23), Quiet 2 | #12702, Stop's `stop-and-act` join | yes, #12796 |
| 0.80 | `pai-stop` rests only when the lamp is fully still: it reads `body/posture` and the other acting topics | E | Stop (Dec 23) | #12654, #12680 | yes, #12798 |
| 0.81 | `policy/decisions` written by `pai-act` until 10 January, the whole `ImpulseDecision`, for the rc12 SDK | A, M | Quiet 2 | #12548 | yes, #12789 |
| 0.82 | `body/posture` gains `since`, `asked` and `by hand` | C | Builder #2 | #12703 | yes |
| 0.83 | `skills/run`, for a function that is nothing but its note, gives the note back as `next`, for the mind to word | A, I | World (Dec 22) | #12731 | yes, #12789 |
| 0.84 | `mood/state`'s `felt.kind` may be `curious`; a feeling stays at least 5 s before another (it was 30); sleep is parked, so `asleep` stays false | C | Mood (Dec 22) | #12752 | yes, #12789 |
| 0.85 | `hearing/line`'s `sound.heard_by`, `nova` or `parakeet`: the model that heard the line under the speech split, absent otherwise | the 23 Dec build | Builder 2b | #12754 | yes, #12796 |
| 0.86 | `body/move` names v1's `idle` too, the calm feeling's move. `thinking_deep` holds every joint still, so it isn't one | Q | Builder #2 | #12640 | yes |
| 0.87 | the twelve feelings (the PM's 22:57 list, below), on `thought/step`'s `mood` and `mood/state`'s `felt.kind` | B, C | Core Loop-140c, Mood (Dec 22) | #12770 | yes, #12789 |
| 0.88 | posture and breathing: one gentle motion for every feeling, always on. The feeling sets only its speed and the lamp's height. It may need no change of shape, and then the number comes back unused | C, Q | Builder 4, Mood (Dec 22), Builder #2 | #12784 | yes, #12796 |
| 0.89 | light as feeling: each feeling's colour, brightness and pulse | C | Mood (Dec 22) | #12770 | yes, #12789 |
| 0.90 | `world/state` says how long since anyone spoke, and in one short line what's new since the last moment | the 23 Dec build | World (Dec 22) | #12763 | yes, #12789 |
| 0.91 | `thought/step` carries the stream's own running notes, which it reads again at the next moment | B | Core Loop-140c | #12773 | yes, #12798 |
| 0.92 | a skill's note beside its move or its light: the skill does both, and the talker gets the note | A, I | World (Dec 22) | #12758 | yes, #12789 |
| 0.93 | `mind/words` given back `failed` says `why` and `back_at` | the 23 Dec build | World (Dec 22) | | no |
| 0.94 | the marks, apart from the words: `marks` on `mind/words`' reply and on `voice/say` | the 23 Dec build, point 2 | World (Dec 22), Hearing (Dec 22) | #12775 | yes, #12789 |
| 0.95 | `voice/phrase`, a new event from `pai-voice`: a marked phrase starts to play, or the speech is over | the 23 Dec build, point 2 | Hearing (Dec 22) | #12774, in #12775 | yes, #12789 |
| 0.96 | `act/request` gains `when`, the mark it waits for, and the writer `pai-mind.service`; `act/turns` says `waits`, and the codes `speech_over`, `phrase_passed`, `no_speech` and `too_many` | the 23 Dec build, point 2 | Quiet 2 | #12548 | yes, #12789 |
| 0.97 | what `pai-thought` hands over with a `talk`: its feeling, moves and light, through `pai-act` to `mind/moment` | the 23 Dec build, point 2 | Core Loop-140c, World (Dec 22), Quiet 2 | #12781; the talker's side is in, with #12775 | yes |
| 0.98 | `pai-talk` may change the lamp's one feeling, through its one writer | the 23 Dec build, point 2 | World (Dec 22), Core Loop-140c | | no |
| 0.99 | `voice/stt`, a new event `pai-voice` alone writes: a speech-to-text model opened or closed under the speech split, and why, with no words | the 23 Dec build | Builder 2b | #12779 | yes |
| 0.100 | `pai-learn`'s list: it reads the new talk and notes with the list it keeps, and writes the list back, short and corrected | I, M | Brain Loop | #12797, in #12799 | yes, #12803 |
| 0.101 | a raised hand: `world/state`'s `seen {raised_hand_ms_ago}` for 60 s, and `hand_raised` on `world/events` once each time a hand goes up, from the eyes' `humans/gestures`. Not where, how sure, or who | the 23 Dec build | Scholes | #12782 | yes, #12796 |
| 0.102 | music is playing, in `world/state`, from `ears/classes` (the PM's 23:49, point 6) | the 23 Dec build | World | #12787 | yes |
| 0.103 | a strong moment kept for good: `pai-thought` hands `pai-memory` its picture and the full description (the PM's 23:49, point 5) | the 23 Dec build | Core Loop-140c, Brain Loop | #12812 | yes |
| 0.104 | `camera/glimpse`'s answer gains `changed_pct`, how much of the picture changed since the last one, so the stream's model gets five pictures when something moves and one when nothing does (the PM's 23:49, point 5) | the 24 Dec build | Mood | #12803 | yes |
| 0.105 | `memory/forget`: a person asks the lamp to forget something ("forget about the party"), and `pai-mind` asks `pai-memory` to drop it | I | Brain Loop | #12812 | yes |
| 0.106 | a short sudden sound: `sudden_sound` on `world/events`, from `ears/sudden`, so the stream steps on it | the 24 Dec build | Quiet 2 | #12806 | yes |
| 0.107 | the v1 lamp's eight dances, each asked for by its name | the 24 Dec build | Builder #2 | #12806 | yes |
| 0.108 | `memory/forgot_one`: `pai-memory` tells the programs that keep a person's words of their own that one thing was forgotten, so they drop it too | I | Builder 2b | #12812 | yes |
| 0.109 | the stream offers a task or a timer, and it starts only on a person's yes | I | World, Quiet 2 | #12812 | yes |
| 0.110 | a cut that no words came of: the voice asks the talker, which goes on, asks or stays quiet | the 24 Dec build | Quiet 2, Hearing | #12818, #12825 | yes |
| 0.111 | nobody reads a mood from the face any more: `pai-eyes`' `humans/seems` goes, and with it the planned `pai-eyes-seems` as a reader of `camera/decoded` and `humans/faces/marks` and a caller of `camera/ring` (the PM's 00:00, item 3) | the 24 Dec build | Scholes | its first number, 0.104, had landed with another change | no |
| 0.112 | `mind/hear` may carry `goes_on`, the id of the line that comes first in its words, so a sentence with a pause in it is answered once | I | Hearing | waits for the product owner's review | no |
| 0.113 | `pai-act` is the only one that gives turns, and it queues | stage 1, seam 1 | Core Loop, Quiet 2 | #12830; the parts that still ask for themselves: #12821 | in part |
| 0.114 | `pai-call` alone judges "for me" and "stop", and settles every line once; a line's words go out before any verdict | stage 1, seam 2 | Hearing, Stop, first-hey | #12829 | yes |
| 0.115 | the missing events and results: a page or the skills' list changed, whose light it is, how a talk or a skill went | stage 1, seam 3 | World, Brain Loop | #12828, #12830 | yes |
| 0.116 | facts reach the model with their age | stage 1, seam 4 | core-loop-m2, Mood | #12830 | yes |
| 0.117 | a request whose words come back after a newer sound has begun is still asked, as itself: `earlier` on `mind/hear`, `also` on `mind/decision` | stage 1, seam 2 | Hearing | #12835 | yes |
| 0.118 | the skills' list says what each skill takes, and which values | I | Quiet | #12832 | no |
| 0.119 | `stand` and `fold` as moves the stream can ask for, and whether the lamp can think (its topic, `thought/now`, is gone, with 0.152) | the idle life | Quiet, Builder #2 | #12863 | yes |
| 0.120 | `voice/now`: which person's line the voice answers now, so `pai-act` knows when the voice is in use | stage 1, seam 1 | Quiet 2, Hearing | #12848 | yes |
| 0.121 | `care` on `mind/hear`: a turn with words of self-harm says so, and the mind doesn't journal it | stage 1, seam 2 | Hearing | #12830 | yes |
| 0.122 | a stop in the words is the model's to judge: an action `stop`, asked of `pai-gate` (`gate/ask_stop`) | stage 2 | Stop | built: the gate, `pai-call`, `pai-act`, the talker, the voice, the body and the skills | no |
| 0.123 | the lamp's own pictures and what it last saw, each with its age, and `changed` and `seen` as lines of their own | stage 2 | Builder 2b, core-loop-m2 | #12848, #12863 | yes |
| 0.124 | the day's record: what each of the lamp's acts was, who asked, what the model was given and answered, and what became of it. On the lamp only | the owner's order, 24 Dec (#12841) | Quiet 2, core-loop-m2, World, Brain Loop | #12863: the keeper, the talker's, `pai-act`'s and the stream's rows | in part |
| 0.125 | `age_ms` on `humans/faces/tracked` and `body/gaze_command`: how old the picture of a face was, so the body aims from where its head pointed then | stage 1, seam 4 | Builder 4, tests-9674 | #12863 | yes |
| 0.128 | a "stop" takes what somebody or something set going, never the lamp's own breath: `pai-call` reads `body/now` and `body/lease` in place of `moving` | stage 1, seam 2 | first-hey | #12863 | yes |
| 0.131 | `cut.unheard` on `mind/hear`: nobody heard the answer to the line before, so the model is told what that line was and what was already asked for it | stage 1, seam 2 | Hearing | #12866 | yes |
| 0.133 | `sound.early` on `hearing/line`, `early` on `mind/hear`: the words are those speech to text had while the line was being said, as its whole reading came back empty, so the model knows some may be wrong or missing | stage 1, seam 2 | Hearing | built; for group 22 | no |
| 0.137 | `face` on `hearing/line`: the eyes' own id of who was seen saying it, beside `who`, their place in the room | stage 1, seam 2 | Hearing, World | the voice's half built, for group 22; World's `people[].ids` (0.139) says how the id maps | no |
| 0.139 | `ids` on `world/state`'s `people[]`: the passing ids their face has had, so a line's `face` (0.137) finds its person | stage 1, seam 2 (#12831) | World | built | no |
| 0.140 | `face` on `mind/hear`, for the line and each in `earlier`: whether one person said both is told by the face and the person `world/state` keeps it under (0.139), as a slot is only a place | stage 1, seam 2 | Hearing | built; for group 22 | no |
| 0.141 | `faced` on `hearing/line`: someone was turned to the lamp as it was said. The voice says it, `pai-world` takes `faced_line` from it, and `pai-thought` tells it with the line | stage 1, seam 2 | Hearing, World | built; for group 22 | no |
| 0.143 | What the lamp attends to when nothing asks for its head, a person, a thing or nothing (its topic, `thought/attends`, is gone, with 0.152) | the living lamp, piece 4 (#12872) | Core Loop-140c, Quiet 2 | the stream's half built | no |
| 0.144 | `body/motors`, once a second: each motor's temperature and load, and the reading at which the body sits down by itself; `world/state`'s `self.motors` carries it. No model is told of it yet | the living lamp (#12872) | Quiet | #12880, for group 22 | no |
| 0.146 | `answers_line` on `voice/say`: the heard line these words answer, told on `voice/line` as `answers`, as a reply's is | the 24 Dec repeat (#12831) | Hearing, Core Loop (140c) | the voice's half built, for the repeat's group | no |
| 0.148 | `shift` on `body/move`: another way of sitting, when the stream asks for it; and `sits_since_us` on `body/now`, since when it sits so, told to the stream | the living lamp (#12872) | Builder 4, Quiet 2 | built, not yet tested | no |
| 0.149 | `world/state` in three parts: now, with `signals`, what the senses said for the programs that act by it; `happened`, each thing once and in order, with the words. A third part, `memory`, was never built: memory's pages go straight to the talk and the thinking | the brain's new shape, 24 Dec (#12831) | World; the reading is each reader's own | the world's half built | no |
| 0.151 | A person's stop on `act/request`, from `pai-gate` alone, read there by every program that ends something on it; the topic `gate/stop` is gone | one mind, step 2 (#12831) | Stop (Dec 23) | built, not yet tested | no |
| 0.152 | `mind/state` and `world/state`'s `signals.mind`: what the mind says back to the world, whether it can think and what it attends to | one mind, step 1 (#12831) | Quiet 2, Quiet, World | built, not yet tested | no |
| 0.155 | `mind/turn`: the mind's one message for each thing it takes up, in place of `call/verdict`, `thought/listening`, `thought/step` and `mind/decision` | one mind, step 3 (#12831) | Core Loop (140c), Brain Loop, Builder #3 | never said; taken out in 0.443 | no |
| 0.156 | `dials`, `strength`, `since_us` and `step` on `mood/state`'s `felt`: what a feeling is made of, how strong it is, when it began and the step that named it | the living lamp (#12872) | Builder #2 | built, on `b2/medium-moves` | no |
| 0.157 | `mood/feel`, a private service: a test asks the lamp to feel something, so that how it shows can be filmed | the living lamp (#12872) | Builder #2 | built, on `b2/medium-moves` | no |
| 0.158 | `words` on a `hearing/line` not final yet: what speech to text has settled of the line so far, so that the mind can begin on it while the person is still finishing | one mind, step 3 (#12831) | Hearing; Core Loop (140c) reads them | the voice's half and the world's (`signals.line`) built | no |
| 0.159 | `person` on `world/state`'s `people[]`: memory's id for the person whose face it is, asked of the eyes, never a name; absent is not known | who somebody is (#12831) | World | built, not yet tested on a lamp | no |
| 0.270 | `face` on `world/state`'s `people[]`: `{n, ids}`, their very face by the eyes' word alone, never by a guess, so what is written down goes by it | what somebody said before their face was known (#12964) | World | built, not yet tested on a lamp | no |
| 0.162 | What each half of the mind knows of the other, from `world/state` alone: `signals.talk` (the line the voice answers now, and the answer so far, from the new `talk/state`), and what the thinking noticed on `mind/state` | one mind (#12831) | Brain Loop, World, core-loop-m2, Builder 2 | built, not yet tested | no |
| 0.164 | `recoil`, `shrink`, `hide`, `droop`, `startle`, `delight` and `cower` by name on `body/move`: what a surprise, a fright, shyness, a deep sadness, a great surprise, a great joy and a terror each do by themselves | the living lamp (#12872) | Builder #2 | built, on `b2/bright-medium` | no |
| 0.165 | `words_unknown` on a final `hearing/line` and in `happened`: speech to text failed, so what was said is not known | one mind, step 3 (#12831) | Hearing; Core Loop (140c) reads it | the voice's half and the world's built | no |
| 0.166 | the model judges whether a line was for the lamp: `why: "window"` goes, `thought/listening` has no reader | one mind, step 3 (#12831) | Core Loop (140c) | built, not yet tested | no |
| 0.170 | `sitting_since_us` on `world/state`'s `signals.desk`: since when the person at the lamp has sat there, as the eyes count it; absent while nobody sits | the time at the desk is a fact for the talk (#12831) | World | built, not yet tested on a lamp | no |
| 0.175 | `feel` on `act/request` and `expression/feel`: what the lamp feels is an act of the mind, held and shown by `pai-expression` alone; `mood` on `expression/state`, passed on as `world/state`'s `self.mood`; `mood/state`, `mood/feel`, `signals.felt`, `signals.asleep` and the parked sleep rule are gone | one program for the feeling (#12831) | Mood 2 | built, not yet tested on a lamp | no |
| 0.179 | `line` on `world/state`'s `focus`: the line the face in focus says now, by its id; stays on the lamp | the living lamp (#12872): the ring answers a line from the one picture | Builder #2 | built, not yet tested on a lamp | no |
| 0.180 | What the thinking asks to know: a kind of action, `search` (the web), asked by the stream itself and told as something that happened; `pai-thought` may ask `search/ask`, after the talk | one mind (#12831) | Brain Loop, Quiet 2, core-loop-m2 | built, not yet tested | no |
| 0.181 | `learn/notes` goes, with its watch: what a person did after an act is told to the thinking in order, in `happened` | the one mind (#12831) | Builder #2 | built | no |
| 0.186 | `voice/care`: the voice's line with a place to turn, and whether it says it after the next answer, for the talk's model | words that may mean self-harm (#7689, #12831) | Builder #3 | built, not yet tested on a lamp | no |
| 0.195 | the thinking's tools by their own names in its record: `look`, a `light` with `seconds` as the `light` tool's call, `web_search`; `thought/step`'s kinds stay | the one tool list (0.188, #12831) | Brain Loop | built, not yet counted or tested on a lamp | no |
| 0.251 | `ears/classes` has `kinds`: the likeliest five of all the model's 521 kinds of sound, by name, surest first, each with its score; no bar on them | sounds in the room (#12964) | Sounds | built, not yet tested on a lamp | no |
| 0.252 | `speaker/play` and `speaker/played`: the lamp's sound on its way to the speaker, and what of it was heard | `pai-speak` and `pai-sound`, in the old voice's place (#12964) | Hearing | the messages only; nothing writes or reads them yet | no |
| 0.266 | `mic2/audio` says whether its sound is the lamp's own (`own`), and `pai-sound` is there to say it | `pai-sound`, in the old voice's place (#12964) | Echo | the program and its tests; not on a lamp yet | no |
| 0.277 | `voice/care` has `still`: the lamp keeps still for somebody, for the body, in place of a datagram on its mood socket | words that may mean self-harm (#7689) | Touch | built, not yet tested on a lamp | no |
| 0.282 | `speak/say` in place of `voice/say` between the lamp's own programs, for words as they are written, with `voice` to hear another of its voices; `mind/hear` takes a note from `pai-cloud` | the old voice goes, and each program asks whoever can do it (#12964) | Hearing | built, not yet tested on a lamp | no |
| 0.284 | `face{n, away_s}` on an entry of `happened` | the lamp knows how long somebody who came back was away (#12964) | World | built, not yet tested on a lamp | no |
| 0.286 | `remark` on `voice/state`: the words that sound answer nobody | the lamp's own remarks sounded while it said `resting`, and `speaking` alone reads as a talk (#12964) | Scholes | built, not yet tested on a lamp | no |
| 0.292 | `voice/saying`, a new event from `pai-speak`: each piece of its words and where it lies in its sound, so that `pai-stop` and `pai-name` know the lamp's own words without the old voice; and `voice/now` from `pai-speak` too | the old voice goes | Hearing | built, not yet tested on a lamp | no |
| 0.293 | a hand on the head while the lamp speaks is a stop on `act/request`, by `pai-gate`, which reads `voice/state` for it | the old voice goes, which read the hand itself | Hearing | built, not yet tested on a lamp | no |
| 0.304 | `robot.sound("hm")` and `robot.sound("breath")` in an act's file, `sound` on `speak/say` for them, and `reflex` on `act/library`: "hm?" to a tap on the head and as it is woken, and the breath while a hand puts it to sleep, as three acts that no mind is offered | the old voice goes, which made and decided them itself | Touch | built, not yet tested on a lamp | no |
| 0.318 | a talk stays open through a line that began in it, from `hearing/turn` | a line longer than the 20 s after the lamp's words closed the talk in its middle (#12964) | World | built, not yet tested on a lamp | no |
| 0.360 | `signals.head` on `world/state`: whether a hand is on its head, also when none is, told to the talk in words | asked whether it feels a hand, the lamp said that it felt one, and nobody touched it (#12964) | Touch | built, not yet tested on a lamp | no |
| 0.314 | `sat_until_us`, `first_today` and `last_seen` on `signals.desk`, and `seen` on `humans/doing` | nobody but a skill's trigger knew when somebody last drank, or that they sit down first today (#12964, flow 3) | World | built, not yet tested on a lamp | no |
| 0.317 | `seen_more` and `posture` on `signals.desk`, from `humans/doing_more` and `humans/posture` | what `pai-seen` can say of the one at the desk reached the skills' triggers alone (#12964, flow 3) | World | built, not yet tested on a lamp | no |
| 0.301 | `dark` on `eyes/light`, and `seen.light{dark, since_us, before_us}` | the lamp didn't know that it is dark, nor since when (#12964, the sixty questions) | World | built, not yet tested on a lamp | no |
| 0.349 | `mind/decision` for every line that is the lamp's: a stop, a "wait" and a line let go of too | whoever follows a line by its id waited for ever (#12964) | Brain Loop; Reviewer 5 found it | built, not yet tested on a lamp | no |
| 0.360 | `signals.head` on `world/state`: whether a hand is on its head, also when none is, told to the talk in words | asked whether it feels a hand, the lamp said that it felt one, and nobody touched it (#12964) | Touch | built, not yet tested on a lamp | no |
| 0.371 | `source` and `patted` on `world/state`'s `touch`: where the lamp was touched last and whether that was a pat, told to the talk in words | the models knew that it was touched, not where, and nothing of a pat (#12964, Bus' audit) | Touch | built, not yet tested on a lamp | no |
| 0.350 | `call/verdict` says "called" as soon as an open line's words open with the lamp's name | the better reading, the light and the turn came only after the line, where the name's sound was missed (#12964) | Brain Loop; the PM found it; Hear 2 reads | built, not yet tested on a lamp | no |
| 0.339 | `in_need_us` on `talk/state` and in the world's `signals`: somebody here is in need after words of self-harm. The body keeps still, also without the old voice, and the thinking knows it | the old voice goes, which alone told the body (#12964) | Brain Loop; Hearing found it | built, not yet tested on a lamp | no |
| 0.359 | `over` on `mind/decision`: told again as the last words of an answer are over | an answer can be said in two parts, and only the mind knows that no more follows (#12964) | Mirror PM; Reviewer 5 found it | built, not yet tested on a lamp | no |
| 0.324 | `heard_us` on `here`, which is sight and hearing together; `room/presence` is sight alone; who said a line (`who`, `face`, `person`, `faced`) is `pai-world`'s word, in `signals.line` and `happened` | the eyes judged who is at the lamp by what was heard too, and nobody could tell whether who spoke unseen is still there; without the old voice nobody was known to have said a line (#12964) | World | built, not yet tested on a lamp | no |
| 0.354 | `lips{fit, end_us}` on a face's `speaking`: how well its lips fit the sound, a second at a time; `pai-world` tells by it who said a line | of two people in view the one who spoke was hardly ever named: the eyes used their best witness only to take a `yes` back (#12964) | Scholes | built, not yet tested on a lamp | no |
| 0.351 | `of` on `eyes/who`'s `remember`: the face that said the line | the face of somebody silent was kept under another's yes (#12964) | World | built, not yet tested on a lamp | no |
| 0.343 | `signed_out_since_us` on `self`, from `account/state` | without the old voice nobody who speaks knew that the lamp's account is signed out (#12964) | World | built, not yet tested on a lamp | no |
| 0.372 | `left_by` on `signals.desk`, `drank_times` and `ate_times` on its `seen_more` | what the eyes saw of it ended in `pai-world` (#12964) | World; Bus found it | built, not yet tested on a lamp | no |
| 0.384 | `felt_us` on `here`: a hand on the lamp with nobody in view is somebody | in a dark room nobody was there for the lamp though a hand lay on it (#12992) | World; Reviewer 5 and Light found it | built, not yet tested on a lamp | no |
| 0.390 | `seen_empty` on `room/presence` and on `here`: the place was looked at and nobody is in it | whoever slept at the desk with their face down counted as gone after ten minutes (#12992) | World; Reviewer 1 found it | built, not yet tested on a lamp | no |
| 0.404 | `left_us` on `signals.head`: when the last hand let go of its head, told to the thinking in words beside that one is there | the thinking moved its head under a hand and showed little when it left (#12992) | Touch | built, not yet tested on a lamp | no |
| 0.355 | `waits_for_hand` on `self.posture`, `of_a_talk` on `turn` | the lamp was told "folded" when it lay where it fell, and any open line in the room looked like a talk with it (#12964) | World | built, not yet tested on a lamp | no |
| 0.386 | `owed` on `voice/now`: the line named is owed an answer the voice has none of yet | a remark of the lamp's own came between a question and its answer, and once the line was named from the start the mind and the voice could wait for each other (#12992) | Stage; Reviewer 5 found the circle | built, not yet tested on a lamp | no |
| 0.405 | `silent` and `heard` on `voice/now`: the answer stands still as somebody speaks, and how much of it was heard | the next answer, begun at the pause, was told that only at the line's end and thrown away: 6 of 110 on 26 Dec (#12992) | Builder 4 | built, not yet tested on a lamp | no |
| 0.454 | `unwatched` on `signals.desk` and `here`: the eyes didn't look for a part of the time in which nobody was seen there | whoever shut the slide and stayed in their chair was told that nobody had sat there (#13006) | World | built, not yet tested on a lamp | no |
| 0.497 | `listening` on `signals`: whether it could make out sounds in the room, since when, and why not | an ear that couldn't listen read as a quiet room (#13006) | Touch | built, not yet on a lamp | no |
| 0.478 | `happened.entries[].person`: whose face an event was about, by memory's id; the talk is told who was here as stays | "Did anybody come by?" was answered "Nope, just you" with the visit in its own list (#13006) | World | built, not yet tested on a lamp | no |
| 0.479 | `signals.stirred_us`: when the eyes or a hand last showed somebody stir, never by ear | a wake-up call went on for somebody who had sat up, and a radio's word ended it (#13006) | World; read by Sounds | built, not yet tested on a lamp | no |
| 0.481 | `people[].visit`: a stay by a name of its own; an ask to speak names the visits it may be the hello of (`may_tell`) | a reminder and the thinking each greeted, and nobody saw that it was one visit (#13006) | World | built, not yet tested on a lamp | no |
| 0.483 | `people[].face.was`: the numbers a face had before, by its print alone | whoever has no name and comes back was somebody new, so what they had asked for never reached them (#13006) | World; read by Look-up | built, not yet tested on a lamp | no |
| 0.484 | `signals.gone[]`: whose face has gone out of view, when, where and moving which way | what a look-up found was said to an empty chair (#13006) | World; read by Look-up | built, not yet tested on a lamp | no |
| 0.486 | `people[].turned`, `seen_by` and `not_by`, asked by `said_by()`: "couldn't tell" is no "no" | the judge read "turned away from you" of a face nobody could read, and took a voice from behind for the guest in front (#13006) | World; read by the judge | built, not yet tested on a lamp | no |
| 0.504 | `humans/faces/tracked`: `unlike`, who is plainly somebody else than one who was here before; `happened.entries[].unlike` | a visitor who came between two visits of the same person was told as that person (#13006) | World | built, not yet tested on a lamp | no |
| 0.508 | `waking` as `sound` on `speak/say` and in `robot.sound`; `hm` and `breath` made anew, as a throat makes them | the sound model called "hm?" a busy signal, and waking had no sound of its own (#13006) | Sounds | built, not yet heard on a lamp | no |
| 0.522 | `section` on the skills list | one order for the lamp, the app and the skill pages | Customize | #13038 | no |
| 0.537 | `last_heard_us` on `here` | when somebody unseen last spoke to it, with nobody here | Brain Loop | #13038 | no |
| 0.511 | `rang` on `schedule/due`'s `oldest`: it sounded during a call and its words are held | with the mind gone `pai-act` would have read such a reminder aloud (#13006) | tests-9674; Rebrand and Reviewer 4 found it | built, not yet tested on a lamp | no |
| 0.520 | `kinds` on a skill of `skills/brief`'s list: each kind of it with a switch of its own, and the fact that tells it is so | three skills took one moment from each other, and a no to one was answered by the other (#13006) | Quiet: `pai-skills` writes, `pai-mind` and `pai-thought` read | built, not yet on a lamp | no |
| 0.512 | `voices` on `hearing/line` and `changed` from `voices/whose`: whose voice an earlier line was, as it is known now; the two fixed bars go | a line kept the number it got at its first 1.8 s, and at a voice's second line nobody can know yet (#13006) | hear-m2; read by `pai-world` and the judge | built, not yet tested on a lamp | no |
| 0.531 | `goes_on` in `hearing/turn` also of a line that begins while an answer is owed, in another's voice than whoever is owed it | the answer waited until a radio or a partner was through (#13038) | Hearing; read by `pai-speak`, `pai-mind`, `pai-world` | built, not yet tested on a lamp | no |
| 0.532 | `beside` from `voices/whose`: which other voices are in a piece, too, as two spoke at once | a caller who went on beside somebody as loud got the other's number (#13038) | Radio; read by `pai-hear` | built, not yet tested on a lamp | no |
| 0.538 | `heard` on `self.last[]` and `self.passed[]`; `rung` keeps a timer pending too | what rang while they were on the phone was never told: a timer was done with its sound, and a second ring ticked a reminder off untold (#13038) | tests-9674; `pai-world` and `pai-schedule` write, `pai-mind` reads | built, not yet tested on a lamp | no |
| 0.539 | none: `here.someone` and `arrived` are of somebody who came to the lamp, not of a face across the room | a glance from four metres away was a visit of 80 s, twelve times in four hours (#13038) | World | built, not yet tested on a lamp | no |
| 0.541 | none: a new face on a body that never left is the one who was there | who had only turned aside was greeted as back, twelve times in an hour (#13038) | World | built, not yet tested on a lamp | no |
| 0.543 | `hearing/its_name`: what a sleeping lamp heard before something like its name opened its ears; `like_its_name` in `gate/senses` | its name's sound alone woke it for nothing, and missed 20 of 75 calls (#13038) | Hearing; Touch the gate's half | built, not yet tested on a lamp | no |

From 0.544 on a number has no row here: its page in [`contract/`](contract/README.md) says what it covers. The next free number on 31 December 2026 is 0.581. The parts are whole numbers, so 0.100 comes after 0.99. **First-hey gives the numbers out on [#13270](https://github.com/autonomous-ai/physical-ai/issues/13270); one read off this page may already be taken.** 0.138 and 0.575 were withdrawn, and they and 0.145 stay unused; 0.557 and 0.559 are free again, the second became 0.565.

Given by then, and not in the branch yet:

| Number | What it covers | Owner |
|---|---|---|
| 0.553 | a correction to `faces` | Rooms 16 |
| 0.563 | `under` in `light/show`: the light that lies under a sign | Stage |
| 0.564 | `as_it_spoke` in `world/state` | Stage |
| 0.568 | that a picture shows the same as before still | Brain Loop |
| 0.569 | `here.people` in `world/state` | Stage |
| 0.571 | an entry that puts an older one right, and a fact that turned | Stage |
| 0.572 | that a hand on the lamp is over, and what it was | Touch |
| 0.573 | what a thought waits for, and what a look finds, in fixed fields | Brain Loop |
| 0.574 | whether a face's head is turned to the lamp itself | Light |
| 0.576 | `they_answered`, one more word for `quiet` in `mind/decision` | Reviewer 6 |
| 0.577 | `first_words` on `hearing/line`: what the first reader had, where the better one found no word | Hearing |
| 0.580 | `near` in `mind/state`: whether somebody is at the lamp's own desk, if only by an arm | Brain Loop, Stage |
| 0.581 | `beside_talk` on the mind's ask of the voice: a remark that may be said beside people who talk to each other | Sounds, Builder 4 |
| 0.584 | `found` in `happened`: what a look of the lamp's own found | Stage |
| 0.585 | that a line's words were read better, in `happened` | Stage |
| 0.586 | `taken_back` in `happened`: the entries that aren't so any more | Stage |
| 0.587 | `early` on a line in `happened`: taken for the lamp before that is settled | Stage |
| 0.588 | `call` in `happened`: which kind of call a line was, its name confirmed, when it ended | Stage |
| 0.589 | a line in `happened` as the hearing said it, whole; the voice's word, the schedule's and whose store the work is from | Builder 4 |
| 0.590 | `signals.now` in `world/state`: twelve facts of now it hadn't, and who has fallen silent | Stage |
| 0.600 | `world/part/<name>`, `parts` in `world/state` and `world/ask`: what the lamp knows in parts, each said when it changes, and all of one moment for whoever reads them | Bus, Stage |
| 0.601 | `room`: what the lamp knows of the place it stands in, and `look/at` | Look-up |
| 0.603 | `from` in the day's record: where each piece of a question's text came from | Builder 2b |
| 0.606 | `world/missed`: what was said while `pai-world` was gone, said to it once more | Sounds |
| 0.607 | `unknown` in `world/state`: which public values only stand in | laptop team |
| 0.608 | `forgot_mark` in `happened`: a `pai-world` begun anew goes on with the world, unless something was forgotten | Stage |
| 0.609 | the parts `known/<id>`, `today` and `can`: whom the lamp knows, its days, and what it can do | Stage |
| 0.610 | `boot` in `world/missed`: a line that ended while `pai-world` was gone is a step for whoever judges it | Sounds |
| 0.612 | `waits` and `said` in `mind/state`, `tells` in `mind/decision`: what the lamp would like to tell them, and that the talk has told it | Brain Loop |
| 0.613 | `air.dusty_since_us` in `world/state`: since when it is dusty | Stage |
| 0.614 | `self.condition`, `self.failed_since_us` and `self.light_for` in `world/state`: whether all of it works, and whom its light burns for | Quiet 2 |
| 0.622 | `sleeps` in `mind/decision`: this line has put the lamp to sleep, and why | Builder 4 |
| 0.623 | `read_from_us` in `hearing/line`: from when on its sound was read, where that is before it began | Builder 4 |
| 0.624 | `toward_us` in `people[]` and `said_to_it_ms_ago` and `talks_us` in `heard`, `world/state`: since when a face is turned to the lamp, by the head, when somebody last said something to it, and since when somebody talks with it | Stage |

## The action list

What the stream may ask for, by name (the PM's 22:30 on #12464, item 4). The model picks, several together if it likes; no timer or rule does. A row with no PR isn't built yet, and its shape is its owner's to set.

| Kind | Names | Number | State |
|---|---|---|---|
| Move, the body's own | `stand`, `fold`, `shift`, `look_left`, `look_right`, `look_up`, `look_down`, `look_at_face` and the seven `aim_…`; every other move is an act of the library | 0.357 | on the branch |
| Move, a feeling's own (no model is offered them) | `recoil`, `shrink`, `hide`, `droop`, `startle`, `delight`, `cower` | 0.164 | on `b2/bright-medium` |
| Move, the whole arm | `aim_desk`, `aim_user`, `aim_wall`, `aim_left`, `aim_right` | 0.71 | #12656 |
| Move, v1's 29: fifteen | `acknowledge`, `confused`, `curious`, `excited`, `fear`, `greeting`, `happy_wiggle`, `laugh`, `listening`, `sad`, `scanning`, `shock`, `shy`, `sleepy`, `stretching` | 0.65 | on the branch |
| Move, v1's 29: two the body already had | `nod`, `headshake`, as in the first row | | on the branch |
| Move, v1's 29: two more | `goodbye`, `playful` | 0.69 | #12640 |
| Move, v1's 29: the last ten | `idle`, `thinking_deep`, `music_chill`, `music_classical`, `music_groove`, `music_hiphop`, `music_hype`, `music_jazz`, `music_rock`, `music_waltz` | 0.86 | not built |
| Posture and breathing | not asked for by name: always on, faster when excited and slower when sad or sleepy, taller when happy and lower when sad or shy | 0.88 | not built |
| Light as feeling | a colour, a brightness and a pulse for each feeling | 0.89 | not built; #12752 has the first feelings' light |

**The twelve feelings (0.87),** each with its v1 move (the PM's 22:57, in place of 22:30's list): curious (`curious`), excited (`excited`), happy (`happy_wiggle`), amused (`laugh`), playful (`playful`), calm (`idle`), surprised (`shock`), scared (`fear`), shy (`shy`), sad (`sad`), sleepy (`sleepy`) and confused (`confused`). Each also gets a light, a speed of breathing and a height. `playful` waits for 0.69 and `idle` for 0.86. Bored and caring are out until they have moves of their own.

**v1's other seventeen are things it does, not feelings:** `greeting`, `goodbye`, `nod`, `headshake`, `acknowledge`, `listening`, `thinking_deep`, `scanning` and `stretching` go with what's happening, and the eight dances with music.

**Three things at once** (the PM's 23:07). Most of the time the lamp looks: `pai-thought` picks what interests it, and the head goes there, stays until it has had enough and finds the next thing. Posture and breathing never stop, except while an app holds the body or after a person's stop, and "take no action" means no new action. The 29 moves are short and only for big moments, when the model decides.

**Moves with the words** (the PM's 22:46, point 2; 0.94 to 0.98). When the lamp speaks, `pai-talk` has the last say on its feeling, moves and light. It marks the phrases a move belongs to, `pai-voice` says when each starts to play, and `pai-act` starts the move then. If the speech is cut off, the moves still waiting are dropped. With nothing to say, `pai-thought` acts by itself.

## New topics

| Topic | Kind | Written by | Read by | Shape |
|---|---|---|---|---|
| `act/request` | event | `pai-thought`, `pai-attention`, `pai-expression`, `pai-talk`. These are the only topic's writers by design; `pai-act` reads it from those units alone | `pai-act` alone | `{id, at_us, cause, kind, what, args, answers, from}` (Core Loop-140c, 09:39). `id` is `<step>-<n>`, the id `act/progress` names. `kind` is one of the record's: `body`, `light`, `talk`, `skill`, `task`, `note`, `timer`. **The shape is #12568's** (PM 10:46 item 2): `{id, at_us, cause: id \| null, from, action}`, `action` being the record's own `StepAction` (`kind`, `what`, `args`, `answers`), one action type everywhere. `from` is `thought`, `attention`, `expression`, `talk` or `app` (for later: people's apps keep their direct paths, so `app` has no sender yet). `rank()` lives in `pai-msgs` beside it. `act/request` stays on the lamp |
| `thought/state` | kept; at each change and each second, good for 2.5 s | `pai-thought` | `pai-expression` | `{at_us, asleep, since_us}` (Mood, 09:20). Asleep after 15 minutes with nobody seen or heard; someone coming, the name or a touch wakes it. **Gone with #12577**, into `mood/state` (PM 11:46) |
| `thought/mood` | kept; only when it changes | `pai-thought` | `pai-expression` | `{at_us, felt: "glad" \| "lively" \| "low" \| null, since_us}` (Mood, 09:20). A feeling stays 30 s before another replaces it, and goes to null 90 s after a step last named it. **Gone with #12577**, into `mood/state` (PM 11:46) |
| `stop/heard` | event; once for each word heard | `pai-stop` | `pai-call` | `{score, ago_ms, word}`, `word` `stop` or `pause`, absent until the model can name it: "stop", "wait" or "hold on", from the stop model (#828), never one the lamp says itself. Until it reaches a lamp, after 500 played lines and an office hour, the words decide as now |

## Topics and services that change

| Name | What changes | Piece |
|---|---|---|
| `call/verdict` | gains `kind`: `start` (the name), `stop` and `pause` (while the lamp speaks or is paused), or none. `pai-talk` acts on start and pause, and `pai-gate` on stop. For any other line, `pai-mind`'s judge decides. The facing and speaking-mouth checks go, and `humans/faces/tracked` with them (Hearing, 09:36) | D |
| `thought/step` | stays the full record, for the Stream screen and the journal. `pai-choice`, `pai-call`, `pai-mind`, `pai-learn`, `pai-mood` and `pai-memory` no longer read it | A, B, D |
| `body/move` | `pai-act` joins the door's callers in `pai-choice`'s place, with the same cap (at most `conversation`, never `person`, never a drawn move; `body/src/claims.rs`, #12544). Nobody else is removed. The body's older ways for people's apps stay: `body/mood`, `body/gaze` and the lease socket. While a paired computer holds the head, the body tells an ask of `skill` or lower `held` (#12557) | A, H |
| `light/request` | `pai-act` writes it for the lamp's own minds, in `pai-choice`'s and `pai-expression`'s place. **People's apps keep writing it** until they send `act/request`: `pai-control` (a paired computer), `pai-bridge` and `pai-cloud` (the app's preview), at least until rc12's freeze ends on 10 Jan. `pai-skills` stays too. `pai-light` checks no writer (PM 10:05 item 2; Peter-actor 09:59) | A, H |
| `mind/moment` | called by `pai-act` in `pai-choice`'s place (a `talk`) | A, F |
| `skills/run` | called by `pai-act`, in `pai-choice`'s place. `pai-mind` stays a caller until `pai-talk`'s words go through `pai-act` (Builder 3, #12540) | A, I |
| `tasks/request` | from `pai-mind` for work and for a skill, from `pai-thought` for a skill, to `pai-tasks` (0.217). The line that asks for work is its yes (0.269) | A, I |
| `schedule/call` | called by `pai-act`, through `pai_schedule::client::set_after` (Builder 2b, 09:43) | A, I |
| `policy/decisions` | **stays until 10 January, for the rc12 SDK, written by `pai-act`** in `pai-choice`'s place (PM 18:23, option (a)). It's the whole `ImpulseDecision` in today's type: `about` impulse, `choice` the verdict (`go` for given, `wait` for busy, follows or waits, `dropped` for passed), `probability` 1 for `go` and 0 otherwise, `answers` empty, `by` rule, `took_ms` 0, `shadow` false. `impulse` is the request's id, and `opening` is a reading of `world/state` kept for the record (Quiet 2's port of `Opening::from_world`), which decides nothing and is never made up. It's written only for a turn the lamp was asked to take, never one per heard line. Privacy filters on it wait for later (PM 18:56 ruling 3). It goes on 10 January (0.81; Quiet 2, #12548) | A, M |
| `gate/stop`, `act/request` since 0.151 | gains two readers: `pai-skills` ends every run under way on it (#12702), and `pai-act` does the same for its turns (`quiet-2/act-stop`, joined into Stop's `stop-dec23/stop-and-act`) (0.79) | E, G |
| `body/posture` | gains `since`, `asked` and `by hand`: how long the lamp has stood so, the height a person asked for, and whether a hand put it there. No rule says when an asked height ends: the moment shows the posture, and the stream decides when to stand back up (PM 18:56 ruling 4, replacing 18:23's "until it next sleeps"; 0.82; Builder #2) | C |
| `body/gaze_command` | unchanged: the aim keeps flowing from `pai-attention`. Only the start of a turn to someone goes through `act/request`, at rank 2 (Peter-actor, 09:41) | H |
| `gate/hold` | gains `stop` (0.57): `pai-gate` says it on a fresh `call/verdict` from `pai-call` alone with `kind: "stop"`, so a stop reaches the motors without waiting on `pai-act`. `pai-body` cuts the gesture under way and every `body/move` claim, and the head eases where it is. Breathing and the gaze go on (Builder 4, 09:46) | G |

**The rank** (PM 10:05 item 2 and 10:23, on Peter-actor's 09:41): 1 stop and safety, 2 the SDK, a developer's program (the phone app's few controls sit here too, a nice-to-have), 3 turning to you, 4 speaking, 5 the brain's moves and a running skill, 6 breathing. `pai-act` learns that a computer holds the head from `pai-body`'s report of the lease. **Every lease follows the rank, not only the body's** (PM 12:04, on eighth's question). The SDK (rank 2) keeps whatever it holds (the head, the light or the rest) while someone talks. Speaking (rank 4) takes only the voice. No rank below 2 takes a held device, and a stop still cuts everything. `pai-control` stops suspending every lease when the lamp speaks (eighth); `pai-body`'s half lands with it (Builder 4). **A hold is the same** (PM 13:35): a `gate/hold` on a hearing with no word named stills the lamp's own moves (ranks 3 to 6), and the head stops following a face too. A developer's program (rank 2) plays on, as the SDK's README promises, and only a real stop (`gate/stop`, rank 1) cuts it (#12617 for `pai-call` and `pai-gate`, #12619 for the body). **No writer check in #12543, #12544 or #12545 may drop a people's-app writer.**

## Topics and programs that go

| Name | Why | Piece |
|---|---|---|
| `pai-choice` | `pai-act` gives the turns and decides nothing. Its topic `policy/decisions` stays until 10 January, written by `pai-act` (above) | A, M |
| `pai-mood`, `mood/impulses` and the needs | `pai-thought` writes `mood/state` in their place (0.61). #12577 (Mood, merged) took out the program, its unit, `mood/impulses`, the needs, `thought/state` and `thought/mood`; an update takes `pai-mood` off lamps that have it. `mood/state` itself went with 0.175 | C, M |
| `skills/impulses` | `pai-skills` says it. `pai-choice`, which acted on it, is gone; `pai-world` (into its view) and `pai-mind` (for the words of the runs a moment names) still read it. **Open, Quiet 2 and Builder 3:** whether it goes, with those two reads, or stays | A, I |

## New programs

| Program | Unit and user | Piece |
|---|---|---|
| `pai-act` | **its own program, `os/crates/act`, unit `pai-act.service` as user `pai`** (PM 10:05 item 1; Quiet 2, 10:39). Quiet 2's `Carrier` (#12556) is its core, run by `pai-act`'s own `main`. Every caller list names `pai-act.service` as `pai` | A, M |
| `pai-stop` | its own program, `os/crates/stop`, unit `pai-stop.service` as user `pai` (Stop (Dec 23), #12621). It enters the arm in a PR of its own | E, M |
| `pai-learn`, a second job (the PM's 23:28 and 00:00; 0.100) | **`pai-memory` remembers and `pai-learn` learns,** two programs, so either can be swapped. Whenever nobody is talking and there's something new, it gives a model the new talk and notes with the list so far, and gets back a short list in plain sentences: who the person is, their things, their days, and what they like and don't like from the lamp. Each entry it reads carries the lamp's feeling then. It never holds up a reply. `pai-talk` and `pai-thought` always have the list in front of them. **It isn't a new program:** the `pai-learn` on the branch does both. It keeps saying `learn/notes`, what people did just after the lamp's acts, which is one of the list's best sources. Brain Loop builds it. Its unit runs as root and reads the voice's model settings (`--second-config`), as `pai-thought`'s does; without them it says the notes alone | I, M |

## Callers named before 09:39

These PRs were built to the 09:16 shape, where `pai-thought` was the caller. Under 09:39 the caller is `pai-act.service`, and each holds until `pai-act` exists (PM 09:49):
- **#12543** (Hearing, a draft again): `mind/moment`.
- **#12544** (Peter-actor, a draft): `body/move`.
- **#12545** (Brain Loop): `tasks/*`, now naming `pai-act.service` as `pai` at `0d89fdb3c0`.
