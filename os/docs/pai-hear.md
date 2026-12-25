# `pai-hear`: sound into words

A page before the code. Nothing here is built yet. It replaces the hearing half of `pai-voice`, and runs
beside it until both have been compared on the same sound. The topics between it, `pai-speak` and `pai-sound` are on
Hearing's page (`hear-and-speak.md`, branch `hearing-dec-22/speak-page`); this one says what goes on inside.

## Its one job

It says that somebody began to speak, what they have said so far, and when they ended, with the words.

It never says whether a line was for the lamp, never holds, drops or changes a line, never cuts the
lamp's voice, and has no switch. A line with no words is said as one with no words.

## What it reads

| Topic | From | For |
|---|---|---|
| `mic2/audio` | `pai-voice` today, `pai-sound` later | the sound, with the lamp's own voice taken out, and with each block whether what is left was the lamp's own (`own`: yes, no or not known, from `EchoProcessor::evidence`) |
| `gate/senses` | `pai-gate` | shut, or not said for 3 s: it takes nothing in, ends its open line without words, and forgets the sound it holds |
| `call/verdict` | `pai-mind` | a line called, or a talk going on: which speech to text hears it (below); and that it has a second reading's words |
| `call/pause` | `pai-mind` | whether the person has finished (hear-m2's contract, not joined yet) |
| `act/library`, `skills/tools` | `pai-act`, `pai-skills` | the names speech to text is told to listen for |

## What it says

| Topic | When |
|---|---|
| `hearing/turn` | each 100 ms while a line is open, and once as it ends, with `own` as the sound's blocks have it. It is carried on, not judged: the turn opens either way, and `pai-speak` ends its words for none that was the lamp's own |
| `hearing/line` | as it opens, each time its words so far grow, at a pause (`until_us`), once final, and once more when it was read again (below) |
| `voice/stt` | as each speech to text opens and closes |
| `diagnostics` | that it runs, and what is wrong |

While it runs beside the old one it says the first two as `hear2/turn` and `hear2/line`, the same types. Nobody
acts on those; only the comparison reads them.

## Each field of a line

| Field | Whose | Today |
|---|---|---|
| `line`, `final`, `start_us`, `words`, `words_unknown`, `until_us` | `pai-hear` | `pai-voice` |
| `sound.for_ms`, `sound.heard_by`, `sound.early`, `sound.voice` | `pai-hear` | `pai-voice` |
| `sound.over_room_db` | whoever needs it, from `ears/level` | `pai-voice` copies it |
| `called` | `pai-mind`, on `call/verdict`. `pai-hear` always says "not called" | `pai-voice` |
| `who`, `face`, `faced` | `pai-world`, which has the faces and their times | `pai-voice` joins them |
| `care`, `harm` | **open**, see below | `pai-voice`, by a list of phrases |
| `cut_answer` | goes: the mind knows which answer was cut, from `pai-speak` | `pai-voice` |
| `opened` | `person` always. A touch, a typed line and a computer's aren't sound, and go to the mind by their own way | `pai-voice` |

## How a line goes

1. **It begins** when the speech detector hears speech, and takes the 300 ms before that along.
2. **Speech to text** gets the sound as it comes. The room's lines go to Parakeet, a talk's lines to Nova
   (the product owner's split). A room's line that is called is read again whole by Nova (contract 0.265).
3. **At a pause** it asks speech to text for what it has, and says it with `until_us` once speech to text
   has listened that far.
4. **It ends** when the mind says the person has finished. With no answer from the mind, Smart Turn's
   judgement of the sound ends it, or the longest quiet does.
5. **Its words** are said on the final line as soon as they are there. **Each line stands for itself:** a
   later line never waits for an earlier one's words.
6. **The live reading failed:** the line's own sound, which `pai-hear` still has, is read whole in one request.
   If that fails too, the line is final with `words_unknown`. The next line opens a new connection.

## The second reading, and how the mind gets it

Today the voice brings the better words on `mind/hear`, with `again` or `none_heard`, and the mind waits for them
(0.153, 0.232). `pai-hear` says them on `hearing/line`, where the first ones were:

| The final line says | It means |
|---|---|
| no `again` | these are the words. Nothing follows |
| `again: coming` | the line was called and is being read again. These are the first reading's words, if it had any |
| `again: better` | the same line once more, with the second reading's words, which count |
| `again: none` | the same line once more, with no words: it was read whole and there were none in it, as with a click the first reader made a word of |
| `again: not_read` | the same line once more, with the first words: the second reading failed, so they are all there is |

- **Every `coming` has one of the last three.** So the mind waits for a message, not for a time.
- **It can't be lost for good:** an event may be ([bus.md](bus.md)), so `pai-hear` says how it went again every
  100 ms, by itself, long after the line and its turn have ended and whether or not anybody speaks again, until the
  mind's `call/verdict` on that line says `again: had`, as `pai-speak` does with `drop`.
  If `pai-hear` itself goes, the bus says that its writer is gone, and the mind answers the words it has.
- **A line called after it was final** is said again with `coming`, then with how it went.
- **Whether to wait is the mind's to say:** it has the first words at once, and can begin to think with them.
- **The mind reads both ways:** `mind/hear` from the old voice, and `again` on `hearing/line`, which nobody says there
  before the change-over. It says `had` once the line is settled and how it went is handed to who answers. A mind that
  began since judges the line by the better words.
- **Said again is not said twice:** the line and its verdict come more than once. `pai-mind` answers the line once.
  `pai-world`, `pai-tasks`, `pai-act` and the thinking pass over a verdict with `again`: it tells of an older call.
  The thinking tells its model nothing of `again`, and `pai-memory` opens no older line by it.
- **`pai-hear` stopped before a reading was over:** it shows itself on `hearing/line` between lines too, so
  `pai-mind` sees that who wrote `coming` is gone. The line is then answered by its first words, as with `not_read`.
  World counts nobody as speaking, `pai-tasks` dates no "yes" later, and words of harm are answered once. A forget
  since the line lets go of its better words too.

**The words speech to text is told to listen for** are the lamp's name and its acts' names, as many as the service takes
(100), and the journal says how many it had no room for.

**The sound after a mute.** The live connection is cut, and what still waited to go out is thrown away, in the program and
in the system's own buffer. A line that was over before the mute and is being read whole at that moment is given up too, but
what the system had already taken of that one request may still go out.

## What is taken over as it is

| Part | From |
|---|---|
| The speech detector | `sonora-agc2`, the version `pai-voice` pins |
| Smart Turn, in its own process | `pai-turn-end-wire`, `pai-turn-end` |
| Deepgram's and Parakeet's stream, and the one-request reading | `voice/src/second_provider/net/stt.rs`, `stt_upload.rs`, without their switches |
| Whose voice it was | `pai-same-voice` |

## Open

1. **Words of self-harm.** Today `pai-voice` finds them by a list of phrases, marks the line, and the mind
   answers at once with care. This must never be missed by the change-over. The mind has the same words at the same
   moment, so the check can move there as it is. **It has to be in the mind and tested before the old voice goes.**
   With `pai-mind` down or starting, nobody would check, and nobody would say the line with a place to turn. Today the
   voice does. So a program that runs without the mind needs the same check and that line, already recorded. The one
   that says the one line when the brain is gone has both, with the brain's own check: one check, used in two places
   (the PM, 26 Dec).
2. **The lamp's own words heard back.** `pai-voice` compares a line with what it is saying and drops it. `pai-hear` drops
   nothing. The mind knows what the lamp was saying and when; is that enough for it to know its own words?

## The comparison

The same recordings through both: every line a person said, how many each opened, how many words were right, when the
first word came and when the line was final. As good or better in each, on all of this week's nights, before anything
is deleted. Beside it, long answers with nobody in the room: how many turns opened, and how many of them said `own`.
