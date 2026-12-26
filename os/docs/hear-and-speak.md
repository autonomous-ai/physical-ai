# Hearing and speaking, written new

For the builders of `pai-hear`, `pai-speak` and the sound card's own program. It says what each of them reads and says,
so that the three can be written side by side. When they do what this page says, `pai-voice` is deleted (the PM,
25 Dec 2026, #12964). Nothing here is built yet.

```
 microphone 2 ─▶ pai-sound ── mic2/audio ─▶ pai-hear ── hearing/turn, hearing/line ─▶ pai-mind, pai-world, …
                  ▲     │                          │
     speaker ◀────┘     └── speaker/played ──┐     │ hearing/turn
                  ▲                          ▼     ▼
                  └───── speaker/play ───── pai-speak ◀── voice/say ── pai-act, and who else asks
                                  └─ voice/phrase, voice/line, voice/state, robot/outcome
```

Three things hold for all of them:

- **One job each.** `pai-hear` turns sound into words. `pai-speak` turns words into sound. `pai-sound` owns the hardware.
  None of them says whether a line was for the lamp, whether it is answered, or what is said.
- **One writer for each topic,** so any of them can be started, stopped and tested alone.
- **No switch, and no rule that holds, drops or changes a person's line or the lamp's answer.** Where a case seems to
  need one, a fact is missing: ask the PM.

## `pai-speak`: words into sound

It says what it is given, at once, stops when told, and tells what was heard.

| It reads | For |
|---|---|
| `speak/say` (it serves it; `pai-act` asks, and `pai-mind` with the words of a talk `pai-act` gave its turn; nobody else may) | The words: a line, a talk in pieces as they are written, with marks, or a recording by its file. What a skill, a paired computer, set-up, the eyes or the app has to say comes through `pai-act` |
| `gate/hold`, scope `speak` or `all` | The gate says no: it ends its words and takes none |
| `gate/senses` | The senses are shut: it begins nothing (`shut`). Shut by a fault alone (`controls_gone`, `unknown`), what sounds goes to its end |
| `gate/muted` | A person shut them, by the slide, a mute or "go to sleep": it also ends what it says, whoever's words they are, and stays silent until a gate says otherwise, also while a fault shuts the senses |
| `act/request`, a stop, from `pai-gate` | Somebody said or pressed stop, or laid a hand on its head while it speaks: it ends its words |
| `hearing/turn` | Somebody begins a line: the connection to its voice is opened, and from then on it is silent, until it is known what the line was. A line without words was nothing, and it goes on |
| `call/verdict` | Whom that line was for. For the lamp: its words are over, and the mind answers; until that is heard it thinks. For somebody else: it goes on where it stopped |
| `mind/decision` | A line that gets no words: it thinks no longer |
| `speaker/played` | How much was really heard, and when, and how loud the next moments are (0.291) |
| `relay/near`, from `pai-cloud` alone | Where the relay has a nearer server for the voice (contract 0.309, below) |
| The kept voice and language (setup) | Whose voice it is. A change is taken at the next talk |

| It says | What |
|---|---|
| `speaker/play` | The sound, and "drop the rest" |
| `voice/say`'s feedback and result, `robot/outcome` and `act/progress` with `who: voice` | Each ask ends once: whole, or cut, by whom, and how much was heard |
| `voice/line` | A line said as written as it begins, a talk once it is over |
| `voice/phrase` | Where each marked phrase sounds |
| `voice/saying` | Each piece of its words before it sounds, and where it lies in the ask's sound, in the samples `speaker/played` counts (0.292). By it `pai-stop` and `pai-name` know the lamp's own "stop" and "Hey Lamp" |
| `voice/state` | `listening`, `thinking`, `speaking` or `resting`. Listening: somebody says a line that is known to be for the lamp. Thinking: that line is over, and nobody has heard its answer yet. Whether anybody at all is heard is on `hearing/turn` |

**What ends its words:** a withdrawal by `pai-act`, the gate, or somebody who says something to the lamp over them, a "wait" too. Each
end names which. **What only silences them:** a noise, a word to somebody else, or a sound that may be a stop
(`gate/hold`, `maybe_stop`), also over an answer somebody asked for, as that is what they would stop. It goes on from the sample where it stopped, and after a sound that may be a stop only once the gate says so. An answer that hadn't begun waits in the same
way, so nobody who only paused is talked over. With no hearing or no mind there to say what a line was, it goes on.
**What never does:** the line they answer. Words belong to their ask, not to a turn, so nothing around a line can hold
them or let them run out.

**Talking over it** is speech that isn't the lamp's own. What the canceller leaves of the lamp's voice looks like a
person to a speech detector ([echo-evidence.md](echo-evidence.md)), so without that fact the lamp would cut itself off.
`pai-sound` alone sees both sides. It says it with the sound, and `hearing/turn` carries it. Where it can't tell, it
says "not known", and that begins no line: nobody has been heard for sure.
Whether a person's words were meant for the lamp nobody knows yet: they end its words as today, and the brain decides
what comes now.

**One talk sounds at a time.** Which one is `pai-act`'s to say: it gives the voice's turn. A second ask while one
sounds is refused as `busy`, unless its asker said how long it may wait, as people's programs do today
(`expires_in_ms`). An answer says it too, by when it must begin (`start_before_us`), and goes before the lines that wait
with it: somebody who asked isn't left without one because a timer's line sounds just then. What waits begins when the
voice is free and nobody talks, and the asker is told `begun` and one end,
or that its own time ran out.

**What the lamp had to say of its own, and hadn't begun,** ends as somebody's line turns out to be for it, like an answer
it hadn't begun. The mind's ask says that it answers nobody (`answers: false`). Before 26 Dec it was said between the
line and its answer, which then waited for it: 15 of 180 answers on the test lamp, 1 to 11 s each. Its asker reads that
it wasn't heard. A line somebody is owed, a timer's or a program's, stays as it was: it is said once nobody talks, or
after the answer if that was asked by then.

**A piece that comes late** leaves a pause, as the sentence before it has ended. If the talk's writer is gone, its end
is told as failed.

**The relay's nearer server:** while `pai-cloud` names one, the lamp's own voice is asked there, in the same voice and
model. When a sentence can't begin there, the same voice makes it at the relay's own address, and nobody is told that
a voice was given up. One that breaks off loses that sentence, as at any address, and the rest of the answer is made
at the relay's own. A server that failed is left alone until the relay has been asked again; a refusal of the ask
itself, such as a 429, is no failure of the server. A voice of the person's own never goes there
(`setting::with_nearer`).

### When there is no answer

A person never sits before a silent lamp. The words are the lamp's own few lines (`pai_msgs::trouble`, in its owner's
language), said once, as an answer to the line:

| What fails | Who says it | What |
|---|---|---|
| The model refuses, gives no answer in time, or fails before a word | `pai-mind` | "My thoughts are slow just now", or that it can't reach the internet, by `robot/online` |
| The same, and the lamp's account is signed out (`self.signed_out_since_us`, 0.343) | `pai-mind` | that it is, and that it has to be set up again in the app |
| The service's limit | `pai-mind` | that it is reached, and when it ends if the service says so |
| The model breaks off in its answer | `pai-mind` | the half sentence ends, then that it couldn't answer |
| The words can't be made into sound | `pai-mind`, once `robot/outcome` says `failed` | one of those same lines, whose sound `pai-speak` keeps |
| The internet is back, after the lamp said it was away | `pai-mind` | that it is back, if somebody is in view and nobody said anything since |
| No mind is there | `pai-act` ([act.md](act.md#with-no-mind)) | one of those lines, to who called it |
| Words of self-harm, with any of these | the same two | the line with a place to turn, in place of all others |

**`pai-speak` keeps the sound of these lines** (`keep.rs`, `--kept DIR`), of the line with a place to turn, and of what set-up says
with no Wi-Fi or as the lamp goes off (`pai_msgs::setup_lines`). It makes them itself, in the lamp's voice and language, while nothing is said: as it starts, and whenever a voice has just said
something whole, if one is missing. An ask that comes ends the making. A part whose sound is kept in the voice that
speaks now sounds at once, with nobody asked. One kept in an older voice is used only when no voice can make it. An answer that
says it is words (JSON or text) is no sound, whatever its status and whichever the service: it is never heard or kept, and the next
voice speaks. A lamp
that has never reached its voice's service has none of them, and stays silent. A factory reset removes
them, as the voice may be a person's own.

While `pai-voice` runs it says all this itself, as before, and neither of the two does.

**What is said word for word is said in the lamp's language** (`msgs/src/word_for_word.rs`). A skill, the body and the mind have such lines in English: turning off ("Please do not unplug yet."), the air that reads like smoke, a hand on its head, standing up for the first time, and what a timer or a reminder begins with when no model answers, the person's own words after it. **Each asks for it in the language that is set by then,** by the one table; whoever asks knows that it is such a line. `pai-speak` says what it is given: a model may write "Aw, thank you." too, to somebody who speaks English with a Vietnamese lamp. The whole lines and the two beginnings are kept as sound, as those above: with no internet a timer is still told by "Your timer is done.", if not by what it was for. The rest is told once the internet is back, and not before: `pai-mind` knows how much was heard.

### It must sound as it does now

These are taken over as they are, with their code:

| | Today |
|---|---|
| The service, the model, the voice and the speed | as in the voice's own settings on the lamp; the second model and the voice on the lamp (`pai-phonon`) when the first can't be reached |
| What is asked | one request a sentence, cut at the same places, with the act's own words in brackets (`[whispers]`), and the feeling that lasts (0.337) |
| The sound | 24 kHz, one channel, 16 bits, twice as loud as it comes, clipped at full scale (`GAIN` in `net/tts.rs`) |
| Where a reply begins | the same amount of sound in hand first (`--playout-start-ms 350`) |

**How it is proved, without ears:** the same words go through the old and the new program, with a stand-in service that
answers with kept sound. The requests must be the same byte for byte, and so must the samples that reach the speaker.
The product owner hears it after that, not before.

## `pai-hear`: sound into words

Hear 2 writes it. What the others need from it:

| It reads | For |
|---|---|
| `mic2/audio` | The sound, with the lamp's own voice taken out |
| `gate/senses` | Shut means no sound is taken in and no line is open |
| `call/verdict` | Which reader a line gets (Deepgram once it is for the lamp, Parakeet before) |

| It says | What |
|---|---|
| `hearing/turn` | Somebody began, pauses, ended; `own` when the sound was the lamp's own |
| `hearing/line` | The words so far, and whole, and whose voice it was. Who was in view then (`who`, `face`, `faced`) `pai-world` joins to it; whether it was called is on `call/verdict` alone |
| `voice/stt` | Which reader had the line, and for how long |

While it runs beside the old one, its two topics have names of their own (`hear2/turn`, `hear2/line`), as a topic has
one writer. The lines of both are compared on the same sound.

## `pai-sound`: the hardware

Echo writes it. It has microphone 2, the speaker and the canceller between them, because the canceller needs both on
one clock. The crate `pai-audio` holds that already. Microphone 1 stays with `pai-ears`.

| It reads | It says |
|---|---|
| `speaker/play` | `mic2/audio`, as today, and in its header `own`: whether the sound was the lamp's own (`EchoProcessor::evidence`) |
| `gate/senses`: while it is shut the microphone is closed, not only silent | `mic2/over_voice`: the same sound with a person who talks over the lamp kept in it, for `pai-stop` and `pai-name` alone. Only if the lamp's recordings agree |
| | `speaker/played` |
| `volume/call` (it serves it: the volume is the hardware's) | |

It plays what it is given. It knows nothing of words, lines or talks, asks nobody's leave, and never decides whether
something may be said.

## The way to the speaker: two new topics

Today the sound goes from one process of `pai-voice` to another, and no other program can see it. Both topics are
private: the sound is the lamp's words. And each has one writer, which its readers check (`WRITERS`): `pai-speak.service`
for the first, or any program could speak as the lamp, and `pai-sound.service` for the second. The messages are
`pai_msgs::SpeakerPlay` and `pai_msgs::SpeakerPlayed` ([contract 0.252](contract/0.252.md)).

**`speaker/play`**: event; `pai-speak` writes, `pai-sound` reads. Sound as the microphones' is sent (a header, a
line end, the samples), always 24 kHz, one channel, 16 bits, 20 ms a block. The header says:

| Field | |
|---|---|
| `of` | The ask whose sound it is |
| `from` | How many samples of that ask came before this block. For a block lost on the way silence of its length is played, so that all after it sounds at its time |
| `last` | Nothing more comes of it. With `from` it says how long the ask was, so a lost end is known too |
| `drop` | No sound with it: what is still in hand of `of` is not played, nor any block of it that arrives later. Without an `of`: everything. A `pai-speak` that starts says that first, until it is answered: one that died in a sentence left it without an end, and all that came after would wait behind it |

**`speaker/played`**: event, about every 20 ms while it sounds; `pai-sound` writes, `pai-speak`, `pai-hear`, `pai-stop`,
`pai-expression` and `pai-world` read.

| Field | |
|---|---|
| `of` | The ask. Without one only as the answer to a drop of everything |
| `from`, `to` | Which of its samples these were |
| `start_us`, `end_us` | When they sounded, on the lamp's clock, from how much the card still had to play. When the sound leaves the loudspeaker has never been measured |
| `level` | How loud, 0 to 1, for the ring and the body |
| `coming` | How loud it goes on right after `end_us`, one level for each 20 ms, up to ten, as far as `pai-sound` has the sound in hand: a head needs a moment to get to a word. A `dropped` takes them back |
| `ended` | Once an ask is over: `whole` when every sample sounded, `dropped`, or `failed`, a gap included |

- **A lost message can't keep the lamp talking.** Each piece goes once, as the bus says whether it arrived. What
  `speaker/played` told last holds for 200 ms, and it tells more all the while something sounds. Only once it holds no
  longer and the ask has no end, `pai-speak` says its newest (a piece, `last` or `drop`) again, and `pai-sound` answers each of them with `ended` again. An ask it
  knows nothing of, as after a start of its own, it ends as `failed`. When `pai-speak` starts, it says `drop` for
  everything first.

- **It is what was heard.** `voice/line`, `voice/phrase`, the words a cut answer got to, and what `pai-stop` takes for
  the lamp's own word all follow from it, and none is an estimate from when the words were written.
- **`pai-speak` keeps the sound that is ahead,** and hands over only a little at a time, so that a stop has little to
  drop: at least 100 ms, so that a busy moment makes no gap in a word. A drop takes that back too, and the card itself
  holds at most 40 ms.
- **`voice/playout` is the same fact with a number the old voice gave.** Its readers (`pai-expression`, `pai-stop`,
  `pai-world`) move to `speaker/played`, and it goes. `pai-stop` and `pai-name` read both (0.292).
- **Its own sounds with no words**, "hm?" and the breath it falls asleep with, are acts of the library (0.304):
  `pai-mood` asks for one as a hand taps the head, is about to put the lamp to sleep or wakes it, and `pai-act` has `pai-speak`
  make its sound (`sound`). They are no speech, and any words end them.
- **Other sounds** go the same way, through `pai-speak`: a recording, a paired computer's sound, the self-test's tone.
  A skill's, a computer's and set-up's are asked of `pai-act` as a talk with `args.file`, and take the voice's turn as words do.

## What else the old voice does

It writes 41 topics, and reads some that nobody else does. Those above are the ones that hear and speak. The rest needs
another home before it can be deleted. A name in brackets is who does it. The picks of the last rows are from the
programs' pages; each reader's code is read before its topic goes.

| What | Where |
|---|---|
| Words of self-harm: the check (`care_line.rs`), `care` and `harm` on a line, `voice/care` | `pai-mind`, which has the same words. **There and tested before the old voice goes.** (Brain Loop) |
| `voice/mute`: the button, the head, the app and a paired computer mute the lamp and lift it | `gate/mute`, which is in the contract and not in the code. The askers move to it, and the kept record with them, so that a lamp muted today stays muted. (Quiet 2) |
| `voice/privacy`, `voice/camera_permit` | `gate/senses`, from `pai-gate.service` ([brain-v3-contract.md](brain-v3-contract.md)). `pai-bridge` changes the sender it trusts in the same build; until then it counts silence as closed |
| Lines nobody said aloud (typed, a touch, a paired computer): `chat/in`, `attachments/arrived`, `devices/answer`; and `chat/out`, `devices/ask` | Straight to `pai-mind`, with no voice between. (Builder 2b) |
| `apps/triggers`, `apps/trigger`, `apps/took`, `apps/help`: a program's phrase, and how it is used | `pai-mind`: there, with the voice's part out (`start_app`, `app_help`, contract [0.303](contract/0.303.md), `third/program-phrases`) |
| `apps/context`, `apps/said`: a program's live line, what it said aloud | `pai-mind`, beside the programs' tools it has already |
| `speaker/audio`: a paired computer's sound | `pai-speak`, with its ask on the socket |
| `selftest/speaker/request`, `selftest/speaker` | `pai-speak` |
| `voice/now` | `pai-speak`, as the old voice did: which line of a person's is answered or owed an answer, from when it is settled that it was said to the lamp until that answer is over. `pai-mind` takes an answer for lost when nobody says so. By another `boot` on it `pai-act` knows that the voice began again |
| `voice/progress`, `voice/timing`, `voice/activity`, `voice/sound`, `voice/level`, `light/reached` | `pai-light` and `pai-expression`, from `hearing/turn`, `voice/state` and `speaker/played` |
| `voice/said`, `voice/sentence`, `voice/playout` | `voice/saying` and `speaker/played`: what is said, where, and how much of it was heard |
| `voice/heard` | Its readers read `hearing/line` (contract 0.290), and `pai-skills` tells it to the skills. For released programs `pai-bridge` makes the old message from it (the laptop team) |
| `voice/state`, `voice/line` | Stay, with today's fields, and all four words of `voice/state`: `pai-speak` knows both the line and its answer |
| `voice/turn` | Goes: `call/verdict` says whether a line was the lamp's, and its readers read that (contract 0.290) |
| `voice/exchange`, `voice/decision` | Go: they tell of the old brain. `mind/decision` tells of the new one |
| `voice/turn_record` | Goes: it is off on every lamp |
| `voice/turn_time` | `pai-cloud` works it out from `hearing/line` and `speaker/played` |
| `voice/link` | Goes: each program says on `diagnostics` whether its own service answers. `pai-mind` goes by `robot/online` |
| `consent/state`, `voice/set` | `pai-setup settings`, which runs as root and keeps the files they are read from (moved, 26 Dec) |
| `room/state` | Goes: `pai-world` judges `world/state`'s `room` itself, from `hearing/line` and `call/verdict` (contract 0.290) |
| `memory/rules` | `pai-memory` |
| `reports/request` | `pai-act`, which writes it already |
| `account/state`, `update/status` | Read by `pai-mind`, which words what they tell |
| `skills/tools` | `pai-hear`, for the names that speech to text listens for |
| `ears/level` | `pai-hear`, which says how loud a line was over the room (`sound.over_room_db`), as long as the mind's question uses it |
| `name/step` | Goes: only the old voice's own judging needs it |

This table is from the pages of the programs ([programs](programs/README.md)); each reader is checked in the code before
its topic goes.

## When the old voice may go

Every row needs a head that is on the lamp. Then `pai-voice` is deleted, not before (the PM, 26 Dec 2026, #12964). "In" is
the first build that has it. The state of 26 December, 17:15, 7 being `first/build-7-l`,
which isn't on the lamp yet; what isn't here and turns out to be missing gets a row.

| What | Head | In | Who |
|---|---|---|---|
| Skills that fit the moment: water, stretching, the morning's agenda | `third/skills-by-the-moment` `0f8b726338` | no | Builder 3 |
| What was set for a time: "every weekday at half past eight" | `playground-rooms/schedule-due` `e14d1d1fef`, on HOLD | no | Rooms 16 |
| "Make me a skill that …"; skills typed or uploaded in the app | `customize/skill-pages` `62caede552` | 6 | Customize |
| A skill's own words, like "movie time"; a program's phrase, its live line | `third/program-phrases` `f5a7ff37db` | 6-b | Builder 3 |
| Any skill on or off, by voice | `third/turn-skills` `ea3608221e` | 6-b | Builder 3 |
| Mail and calendar: reading them; "send it", "put it in my calendar" | `second/agent-asks` `8816a19bb9`; the writing: none pushed | no | Builder 2b |
| "Go to sleep"; mute from the button, the head, the app or a computer; the slide puts it to sleep and wakes it | `quiet-2/slide-is-sleep` `6e68778049` over `quiet-2/gate-owns-it` | 7 | Quiet 2 |
| The night's work on its memory | `b2/night-in-learn-6` `f073be44f8` | 7 | Builder #2 |
| "Forget everything about me" | `stage/forget-me` `080ec3e4be` | 6 | Stage |
| The town set in the app | `13d56335e1` | 6-a | Look-up |
| Who the owner of a new lamp is | none known here | no | Welcome |
| The yeses to camera and memory, and the settings | `bus/joined-5` `e5530bbb83` | 6-b | Bus |
| A hand on its head stops its talk | `hearing-dec-22/three-on-4m` `69c7133eb5` | 7 | Hearing |
| Its own words are no name and no "stop" | `hearing-dec-22/speak-starts` `525b5125bc` | 7 | Hearing |
| Drawing the ring, the eye that opens at a start, its two warnings, offline | `light/in-the-product` `62fa52780e` | 7 | Light |
| Its head and lights know that it listens or thinks | `light/on-trial-2` `dad6aa227b` | 7 | Light |
| What it says when something fails; `robot/online` | `brain-loop/never-silent-trial` `a89e9f07a2` | 7 | Brain Loop |
| What it needs when its body is stuck | none yet | no | Arena |
| What other programs have it say: setup, a computer, a skill | `mirror/one-door-6` `1d92c8a3f7` | 7 | Mirror PM |
| The same for the camera's promise, the app's page and its trial of a voice; the body asks for no line, its own words are told to the mind (0.321) | `hearing-dec-22/their-lines-through-act` | no | Hearing, Bus |
| "Speak Spanish", "use another voice": hearing in that language | `radio/hears-the-set-language` `670455030e` | 7 | Radio |
| "Hm?" to a tap, the sounds of falling asleep and waking | `touch/sounds-of-touch` `d5746e551f` | no | Touch; as acts, a new head comes |
| "Shall I remember you?" | `welcome/photo-question-3` `6428ce3070` | no | Welcome |
| "I'm updating" | `tests-9674/updates-by-act-6a` `6187c0c8cf` | no | tests-9674 |
| An update waits for the end of a talk | `world/update-waits-for-the-talk` `3984ec33a4` | 6 | World, and Hearing in the swap |
| A paired computer's turn (`turn.start`) | `hear-2/own-key-over-6` `408401f7ae`; `pai-control`'s half with Mirror PM | 7 | Hear 2, Mirror PM |
| A person's own key for speech to text | `hear-2/own-key-over-6` `408401f7ae` | 7 | Hear 2 |
| The nearest server, in all three programs | `bench-m2/near-with-own-key` `ec38eb5b6e`, joined as `ef46be02d7` | 7 | Bench M2 |
| The self-test of the loudspeaker (`pai-selftest` → `pai-sound`) | `echo/speaker-check-in-sound` `d03ff5da1c` | 7 | Echo |
| The end-of-turn model's own place; the three programs and `pai-stop` in the product; the move from the old system | `hearing-dec-22/three-in-the-product` | last | Hearing |
| A `pai-speak` that dies in mid-sentence | `hearing-dec-22/speak-starts` `525b5125bc` | 7 | Hearing |
| "Stop" with no mind there; "wait" | `fourth/stop-over-6b` `e54cf02755`; "wait" `df2ba54483` | "stop" 6, "wait" 7 | Builder 4 |
| No program is given up on, and a missing one is told | `bus/joined-5` `e5530bbb83` | 6-b | Bus |
| Its own voice begins no line; the volume's folder | `hearing-dec-22/not-known-is-nobody` `468522361e` | 7 | Hearing |
| Every word whole; is there a person in the sound | `hear-2/three-on-6` `ed9c3631f6` | 7 | Hear 2, Sounds |
| A line is one voice's words: the radio beside somebody, a second person | `hear-2/whose-voice` `c9a815aed1`, `radio/heard-beside-2` `20368996c5` | a second person 7, the radio no | Hear 2, Radio |
| Who said a line (`who`, `face`, `faced`), so that nothing personal is kept while nobody is known | contract 0.351 | 7 | World |
| What people's own programs read: `voice/heard`, `voice/said`, `voice/mute`, `room/state`, the camera's picture | `blue/bridge-joined` `3532199b77` | 7 | the laptop team |
| What people's own programs have it say | `46713df917` | 7 | the laptop team |
| The half hour after somebody said that they are in need: no greeting, no news, no words of a skill or a program that nobody asked for | `brain-loop/in-need-holds` `51dce3377c`, over 0.339 | no | Brain Loop |
| "Forget everything about me" also takes the logs the lamp kept past a restart (`/var/lib/pai-journal`: setup's, the last two boots', a fault's last lines) | none yet | no | Stage |
| Those logs end an hour after the first talk, by setup's own record; the last lines of a hearing, a mind or a voice that failed are kept | `hearing-dec-22/logs-without-the-old-voice` | no | Hearing |
| A mute ends what sounds, whoever's words they are, and nothing begins; a microphone that can't hear is no writer | `hearing-dec-22/muted-before-it-sounds` `adc95e4b17` | 7 | Hearing |
| The connection to its voice is open before the first words | `hearing-dec-22/voice-ready-early` `0bc56874e4` | 7 | Hearing |
| How a feeling sounds, in its sentence | `hearing-dec-22/feeling-on-every-sentence` `200d0a4363` | no | Mood 2, Hearing |
| Its account was signed out (`account/state`): a fact of the world, and one more reason in "never silent" | `704da245b4` | 7 | World, Brain Loop |
| "Keep the light on", as a rule of the room that `light-out` reads (`memory/rules`) | none yet; `pai-memory` says it | no | Builder #2 |
| The body keeps still beside somebody after words of self-harm: the talk asks `pai-act` for stillness, and nobody else gets the body meanwhile | none yet | no | Brain Loop, Bus |
| How long its answers take, in the reports: `pai-cloud` works it out from `hearing/line` and `speaker/played` | none yet | last of all | Bus |
| A program's note doesn't cut the lamp's answer, and after "good night" it sleeps | none yet over `quiet-2/gate-owns-it` | no | Quiet 2 |
| `pai-skills` without the old voice's code | none yet; due Sunday, 27 December, 12:00 | no | Customize |

**How the last rows were found:** `os/tools/no-orphans/orphans.py`, run on this branch without the old voice's crate. 32 names then
have no reader or no writer. Most are in the rows above, or go with the old voice because their readers have another
source; the last rows but one are facts that nobody would have carried on.

Not coming back on purpose: what somebody writes to it in the app (`chat/in`; it is switched off in the product), the daily count of what it cost, the fixed first walk through what it can do, the desk's height and
the water bottle, talks saved to the account, and the old checks of finished words.

## The order

1. This page is read.
2. The two topics, with their messages. Then `pai-speak` and `pai-sound` can be written at the same time, each against
   a stand-in of the other.
3. `pai-speak` against the stand-in, compared with the old voice as above. For that it serves the ask under a name of
   its own, `speak/say`.
4. `pai-sound` on the test lamp, alone, with the old voice stopped.
5. Long answers with nobody in the room, counted: the lamp never cuts itself off.
6. One program of a person's that does all it can do today (speaks, starts by its phrase, has a live line, is known
   by what it said, hears and sees) runs on the new parts. The laptop team writes it.
7. All three in the old one's place, on recordings of this week's nights, then on the lamp.
