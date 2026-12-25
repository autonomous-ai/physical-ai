# Hearing and speaking, written new

For the builders of `pai-hear`, `pai-speak` and the sound card's own program. It says what each of them reads and says,
so that the three can be written side by side. When they do what this page says, `pai-voice` is deleted (the PM,
25 Dec 2026, #12964). Nothing here is built yet.

```
 microphone 2 ─▶ pai-sound ── mic2/audio ─▶ pai-hear ── hearing/turn, hearing/line ─▶ pai-mind, pai-world, …
                  ▲     │                      ▲
     speaker ◀────┘     └── speaker/played ────┤
                  ▲               │            │
            speaker/play          ▼            │
                  └────────── pai-speak ◀── voice/say ── pai-act
                                  └─ voice/phrase, voice/sentence, voice/line, voice/state, robot/outcome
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
| `voice/say` (it serves it; `pai-act` asks) | The words: a line, or a talk in pieces as they are written, with marks |
| `gate/hold`, scope `speak` or `all` | The gate says no: it ends its words and takes none |
| `act/request`, a stop, from `pai-gate` | Somebody said or pressed stop: it ends its words |
| `hearing/turn` | Somebody talks over it: it ends its words |
| `speaker/played` | How much was really heard, and when |
| `/run/pai-say/say.sock`, with its protocol as it is | People's own programs, which speak through the SDK's `voice/say`, and `pai-seen`: they need no change |
| The kept voice and language (setup) | Whose voice it is. A change is taken at the next talk |

| It says | What |
|---|---|
| `speaker/play` | The sound, and "drop the rest" |
| `voice/say`'s feedback and result, `robot/outcome` and `act/progress` with `who: voice` | Each ask ends once: whole, or cut, by whom, and how much was heard |
| `voice/said`, `voice/line` | The words as they begin, and the line once it is over |
| `voice/sentence`, `voice/phrase` | Where each sentence and each marked phrase sounds |
| `voice/state` | `speaking` or `resting`, and nothing else: whether somebody is heard is on `hearing/turn` |

**What ends its words:** a withdrawal by `pai-act`, the gate, or somebody who talks over them. Each end names which.
At a stop the sound card has dropped the sound by itself already; `pai-speak` ends the ask.
**What never does:** the line they answer. Words belong to their ask, not to a turn, so nothing around a line can hold
them or let them run out.

**Talking over it** is any speech `pai-hear` opens a turn for while the lamp sounds. Whether it was meant for the lamp
nobody knows yet, so it ends the words as today, and the brain decides what comes now: go on, answer, or stay quiet.

**One talk sounds at a time.** Which one is `pai-act`'s to say: it gives the voice's turn. A second ask while one
sounds is refused as `busy`, never kept back in here.

**A piece that comes late** leaves a pause, as the sentence before it has ended. If the talk's writer is gone, its end
is told as failed.

### It must sound as it does now

These are taken over as they are, with their code:

| | Today |
|---|---|
| The service, the model, the voice and the speed | as in the voice's own settings on the lamp; the second model and the voice on the lamp (`pai-phonon`) when the first can't be reached |
| What is asked | one request a sentence, cut at the same places, with the act's own words in brackets (`[whispers]`) |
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
| `speaker/played` | Whether the lamp sounds, and until when |
| `call/verdict` | Which reader a line gets (Deepgram once it is for the lamp, Parakeet before) |

| It says | What |
|---|---|
| `hearing/turn` | Somebody began, pauses, ended |
| `hearing/line` | The words so far, and whole, with who said them |
| `voice/stt` | Which reader had the line, and for how long |

While it runs beside the old one, its two topics have names of their own (`hear2/turn`, `hear2/line`), as a topic has
one writer. The lines of both are compared on the same sound.

## `pai-sound`: the hardware

Echo writes it. It has microphone 2, the speaker and the canceller between them, because the canceller needs both on
one clock. The crate `pai-audio` holds that already. Microphone 1 stays with `pai-ears`.

| It reads | It says |
|---|---|
| `speaker/play` | `mic2/audio`, as today |
| `gate/senses`: while it is shut the microphone is closed, not only silent | The same sound with a person who talks over the lamp kept in it, for `pai-stop` and `pai-name` |
| `act/request`, a stop, from `pai-gate`: it drops what sounds by itself, so that a stop never waits for a second program | `speaker/played` |
| `volume/call` (it serves it: the volume is the hardware's) | |

It plays what it is given. It knows nothing of words, lines or talks, asks nobody's leave, and never decides whether
something may be said.

## The way to the speaker: two new topics

Today the sound goes from one process of `pai-voice` to another, and no other program can see it. Both topics are
private: the sound is the lamp's words.

**`speaker/play`**: event; `pai-speak` writes, `pai-sound` reads. Sound as the microphones' is sent (`pai_msgs::Audio`,
24 kHz, 20 ms a block), with a header that says:

| Field | |
|---|---|
| `of` | The ask whose sound it is |
| `from` | How many samples of that ask came before this block. A block lost on the way is seen by it |
| `last` | Nothing more comes of it |
| `drop` | No sound with it: what is still in hand of `of` is not played |

**`speaker/played`**: event, about every 20 ms while it sounds; `pai-sound` writes, `pai-speak`, `pai-hear`, `pai-stop`,
`pai-expression` and `pai-world` read.

| Field | |
|---|---|
| `of` | The ask |
| `from`, `to` | Which of its samples these were |
| `start_us`, `end_us` | When they sounded, on the lamp's clock: the hardware's time, not when they were handed over |
| `level` | How loud, 0 to 1, for the ring and the body |
| `ended` | `whole` or `dropped`, on the last one of each ask |

- **It is what was heard.** `voice/line`, `voice/phrase`, the words a cut answer got to, and what `pai-stop` takes for
  the lamp's own word all follow from it, and none is an estimate from when the words were written.
- **`pai-speak` keeps the sound that is ahead,** and hands over only a little at a time, so that a stop has little to
  drop. A drop takes back what was handed over too.
- **`voice/playout` is the same fact with a number the old voice gave.** Its readers (`pai-expression`, `pai-stop`,
  `pai-world`) move to `speaker/played`, and it goes.
- **Other sounds** go the same way, through `pai-speak`: a recording, a paired computer's sound, the self-test's tone.
  They are asked on `voice/say` today, and they need the voice's turn as words do.

## What else the old voice does

It writes 41 topics. Those above are the ones that hear and speak. The rest needs another home before it can be deleted:

| What | Where |
|---|---|
| `voice/privacy`, `voice/camera_permit`, `voice/mute` | `gate/senses`, from `pai-gate.service`, which keeps the mute already ([brain-v3-contract.md](brain-v3-contract.md)). `pai-bridge` changes the sender it trusts in the same build; until then it counts silence as closed |
| `apps/triggers`, `apps/trigger`, `apps/context`, `apps/said`: a program's own phrase, its live line, and what it said aloud | `pai-mind`, beside the programs' tools it has already |
| `voice/now` | Nobody: an answer is an ask of `pai-act`'s, and it knows its own |
| `voice/care` | `pai-mind` |
| `voice/progress`, `voice/timing`, `voice/activity`, `voice/sound`, `voice/level`, `light/reached` | `pai-light` and `pai-expression`, from `hearing/turn`, `voice/state` and `speaker/played` |
| `voice/heard` | Its seven readers move to `hearing/line` |
| `voice/turn`, `voice/turn_record`, `voice/turn_time`, `voice/exchange`, `voice/decision`, `voice/link` | To be settled: most tell of the old brain |
| `chat/out`, `devices/ask`, `consent/state`, `memory/rules`, `room/state`, `reports/request`, `selftest/speaker` | To be settled, one owner each |

This table is from the pages of the programs ([programs](programs/README.md)); each reader is checked in the code before
its topic goes.

## The order

1. This page is read.
2. The two topics, with their messages. Then `pai-speak` and `pai-sound` can be written at the same time, each against
   a stand-in of the other.
3. `pai-speak` against the stand-in, compared with the old voice as above. For that it serves the ask under a name of
   its own, `speak/say`.
4. `pai-sound` on the test lamp, alone, with the old voice stopped.
5. One program of a person's that does all it can do today (speaks, starts by its phrase, has a live line, is known
   by what it said, hears and sees) runs on the new parts. The laptop team writes it.
6. All three in the old one's place, on recordings of this week's nights, then on the lamp.
