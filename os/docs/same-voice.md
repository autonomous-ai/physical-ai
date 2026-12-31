# The same voice (#829)

> The updater `lamp-update` keeps its original program name, paths and settings.

## Software V3

`pai-hear` asks `pai-same-voice` on `voices/whose` whether a voice matches
others heard recently. The [service](../crates/same-voice/src/whose.rs)
returns a temporary number, not a person's identity. `pai-hear` can put it
in `hearing/line` as `sound.voice`. A missing number means no comparison
was available. See [the current grouping method](#software-v3-grouping)
and the [voice path](voice-path.md).

> **Software V2 background.** The original service configuration below
> ran a worker under `pai-voice`. Software V3 runs `pai-same-voice` as
> its own service. The older model paths and flags belong to those builds.

Whether two things said to the lamp are the same voice. The question
comes from two people at the lamp: when B follows up on A's question
("And what about tomorrow?"), or A and B go on talking to each other after
the lamp answered, the earlier busy-room rule took anyone who speaks within
45 s of an answer as the conversation going on
([attention.md](attention.md)). A face turned to the lamp could not stand in
for it. On lamp-4ace on 15 October, 6 of the 9 answers let out because a
conversation was going on had nobody facing, all in one live exchange
([#829, 21:23](https://github.com/autonomous-ai/physical-ai/issues/829); its
evidence is with pull request #864, `docs/verification/two-people-20261015/`).

## What exists

`crates/same-voice` (`pai-same-voice`), built by the fourth builder on 15
October 2026: a library, a command to measure with, and since 16 October
a child of Software V2's voice service (below, “In the voice”).

- **The model since 29 December 2026:** its sister, `3dspeaker_speech_campplus_sv_zh_en_16k-common_advanced.onnx` (28,281,165 bytes, SHA-256
  `53cab20ba8f2eb2f6e2d89ecc18e88ef3222169b61b4419cbc13666744a4574b`), of the same build, licence and source, learnt on more people in two
  languages. Its print has 192 numbers. "The same people, another model" below has why. It is in our release `models-2026-12-29`, at
  `/opt/pai/same-voice/current/`.
- **The model until then,** still the old voice's: CAM++ from 3D-Speaker (Apache-2.0), as sherpa-onnx exports
  it (`3dspeaker_speech_campplus_sv_en_voxceleb_16k.onnx`, 29,596,978
  bytes, SHA-256
  `357a834f702b80161e5b981182c038e18553c1f2ca752ed6cec2052365d4129b`, from
  the `speaker-recongition-models` release of k2-fsa/sherpa-onnx). It has
  7.2 M weights and reports 0.73% EER on VoxCeleb1-O. It is not in the
  repository. Since 4 November `deploy/product/models.json` pins it, by
  that size and SHA-256, from our own release `models-2026-11-04` (with
  its licence, `3dspeaker_speech_campplus_sv_en_voxceleb_16k.LICENSE.txt`,
  beside it), at
  `/opt/pai/voice/current/3dspeaker_speech_campplus_sv_en_voxceleb_16k.onnx`,
  beside the voice's binary, so `lamp-update install` places it where
  missing ([install.md](install.md)). A round fetches models only with
  `LAMP_UPDATE_MODELS=on`, which the product's `lamp-update.service` sets
  since 4 November (this work's step 2), so a round fetches CAM++ where it is missing,
  checks it by size and SHA-256 and places it beside the voice in the
  voice's new folder ([updates.md](updates.md), "Models in the manifest").
  No round rewrites the updater's own unit, so a lamp already in a home
  gets the switch from `/etc/lampOS/models.env` instead, a signed,
  hash-pinned setting every build carries from updater 11, read by
  lamp-update when its environment doesn't set `LAMP_UPDATE_MODELS`; one
  set there, `off` included, wins.
  The voice reads the model only when `PAI_SAME_VOICE_MODEL` names it,
  which the product's `pai-voice.service` does at that path since
  4 November, with `PAI_SAME_VOICE_FOR=services` ("For the services
  only", below).
- **The front end:** 80 Kaldi filter banks a frame, computed in Rust as
  `torchaudio.compliance.kaldi.fbank` computes them with no dither, with
  the utterance's mean taken off each band, as 3D-Speaker does.
- **The run:** tract 0.23.8, pinned as in `pai-name`, with the number of
  frames left open, so a clip of any length runs.
- `pai-same-voice pairs MODEL.onnx LIST.tsv` prints the cosine of every
  pair of clips and how long each took.

## A number for each voice (`hearing/line`'s `sound.voice`, contract 0.215)

The earlier implementation held each print against those of the lines before it
(`crates/voice/src/voices_lately.rs`): it gets the number of the likest,
or, under `DIFFERENT_BELOW` against all of them, a new one. `pai-mind`'s judge of whom a line was for goes by it when
no face was seen saying the line. Nothing waits for it: a print that is not
back when the line's words are leaves the line without a number. The
prints are kept in memory only, for as many lines as `world/state` tells
of, and a mute or the camera shut lets them all go.

Counted off the lamp with this model on 25 December 2026: six computer
voices, ten lines each, 0.3 s of quiet and 1.5 s of speech, in 15 talks of
two voices taking turns (150 lines), as made and with a made-up room's echo
and noise added (three rounds). "Wrong" is a line with the number of the
other person.

| A number from | As made: none, wrong | With a room: none, wrong |
|---|---:|---:|
| `SAME_FROM` (0.70), none between the bars | 54, 0 | 121, 0 |
| `SERVICES_SAME_FROM` (0.55), none between the bars | 10, 0 | 52 to 70, 0 to 1 |
| **The likest, unless under `DIFFERENT_BELOW`** | 0, 10 | 0, 5 to 10 |

The wrong ones are the second person's of one or two talks, whose voice
passed for the first one's: such a talk is told as one person's, as it was
without a number. One person alone never got a second number (60 lines a
round). **Not measured:** people's own voices, and a lamp's microphone in a
room.

### Is this the voice that called (`against`)

A voice heard once has no number, so whoever calls the lamp for the first time can't be told apart from who speaks next.
An ask may therefore name something asked about before, `{of, against}`. The answer has `same`: how likely the two are one
voice, in hundredths, rounded down, against all other voices held and somebody new. It is a likeness and nothing else. Nothing
is kept for it: `against` names a print that is held as every line's is, and at mute all of them go.

Without `same`, `same_unknown` says why, and it never means that they are two:

| `same_unknown` | |
|---|---|
| `too_short` | under 0.5 s of sound was asked about |
| `nothing_to_compare` | no print held under `against`: under 1.2 s, pushed out by newer ones, or gone at a mute |
| `two_voices` | a second voice in one of the two, seen only where both voices have numbers |

**It is for a line behind a call, not for a call among others.** With two at once in either piece a low `same` is often
wrong: in a made room, the caller was "under 5" in 24 to 54 of 100 with another as loud beside them, against 0 to 1 alone
(1 Jan 2027). The two halves of a piece held against each other saw 60 of 100 such mixtures at 1.8 s near the lamp, 24 of
100 at 1.2 s across the room: not enough to leave them out. A new voice mixed in, or a muffled piece, goes unseen.

With one voice in the piece, "under 5" was the caller's in at most 3.5 of 100, and a new voice's in 65 to 92 of 100 from
0.8 s on (made room, the lamp silent). No real room has been tried.

### Software V3 grouping

The number comes from `pai-same-voice` as a program of its own, `pai-same-voice
whose MODEL`: `pai-hear` asks it over the bus (`voices/whose`, [contract 0.332](contract/0.332.md); `same-voice/src/whose.rs`),
and all prints it holds are put in groups anew with each line (`lately.rs`, [contract 0.512](contract/0.512.md)). It lets every
voice go when the gate says that the senses are shut, or says nothing any more.

**How they are grouped.** Each print begins alone, and the two groups go together that gain most by it, as long as they fit one
voice better than two. What that is measured by: how far one voice's lines lie round it (0.00279 a number of the print), how far
voices lie apart (0.00263), how many numbers there really are, as they go together (103 of the 192), and that about four voices are
in the 64 lines it holds (1.0). All four are of people at their meetings (below; until 29 December 0.00114, 0.000706, 101 of 512). No number says from where on two
lines are alike. Before, there were two such bars, 0.30 and 0.45, and a line kept the number it got at first.

**Whose spreads** (28 December 2026). Until then the first three were of six computer voices, near and clear (0.000758, 0.00119, 78). A
computer says each line in the same voice. People don't, so one person was taken for several, and a line of one person alone for two at
once. Now they are of 1,272 lines of 34 people in nine meetings of the AMI corpus, 20 dB louder than a lamp's quiet room, by its own
cleaning and ear. Either half of the meetings gives nearly the same (0.00113 and 0.00115, 0.000705 and 0.000653). Of each line and the
ten before it that have a number, the old ones and the new ones over the same prints:

| People louder than the room by | One person, one number: before | now | Two people under one: before | now | Numbers a person: before | now | One alone taken for two at once: before | now | Two at once, told: before | now |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 20 dB | 85% | **96%** | 0.3% | 0.7% | 3.1 | **1.7** | 42% | **9%** | **61%** | 42% |
| 10 dB | 76% | **92%** | **0.1%** | 2.7% | 4.2 | **2.3** | 57% | **19%** | **64%** | 54% |
| 5 dB | 53% | **85%** | **0.6%** | 4.4% | 6.2 | **3.2** | 70% | **33%** | **70%** | 56% |
| as loud | 25% | **72%** | **1.4%** | 6.4% | 5.5 | **3.5** | 72% | **51%** | 62% | 63% |

With those of one half of the meetings, counted on the other, as loud as the room: 26 to 64 and 24 to 83 in 100 have one number, and 1.5
to 6.8 and 1.2 to 5.9 are two people under one. In noise the prints lie further round their voice still (0.00136 at 5 dB, 0.00148 as
loud). With the spreads of 5 dB more of one person's lines go together where they are as loud as the room, and more of two people's
(9 to 16 in 100, in a run of the whole ear), so they aren't taken.

**What is told as a line is heard,** and not only what is known at the end of a talk. Each line against the ten before it, with the numbers
they have at that moment:

| People louder than the room by | One person, one number: before | now | Two people under one: before | now | A person's very first line under another's number: before | now |
|---|---:|---:|---:|---:|---:|---:|
| 20 dB | 91% | **96%** | **0.3%** | 1.2% | **6 of 26** | 10 |
| 10 dB | 78% | **95%** | **1.1%** | 3.6% | **7 of 27** | 14 |
| as loud | 46% | **79%** | **2.2%** | 7.7% | **5 of 26** | 12 |

**The first line of somebody new is a guess,** and mostly put right by their second one. Held against one line of one other person alone,
15 to 19 of 100 are taken for that one's (before, 1 to 2). So after a single line "the same voice" is no reason for anything. That somebody
new is likelier than was thought (about two voices in twenty lines, 0.25, had been a guess) helps a little: 46, 70 and 54 of 100
became 38, 52 and 46. That all prints have a part in common (their mean is 0.28 long) isn't it: without it, 5.2 instead of 1.4 of 100
were wrong at 20 dB.

**A short word** (28 December 2026). Most lines among people are under a second, and none of them had a number. The less speech a
print is of, the further it lies from its voice: 0.00184 at 0.4 s, 0.00169 at 0.6, 0.00147 at 1, 0.00102 at 1.8, by either half of the
meetings nearly alike (`BY_LENGTH`). In the groups such prints bring two people together, even with that known: 13 to 46 of 100 lines were
under another's number. So from half a second of speech to 1.2 s a line is only held against the voices that are known. It gets the number of the
one it is likelier of than of all others and of somebody new. It begins no voice, and nobody is told anew by it. By the program, of those whose voice was
heard in the ten lines before:

| Louder than the room by | 0.5 to 0.8 s: their own number | another's | none | 0.8 to 1.2 s: their own | another's | none |
|---|---:|---:|---:|---:|---:|---:|
| 20 dB | **86%** | 8% | 6% | **95%** | 3% | 2% |
| 10 dB | **84%** | 8% | 8% | **89%** | 5% | 6% |
| 5 dB | **82%** | 9% | 9% | **84%** | 7% | 9% |
| as loud | **63%** | 15% | 22% | **65%** | 11% | 24% |

Of those who hadn't been heard there, 28 to 41 of 100 have another's. The spreads are those at 20 dB, also for the other rows. Under half a second it is told too
often what isn't so: of another's lines, up to 48 of 100.

**The same people, another model** (29 December 2026). All of the rows above are of the model until then. Its sister costs the lamp the same: 200 prints in 8.0 s
in place of 8.1 on a Mac, with a little less memory. The same nine meetings, as a line is heard, before and now:

| People louder than the room by | One person, one number | Two people under one | A short word, 0.5 to 0.8 s: its own number | another's | 0.8 to 1.2 s: its own | another's |
|---|---:|---:|---:|---:|---:|---:|
| 20 dB | 96 → 97% | 1.2 → 2.7% | 86 → 87% | 8 → 9% | 95 → 94% | 3 → 3% |
| 10 dB | 95 → 97% | 4.0 → 3.0% | 84 → 84% | 8 → 9% | 89 → 90% | 5 → 4% |
| **as loud** | **79 → 84%** | **8.0 → 5.3%** | **63 → 77%** | **15 → 11%** | **65 → 76%** | **11 → 7%** |

By how loud a line is at its loudest over the room (`over_room_db`): from 12 dB on 92 → 94% have one number and 5.2 → 3.7% are mixed up, from 6 to 11 dB 76 → 85%
and 4.7 → 2.6%. Of the lines taken for the lamp among people 40 of 58 had 12 dB and more, of all lines 326 of 1,193. Under 6 dB nobody has counted. Somebody's very first
line is under another's number a little more often where they are near (10 → 16 of 26).

Its figures: how far lines lie round their voice and voices apart is of 135 other meetings, and then moved by one step (1.3 apart, its root less round), the smallest
at which those others, as loud as the room, had at most 10 of 100 mixed up. The nine were counted once with it. By length it is of the nine, and either half gives
nearly the same. Two at once are 5,304 pairs from the other meetings, one voice laid over another at the same table. For the model until then the same way gives 0.47 and 0.77 with 0.18
where 0.43 and 0.68 with 0.21 stood, so it finds what was found before. Where two spoke at once, 54 of 100 were
told as two at 20 dB and 66 as loud (before 42 and 60); of lines of one alone 13 and 50 wrongly (before 10 and 50).

**How sure a number is** (`sure` in the answer, in hundredths, [contract 0.549](contract/0.549.md)). The odds of a line's voice against all others held and somebody new were worked out and thrown
away. They mean what they say well enough at the top, and not below. The nine meetings, a line under another's number, in the moment:

| How sure | 1.2 s and more: 20 dB | 10 dB | as loud | 0.5 to 1.2 s: 20 dB | 10 dB | as loud |
|---|---:|---:|---:|---:|---:|---:|
| **99** | **13 of 697** | **8 of 637** | **8 of 239** | **23 of 538** | **16 of 529** | **20 of 301** |
| 50 to 98 | 7 of 19 | 10 of 36 | 13 of 38 | 39 of 120 | 49 of 168 | 72 of 244 |
| not said: the voice had no number before this line | 3 of 26 | 4 of 27 | 3 of 38 | – | – | – |

Of somebody's very first line, long or short, 24 of 80 had another's number, and 7 of 80 with 99. How many lines a voice had before this one says next to nothing (2 to 22 of 100 wrong, in no order).

Tried and no better: both models together (84% and 5.3% as loud); a learned layer over either print, from 153 people in noise (86.6 → 86.5 of 100 told right of two); more of a line than its first
1.8 s; the room's steady noise taken out before the print, which makes the print worse (60 in place of 65 of its own at 5 of 100 others); six other models alone, of which one doesn't run here.

*What follows, up to the next bold line, was counted with those bars.*

Counted on 26 December 2026 on a lamp's `mic2` (the PM's lines of 05:30 to 05:50, 34 of them quiet around, 11 computer voices
whose names are known, the first 1.8 s of each): one voice's lines are 0.58 alike in the middle, 0.37 or more in 90 of 100
pairs; two voices' 0.20 in the middle, 0.44 or less in 95 of 100. 600 made-up talks of the five voices with five lines and more:

| A line is held against | The next person under the first one's number, after 4 lines | Two taking turns: a line under the other's number, with none | One person told as two |
|---|---:|---:|---:|
| the likest line, 0.30 (the old voice's way) | 36% | 12%, 0 | 4% |
| all lines, 0.30 | 22% | 10%, 0 | 6% |
| all lines, 0.40 | 10% | 4%, 0 | 27% |
| **all lines, 0.30 and 0.45** | **5%** | **4%, 13%** | **7%** |

**The print is made of speech alone** (28 December 2026). It was made of the line's first 1.8 s, and a line can begin with a
noise, or stay open while somebody thinks: in 138 of 3,290 lines whose voice was known the first word came later than that. The
lamp took 76 of them for somebody it had never heard. The least is as it was: 1.5 s of sound held 0.3 s of quiet before the first
word, so it is 1.2 s of speech.

Counted on the lamp's own `mic2`, 3,078 lines of six computer voices in talks of 45 minutes at most: of each line and the ten
before it, whether they are one person's. Who speaks was told by loudness there, not by `pai-hear`'s own detector.

| | Told wrongly: one alone | Two people | Three | Not known: one alone | Two people | Three |
|---|---:|---:|---:|---:|---:|---:|
| the line's first 1.8 s | 8.8% | 8.0% | 7.4% | 5.6% | 10.8% | 15.6% |
| its speech alone | 1.0% | 4.5% | 5.4% | 15.3% | 19.4% | 22.7% |
| **and grouped anew with each line, the correction told** | **0.2%** | **1.7%** | **2.4%** | 14.8% | 15.4% | 15.8% |

The price: 6 lines in 100 have too little speech and get no number any more, and the first line of a voice has none until its
second. Two people were taken for one in 3.1 pairs of 100. One earlier line is told anew in about ten. The spreads were taken from
the voices that weren't in the talk; with the built-in ones, from all six, it is 0.2, 1.6 and 2.3%.

**What lies between two syllables is the voice's, too** (28 December 2026). Speech was counted block by block, 10 ms each, and only
those that score as speech were kept. Of somebody across a room the soft parts of each word don't, so more than half of a line was
cut out and hardly any was long enough. Among people, on our lamp, 34 of 100 lines of 1.2 s and more had a number, and 6 of 100 of
those under 2 s. Now what lies between two such blocks counts as spoken where nobody paused, by the ear's own measure of a pause
(`turn.rs`, `Turn::spoken`).

Counted with people for the first time: nine meetings of the AMI corpus (CC BY 4.0), four people each, by the microphone on their
table, laid under the noise of a lamp's quiet room, through `pai-sound`'s own cleaning and the ear's own detector. "Louder": the people
than the room. Of each line and the ten before it:

| | A line has a number: before | now | 1.2 to 2 s: before | now | One person, one number: before | now | Two people under one: before | now |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| 20 dB louder | 74% | **81%** | 20% | 43% | 89% | 87% | 0.2% | 0.2% |
| 10 dB | 64% | **75%** | 16% | 37% | 73% | 77% | 0.2% | 0.1% |
| 5 dB | 53% | **67%** | 9% | 34% | 59% | 55% | 0.2% | 0.7% |
| as loud | 33% | **50%** | 6% | 26% | 32% | 26% | 6.2% | 3.3% |

The last row is what our lamp showed among people. **Still open there:** a voice in noise isn't like itself, so one person has several
numbers. More lines with a number also means more of those.

**Whoever counts with this model in onnxruntime:** the model's file has `count_include_pad` at 1 in its 52 averages, and
onnxruntime then divides an incomplete last piece of 100 frames by 100. A voice's print changes with the length of the sound that
way (1.5 s and 1.8 s of one voice: 0.43 alike). tract, which the lamp uses, divides by what the piece holds (0.97). Set it to 0.

**Two at once** (28 December 2026, [contract 0.532](contract/0.532.md)). With somebody else as loud beside them, the caller's next line
gets the other's number. That print isn't a bad one of the caller, it is a good one of the other person. So it doesn't help to trust
it less: taken as less certain it goes to the wrong voice more often still (34.5 → 39.7 in 100). What helps is to ask whether
it is the other's alone or both of theirs: a print of two lies between their voices, and is shorter. The model gives it a length, and
until then that was only made 1.

What a print of two looks like was learnt from 48 people who read aloud, each in a computed room, from public recordings, and then
counted on the lamp's own `mic2` with six computer voices that weren't among them, laid over each other two at a time, 5,000 a row
(hear-m2, 28 Dec). The caller has been heard six times before; their line is told as another person's, in 100:

| The caller goes on | By the numbers | **Where it isn't both of theirs** |
|---|---:|---:|
| alone | 0.4 | **0.1** |
| beside a voice 6 dB softer | 7.8 | **0.9** |
| beside one as loud | 34 | **5.4** |
| after a call with one as loud beside it | 35 | **6.4** |
| *somebody else goes on: found* | *91* | ***83.8*** |

- **Of pairs really heard** on the lamp in two days, one voice's two lines right behind each other: 1 of 40 is told as another's, and it is the
  same one of 181 within half a minute. That was with numbers learnt from the lamp's other voices, which give nearly the same rows (4.4 beside
  one as loud, 83.5 found).
- **The 48 people among themselves,** learnt on half and counted on the other half: 39.5 → 15.0 beside one as loud, 15.1 → 5.4 beside a softer one,
  96.4 → 83.8 found. For people in a room it lies somewhere between the two.
- **A piece can be as short as 1.2 s,** where the line pauses, and a shorter one gives a longer print (24.8 in the middle, 23.8 at 1.8 s). Those
  people with a next line of 1.2 s: 36.1 → 19.4 beside one as loud, 92.4 → 80.1 found. With the time of the piece reckoned in it would be 16.3 and
  74.4, so it isn't.
- **A short word from the next person counted as the caller's** (since then a word of half a second may have its number, above). A number needed 1.2 s of speech where the line pauses, else 1.8 s, and "Louder." has
  a third of a second. Said into a conversation by somebody else, it is taken as the caller going on: that it is louder or softer than the call
  doesn't part two people, and that the caller had gone quiet is so before every line of their own as well. What can tell is a face: with somebody
  in view, the lamp is told when nobody it sees said the line.
- **`ROUND_TWO` goes with `AROUND`:** how far prints lie round their voice differs from microphone to microphone (0.00109 there, 0.00076 on the
  lamp), and two at once lay 1.37 times as far round theirs. With the two from different microphones it found 37 in place of 84.
  So it went up with the people's spread, to 0.00156. *The rows above were counted with the computer voices' numbers.*

`tools/brain-counts/two-voices/alone_or_both.py` counts all of it, with `as-the-lamp` what stands in `lately.rs`.

Whether a line got a number, or why none, stands in the program's journal, once for each ask and with the line's id: how many voices
were held, and how many earlier lines were told anew; or that there was no print of it. No voice's number is in it. It isn't
in the `diagnostics`, which an installed program may be given: how many people were heard is nothing for it.

**Not measured:** people's own voices on a lamp, and another lamp.

> **Software V2 measurements and implementation.** The remaining tests,
> flags and journal excerpts describe the original builds.

## Measured (fourth builder's Intel Mac, 2026-10-15)

47 played lines from lamp-4ace's runs of 14 October, as the second
microphone gave them to the voice after the canceller: Daniel 28, Karen 9,
Samantha 10, all synthetic (`say`) from the Mac's loudspeaker. Clips with
the lamp sounding through more than half of either clip are counted apart
([verification](verification/same-voice-20261015/README.md)).

| Pairs | Same voice | Different | Equal error |
|---|---|---|---|
| The lamp quiet in both | 75 | 96 | 6.5% (cosine 0.29) |
| … the shorter clip 1.5 to 3 s | 16 | 29 | 0 errors |
| … the shorter clip under 1.5 s | 38 | 67 | 7.7% |
| The lamp sounding over one or both | 195 | 349 | 47.1% |

With the lamp quiet, two 6 s lines of the same voice scored a median 0.95.
With the lamp speaking over one of them, its own voice is what the model
hears: no better than chance. So the same voice can tell a follow-up after
the lamp has finished from another person's, and cannot tell who speaks
over it.

A clip took 75 ms for 1.5 s and 280 ms for 6 s on one thread of the Mac,
and loading took 1.8 s. On lamp-4ace on 18 October, in the voice's own
child, a line's first 1.8 s came back a median of 235 ms after
it was asked, 206–535 ms over 52 prints (the same-voice A/B's check-on arm,
below).

## In the voice (#829, 16 October)

With `PAI_SPOKEN_TO=on`, a line said within 45 s of the lamp's last words
is taken for the conversation going on, whoever says it. On lamp-4ace on
16 October at 06:07, right after the lamp answered Daniel's "Hey Lamp, how
much is one hundred dollars in euros?", Samantha said "Anyway, if we drop
the trip we save almost half." to him. It rode on his conversation, and
only the model's own silence left it unanswered. With the model's path in
the voice's environment, `PAI_SAME_VOICE_MODEL=/absolute/path.onnx` (the
worker's `--same-voice-model PATH`, after `--spoken-to`), a line in a voice
plainly not the conversation's is no part of it
(`crates/voice/src/same_voice.rs`):

- **Its own process.** The provider worker starts `pai-same-voice serve
  MODEL`, installed beside `pai-voice`, as it starts, so the model loads
  while the link opens. The child reads each line's sound on standard input
  and answers its print on standard output, one line of JSON
  (`pai_same_voice::serve`). It takes one line at a time: a line asked for
  while it is busy, loading or being started again gets no print. A child
  that ends, or answers something that is not an answer to the line asked,
  is started again after 5 s. Without the child the rule is as without the
  model.
- **At ordinary priority** (#1445). The voice runs at real-time
  round-robin priority 20 (`CPUSchedulingPolicy=rr` in lamp-4ace's unit and
  the product's), and a process it starts takes that policy. Before it
  loads its model, the child takes the ordinary policy at nice 10
  (`pai_same_voice::ordinary_priority`, `NICE`). One that can't, ends, and
  after three such starts the check is off. **Why:** on lamp-4ace on
  18 October at 08:34, with the model set, the provider worker missed its
  controller's heartbeat (`provider controller heartbeat expired`) before
  the child was ready, and the restart guard muted the lamp. The child's
  load is 15.5 s of one of its eight cores there. At the voice's priority
  it shares the voice's own threads' time and starves everything at
  ordinary priority. **Shown on lamp-4ace at 09:31** with this fix
  (`e7351fcb1`) and the model set: no heartbeat expiry, `ps` showing the
  child `TS` at nice 10 beside the voice's `RR` 20 threads, and the model
  loaded in 5.3 s rather than 15.5 s (the first builder on #1445, 09:36).
  The same steps at 06:36, without the fix, had started cleanly by
  chance. Tests, Linux only:
  `the_child_takes_the_ordinary_policy_a_little_below_ordinary_priority`,
  and `tests/priority.rs`'s
  `the_spawned_child_does_not_keep_the_voices_real_time_class`: the real
  `pai-same-voice serve`, started from a thread at round-robin priority
  20 where the machine allows a test that, is read while it waits to open
  a model that is a FIFO nobody writes. Where a test may not take a
  real-time class, as on GitHub's runners, it shows only the child
  lowering its own niceness before the model is read. And, through the
  worker's own loop,
  `a_child_still_loading_its_model_takes_nothing_from_the_worker` (a real
  child that never gets ready: every line is taken and answered as without
  the check; with the ask made to wait for the child, the service sees
  nothing more from the worker).
- **Only what was said with the lamp quiet.** The coordinator marks a
  `Start` that was admitted while the lamp's own reply could be heard: one
  that had sound or was playing (`over_the_lamps_voice`). Such a line, and a
  turn the lamp began itself, is never judged: with the lamp over it, the
  model hears the lamp (47.1% equal error, above).
  - **A line begun while a silent reply was in hand is judged** (#829,
    18 October). This was measured in lamp-4ace's same-voice A/B: six
    two-person scenes, three rounds with the check on
    and three without, played `say` voices (Daniel, Samantha) on mic2. The
    check-on arm ran 20:03–20:39, and its journal and session events were
    paired per turn.
    - Each scene's call came while the line before it, left unanswered,
      still had its turn open. So it was taken for one said over the lamp
      (`over_the_lamp`, a reply in hand), though the lamp had said nothing.
    - In the check-on arm, 64 lines were begun so, none was printed, and 63
      had no sound from the lamp; 55 began with nothing in hand, and 52 were
      printed.
    - With no call printed, the conversation took the next speaker's voice:
      Samantha's "And what about tomorrow?" after Daniel's call, then her
      umbrella line as the conversation's own.
    - When it judged, it was right 8 times of 8: six of Samantha's lines
      against her own print (0.48–0.60), and two of Daniel's against hers
      (0.14, 0.18).
    - `over_the_lamp` itself still marks a reply in hand, for the staff
      note (`crate::staff_note`).
  - **What a call printed this way costs:** its print is asked for at
    1.8 s and comes back a median of 235 ms later in the child, as any
    line's does (206–535 ms over the check-on arm's 52 prints).
    The call's reply never waits for it: a print not back at the verdict is
    kept for the conversation when it comes (`Voices::decided`).
- **Only a line of 1.5 s or more** (`LEAST_SAMPLES`). Its first 1.8 s
  (`ASKED_AT`: the request's 0.3 s pre-roll, then 1.5 s) are asked for as
  soon as they are heard, while the person is still talking or in the
  quiet that ends the line; a shorter line is asked for at its end. Asked
  for at 3 s, scene 3's two short lines were printed too late on
  lamp-4ace (below).
- **The conversation's voice** is the prints of the lines the lamp
  answered in it that were long enough to know, the last four (`KEPT`). A
  line answered as the conversation going on adds its print. One that
  began a conversation of its own (answered for its name, a face or
  anything but the conversation) starts them afresh with its own. A print
  that comes after its answer was let out still counts, unless the line
  was let out as the conversation going on without being judged and its
  print is another voice's: then the conversation's prints stay as they
  were and the conversation is over, as for a line held (below). A line
  answered as the conversation going on that is too short to know keeps
  them. One too short to know that began a conversation of its own leaves
  no voice known.
- **The rule.** A line's **highest** cosine against the conversation's
  prints, under 0.30 (`DIFFERENT_BELOW`), is another voice: no
  conversation is going on for that line, and only the name, a face, or close and turned to the
  lamp, let its answer out. The same voice, or no verdict, is as without
  the model. Each verdict is a journal line with its cosine: "another voice
  than the conversation's (cosine 0.12)", "the conversation's voice
  (cosine 0.91)".
- **Why the highest of several, not the last one alone** (the first
  builder's decision on #1445, 10:3x, after the Sixth's finding there).
  With only the last answered line kept, one mixed print, such as one
  with the lamp's tail in it, would become the only reference and set the
  bar for every line after it. With the highest of the last four, one
  mixed print can't. This was decided on lamp-4ace's 09:31 run of
  18 October, read at first as two of one speaker's lines (requests 49 and
  50, 0.14 and 0.24) held against a middling print. The first builder
  corrected that at 11:0x: 49 was Daniel and 50 Samantha, so both
  verdicts were right, and that run shows no harm from the last print
  alone. The fix stands as correct by itself. **Its cost:** another voice now passes if it is near
  any of the four, not only the last. So a kept print mixed towards the
  other person's voice would let that person's next line through as the
  conversation going on. Tests:
  `a_mixed_print_among_the_conversations_does_not_make_its_own_voice_another`
  (A's mixed print kept, then A's next line, far from it but near A's
  first, is the conversation's voice; B is still another; judged against
  the newest print alone it fails) and
  `the_conversation_keeps_its_last_prints_and_a_new_one_begins_afresh`.

**Its cost**, in the "would a person do this?" sense: B's direct follow-up
to the lamp's answer to A ("And what about tomorrow?", when 1.5 s or
longer) now needs B facing the lamp, or the name. A person at the desk
would usually answer it. That is why it is behind its own model path.

**The conversation check uses a threshold of 0.30** (the first builder
at 03:50 on Queue #1722). A voice print scoring below that against the
caller's counts as someone else's. A line begun over the lamp's voice
or under 1.5 s has no print and cannot count as someone else's on that
basis. **The evidence:** on
lamp-4ace's mic2 on 21 October at 02:29 the same voice with both clips
quiet scored down to 0.35 and other voices up to 0.29; 0.45 would have
held 3 of 20 of those same-voice pairs, 0.30 none
([verification](verification/same-voice-20261021/), #2354). On the sets
with pairs kept, 0.30 read none of 37 same-voice pairs of printed lines as
another and caught 27 of 29 others. On 18 October's labelled set (below)
1 of 950 same-voice pairs is under 0.30, the lowest at 0.27, so a rare own
follow-up is still held. **The cost** is the trade: more other voices
pass as the same and go on, so more talk between people is answered, the
case #829 was made for. That set's count of pairs of two at or over 0.30 is
not recountable (only its summary is kept): between about 220 (at 0.455,
its 7.5% equal error) and 1,269 (at 0.25) of 2,966. The 0.29 top for other
voices on 21 October is two synthetic voices in one room. Without `PAI_SAME_VOICE_MODEL`, or
with it for the services alone (`PAI_SAME_VOICE_FOR=services`, the
product's since 4 November), nothing changes.

**The bar was 0.45 before**, the equal-error bar of lamp-4ace's labelled set
(18 October, scored on lamp-4ace by the first builder with the Sixth's
script; [verification](verification/same-voice-20261018/README.md), #1485).
That set is 89 clips of Daniel, Samantha and Karen played on mic2 with the
lamp quiet, cut as the worker prints them: 950 same-voice pairs (median
0.62, lowest 0.27) and 2,966 of two (median 0.23, highest 0.69). Its equal
error is **7.5% at 0.455**, wrong about 1 in 13 times each way. Its lines
are all 1.5 to 3 s of speech (the Sixth's scene list on #1445), so none is
under 1.5 s, though the worker judges a line from 1.5 s as sent, about
0.6 s of speech with its pre-roll and end silence (below). The bar of
0.25 before it let 1,269 of the 2,966 pairs of two (43%) pass as one
voice. **The older recordings with the lamp quiet disagree** (below): their
same-voice median is 0.47 (lowest 0.10), so about half their same-voice
pairs fall under 0.45, and their equal error is 14.3% at 0.295. On the 19
of them cut again as the worker prints them, 0.45 takes 39 of the 75
same-voice pairs for two voices, 31 of them among the 38 with a line under
1.5 s, and 1 of the 96 pairs of two for one voice
(`verification/same-voice-early-20261018`). The labelled set is the
cleaner measurement, but only of lines 1.5 s or longer. At either bar
**the check stays off**: it is at chance with the lamp's voice in a
print, and if it's used at all it's one weak sign beside facing, lips
(#720) and the name (the first builder, #1445).

How the bar of 0.25 had come about, and why it was wrong: it was set on
synthetic voices off the lamp. With both
clips 1.5 s or longer and the lamp quiet, 0.25 took none of 37 same-voice
pairs for two voices and caught 19 of 29 pairs of two. Those were whole
clips, up to 6.2 s, and the voice prints only a line's first 1.8 s.
Cut as the worker prints them, with the pre-roll and, for a short line,
the end silence (18 October,
[verification](verification/same-voice-early-20261018/README.md)): at
3 s, 0.25 took none of the 37 for two voices (the lowest 0.28) and caught
22 of the 29; at 1.8 s, none (the lowest 0.32) and 22; at 1.5 s, 6 and
26. **On the lamp's own recordings it doesn't hold** (the Sixth's
script, run by the first builder on lamp-4ace on 18 October over every
recorded set of 13–15 October: 137 clips of played `say` voices on mic2,
the real CAM++, on #1445 at 11:0x). With the lamp quiet in both, the
equal error was 14.3% (at 0.295). At 0.25, 85 of 793 same-voice pairs
were read as two voices (11%) and 896 of 3,212 pairs of two as one
(28%). With the lamp sounding over one or both it was 47.9%, chance. No
bar separates them, so **the check stays off and is not to hold an
answer** (the first builder's decision). The labelled set (above) is the
cleaner measurement and set the bar at 0.45 then. (An earlier note here, that one voice's own lines
came out at 0.14 and 0.24 in the 09:31 run, was wrong: they were two
speakers, both judged right.)

**What else the voice does with it** (the reviewer on #1030):
- **Once a line.** A line's voice is judged, and said in the journal, once,
  while its answer's verdict is still to come, not on every chunk of the
  answer.
- **Another voice is talk.** A line held because it is another voice
  counts as talk between people, for a busy room and for the two-lines
  rule. In the 06:07 scene with the model answering Samantha, her
  "Anyway, …" then counts, and Daniel's "Did you get my message about
  the budget?" after his own unanswered line is held.
- **One such line ends the conversation** (`RoomTold::another_voice_held`,
  17 October). It counts as the two lines left alone do, at once: two
  people are talking, so whoever speaks next needs the name or a face,
  until the lamp speaks again. Without it, the check only moved the
  error in the first builder's battery (scene 3: Daniel asks the weather
  by name, Samantha says "And what about tomorrow?", then "I should bring
  an umbrella then."). With the umbrella line held, Daniel's own "Yes, and
  we should leave a bit early.", to her, came with the lamp quiet, in the
  conversation's voice, inside 45 s, and would have been answered. A
  sound let through (`End { sound: true }`) is no one's voice: held, it
  ends nothing (the reviewer on #1415). **Its cost:** with one person
  talking to the lamp, someone else's line near it, held as another voice,
  ends that person's conversation too. Its sharpest form: the lamp asks
  "Shall I start it?", someone else's line comes between, and the asker's
  own "Yes, please start it." is held, since a reply to the lamp's
  question is only let through while a conversation is going on. And it
  needn't be a second person (the Seventh on #1415): a TV's line of 1.5 s
  or more, or the asker's own line shouted or whispered, can fall under
  the bar too. At 0.30, 1 of 950 of one voice's own pairs does on the
  labelled set, whose lines are 1.5 s or longer, with the lamp quiet (at
  the earlier 0.45, about 1 in 13). With a line under 1.5 s, at 0.45 it
  was most of them: 31 of 38 on the older recordings (below). Before, one
  false "another voice" held one line; now it holds every unnamed line
  after it until the lamp speaks. **So before `PAI_SAME_VOICE_MODEL`
  goes on anywhere for the conversation** (not for the services alone,
  `PAI_SAME_VOICE_FOR=services`), #829's battery on lamp-4ace gets a TV line and a
  raised-voice line between a call and its follow-up. If those end the
  conversation, the fallback is to end it only when the other voice was
  near the lamp (`set_near`) or a second face is in view.
  - **A question in the conversation's own voice goes on** (#829, 19
    October). The cost above was measured on lamp-4ace in queue 22e's
    check-on arm (01:19–01:56).
    - In scene 5, Samantha's "Pepper", held as another voice (0.09–0.13),
      ended Daniel's conversation. His "Lamp, what about a name for a black
      kitten then?" (its bare "Lamp," never heard as the name) and "And
      which of those names is more popular?" were then held in all three
      rounds.
    - In scene 4, a television's line (0.34, 0.41) ended his, and his "And
      how long would that take by train?" was held.
    - Now, when lines held as another voice are all that ended the
      conversation since the lamp last spoke (`RoomTold::ended_only_by_another_voice`),
      a **question** in the conversation's own voice (likeness at or over
      the bar) goes on with it. A question here (`remarks::questions`, the
      first builder's ruling on #1636) is a `?`, a sentence that begins
      with a question word or a helping verb (after one "and", "so", "but"
      or "then" at most), or the lamp's name. The journal
      says `the conversation's voice (cosine …), a question after another
      voice's line: the conversation goes on`. A "you", "please", "thanks"
      or a doing word alone does not make a question. These are common in
      talk to another person (the reviewer on #1636).
    - **Still held:**
      - a statement in that voice: the caller's talk to the other person,
        scene 1's "Yes, and we should leave a bit early.", "Yes, and you
        should bring yours too.", "Okay, let's leave a bit early then.",
        "Thanks, I'll take the car.". It is talk past the lamp, so it ends
        the conversation for every voice (`RoomTold::own_voice_talked`;
        the journal says `… no question after another voice's line: talk
        past the lamp`), whether the model would have answered it or not;
      - any line after that or after talk left unanswered: #1030's 06:07
        scene, where Daniel's "But the client wants to meet in person."
        ends it before his "budget" question;
      - another voice's lines, compared with the conversation's prints:
        her own question right after "Pepper" ("Do you like that name?")
        is held;
      - a question whose print is not back at its verdict, which says
        `judged without the voice check: …`. It is no talk past the lamp,
        so the question after it, printed in time, still goes on.
    - **A statement whose print is late** (a short line, printed at its
      end, as lamp-4ace prints one of 1.5–1.8 s) is taken for talk past the
      lamp as well, so the question after it is held (the reviewer on
      #1636, 03:41). The journal says `no question after another voice's
      line, its voice not known in time: taken for talk past the lamp`. A
      line too short to print is judged as it was before the rule.
    - **Its costs** (the first builder's yes, 19 October, 02:10 and 03:07):
      - the caller asking the other person a question right after her line
        ("Do you really like Pepper?") is answered;
      - so is a statement that begins with a question word or a helping
        verb, or names the lamp: "When we get there, I'll call you.", "What
        I mean is we should leave a bit early.", "How about we leave a bit
        early.", "Should be fine by then, I think." (the reviewer on #1636);
      - a request to the lamp that isn't phrased as a question, in his voice
        right after her line ("Tell me another name.", or a "Lamp, …" whose
        bare name was missed, as in scene 5), is held, as before the rule,
        and now also ends the conversation.
    - **On the lamp** (the first builder's A/B, 19 October, 08:3x on #829):
      lamp-4ace, 07:20:43–08:35:13, the office empty, against queue 22's
      install (`cfce52401`). The build was `eda24bc9b`, this rule without the
      late-print arm above, scored by `score_ab_fourth.py`. Answered with the
      check / without:
      - the umbrella line, the one this check is for: 0/3 / 2/3. A's remark
        and the car: 0 times with the check;
      - the wanted lines: 15/15 / 14/15, scene 6 as expected both ways;
      - scene 1's "And what about tomorrow?", B's follow-up: 0/3 / 2/3, the
        expected cost of a second speaker's follow-up;
      - scene 2's "And in yen?": 2/3 / 3/3;
      - scene 4's "And how long would that take by train?": 3/3 / 2/3;
      - the busy openings: 0 both ways, as expected after 60 s of quiet.

      The voice print came 217–374 ms after it was asked, on 1.80 s of
      sound (the journal's lines, the check on).
    - **Tests:**
      `spoken_to::with_a_voice_check_a_question_in_the_conversations_voice_goes_on_after_another_voices_line`
      (scene 5 with her question and her line after it; scene 4; four
      statements held; #1030's scene with the model answering Daniel's
      statement), with #1030's `…_a_line_held_as_another_voice_counts_as_talk`
      unchanged;
      `spoken_to::with_a_voice_check_a_statement_whose_print_is_late_after_another_voices_line_ends_the_conversation`
      (#1030's scene with Daniel's statement printed after its verdict);
      `spoken_to::with_a_voice_check_a_question_whose_print_is_late_after_another_voices_line_leaves_the_conversation_going_on`
      (the same scene with a short question in its place);
      `remarks::question_tests::a_question_is_a_question_mark_or_a_question_word_first`;
      `room_told::tests::a_conversation_is_over_only_by_another_voice_until_talk_or_the_lamp`.
  - **Off the lamp, on the battery's lines** (made with `say` in its two
    voices, 16 kHz, the real model, `pai-same-voice pairs`): against
    Daniel's "Hey Lamp, … Hanoi", Samantha's umbrella line (1.58 s) has a
    cosine of 0.13, her "Okay, I will book the car for eight." (2.14 s)
    0.16 and her "Yes, I read it this morning…" (3.07 s) 0.12. Daniel's
    own lines are 0.75 to 0.86, and her "And what about tomorrow?"
    (1.19 s) 0.16. These are clean clips, not through the lamp's speaker
    and microphone.
  - **On the lamp the short follow-up is judged too.** The 1.5 s bar
    counts the request's audio as the worker gets it: the coordinator's
    0.3 s pre-roll first, then the line, then the end silence (0.6 s in
    the product's and lamp-4ace's units; the reviewer on #1415). So a
    1.19 s line arrives as about 1.8 to 2.1 s, and is judged. At 0.16 it
    is held as another voice, which is the scene's own expectation for B's
    follow-up without a face or the name, and with this rule the
    conversation ends there. A's own short follow-up, in A's voice, is
    answered only if the model takes it for A's, and at the earlier bar of
    0.45 it mostly didn't. On lamp-4ace's October recordings, cut as the worker prints
    them (`verification/same-voice-early-20261018`), **0.45 takes 31 of
    the 38 same-voice pairs with a line under 1.5 s for two voices** at
    1.8 s (33 at 3 s), and 8 of the 37 longer ones (12 at 3 s). The bar of
    0.25 before it took 8 and none at 1.8 s (7 and none at 3 s), seven of
    the eight one clip, `cut-q-03` (1.45 s), against its own voice's long
    lines. So with the check on, A's own short follow-up would be held as
    another voice most of the time, and with this rule each such hold ends
    the conversation (the reviewers on #1445 and #1508). The labelled set
    that set the bar has no line under 1.5 s, so it says nothing of these.
    The clean cut of 15 October gave 7.7%. Judging the bar
    on a line's own speech instead would keep a 1.19 s line unjudged, and
    would put a 1.58 s one such as the umbrella line just under it.
  - Test: `with_the_switch_and_a_voice_check_another_voice_ends_the_conversation`
    (scene 3 through the worker's own loop at the lengths the lamp sends,
    with and without the check, and the umbrella line alone between the
    call and A's remark, which only this rule holds) and `room_told`'s
    `with_the_switch_one_line_held_as_another_voice_ends_the_conversation`
    (with a sound let through, which ends nothing).
- **A print not back at its answer's verdict** (lamp-4ace, 18 October, at
  `6ea956900` with the check on; the first builder on #829, 06:54). A line
  is asked for as soon as 3 s of it is heard, or else at its End, the
  moment its input ends at Gemini. A shorter line's print then races
  Gemini's first output, and on the lamp it lost: scene 3's "And what
  about tomorrow?" (about 2.1 s as sent) and the umbrella line (about
  2.5 s) were judged without the check and played, with no word in the
  journal. B's late print then became the conversation's voice, since a
  print that comes after its answer still does. The journal now says,
  for a line long enough to know that is judged without the check, which
  print was missing ("judged without the voice check: its voice print was
  not back at its answer", "… the conversation's voice print was not back
  at its answer", or "… no voice of the conversation is known", when
  waiting for the line's own would change nothing). It says when the child
  was too busy to take a line ("no voice print: the same-voice child was
  busy (loading its model or printing another line)"), as it is for the
  15.5 s it loads after each start. And it says how long each print took
  from its ask ("its voice print came N ms after it was asked (S s of
  sound)"), so a run with the check on times the child on the lamp.
  **The fix:** a line is asked for once 1.8 s of it is heard (`ASKED_AT`),
  not at 3 s. Every line of scene 3 is 1.8 s or more as sent, so each is
  asked for while it is still heard: B's follow-up 0.29 s before its End,
  the umbrella line 0.68 s before, and their prints get that, plus
  Gemini's own time to its first output, to come back. On lamp-4ace's
  October recordings the first 1.8 s told the voices apart no worse than
  the first 3 s at the bar's own pairs and over all pairs together
  (above), but not for short lines: with a line under 1.5 s, an equal
  error of 21.7% against 18.2%, 8 same-voice pairs under 0.25 against 7,
  and 31 under 0.45 against 33. A line of 1.5 to 1.8 s as sent (0.6 to
  0.9 s of speech) is still asked for at its End, and on the lamp is
  likely judged without the check. If the child on the A733 takes
  longer than a line's head start and Gemini's time together, the journal
  says so and the next step is to wait for the print at the verdict up to
  a bound. Tests:
  `with_a_voice_check_whose_prints_take_the_lamps_time_the_scene_is_judged_with_it`
  (the scene at the lamp's lengths with a stand-in child that answers a
  line asked for while it is heard at once and one asked at its end after
  its verdict, as on the lamp: with the fix A's call is answered and the
  four lines after it are held; asked for at 3 s, it gives the lamp's
  `[true, true, true, false, false]`),
  `a_line_is_judged_from_its_first_1_8_s_when_it_is_long_enough_and_said_with_the_lamp_quiet`,
  `a_print_is_coming_from_its_first_sample_until_it_comes` and
  `a_line_judged_without_the_check_says_which_print_was_missing`. The
  worker's journal line itself is not checked by a test.
- **A late print of another voice ends the conversation** (the Seventh on
  #1445). On a lamp where a print still comes after its line's verdict,
  the line is let out as the conversation going on, and its print used to
  become the conversation's voice unchecked: B's, after B's follow-up, so
  scene 3 went on with B and A's remark was judged against B's voice. Now
  the late print of a line let out as the conversation going on is
  compared with the conversation's voice first. Another voice's (under
  0.30) is not taken; the journal says "another voice than the
  conversation's, known after its answer (cosine 0.12): the conversation
  is over", and at the next line's verdict the conversation ends, as for a
  line held as another voice (`RoomTold::another_voice_held`), that line
  included. It's taken then, and not at once, because the lamp's answer to
  the late line begins the count afresh (`RoomTold::spoke`). A line that
  began a conversation of its own, for its name or a face, still makes its
  late print the conversation's voice unchecked. Tests:
  `with_a_voice_check_whose_every_print_comes_late_a_late_other_voice_ends_the_conversation`
  (scene 3 with every print after its verdict: A's call and B's follow-up
  are answered and the other three held; with the late print taken
  unchecked, every line is played) and
  `a_late_print_is_compared_before_it_becomes_the_conversations_voice`.
- **A call begins a conversation of its own, even amid another's** (Eighth
  on #829). A line that called the lamp for itself, by its name heard, its
  head tapped or its words, starts the conversation's prints afresh once
  it's let out, even while another person's conversation is going on and
  before its own print has come. Its voice is never judged late against
  that person's, and starting afresh drops any late "another voice" of the
  conversation before. Before this, such a call was taken as the old
  conversation going on: its late print was another voice than the old
  speaker's, so it ended the caller's own conversation at the caller's next
  line. That was not what happened in the 09:34 scene 3 on 18 October: its
  journal has no "known after its answer" line, and its "And what about
  tomorrow?" (request 18) was judged another voice directly (the first
  builder on #829 and #1445). A line whose conversation ends this way says so at its
  verdict: "no conversation is going on for it: request N's voice, known
  after its answer, was another's". Tests:
  `with_a_voice_check_a_named_call_amid_anothers_conversation_begins_its_own`
  (B calls and follows up, A calls by name while B's conversation is going
  on and follows up, every print late: all four answered; with the call
  taken as B's conversation going on, A's follow-up is held),
  `a_new_conversation_ends_any_late_voice_of_the_one_before` and
  `a_call_takes_no_late_voice_from_before_it_at_its_verdict` (`Voices::at_verdict`:
  no late voice is taken at a call's verdict. The worker's passing of
  `called_for_itself` there isn't tested through its loop: the strict busy
  form and a name heard in the sound are process-wide settings no rig sets).
- **The child is supervised, with bounds.** One that gives no answer to a
  line within 2 s (`ANSWER_WITHIN`) is killed and started again, with a
  journal line. One that ends 3 times in a row before it is ready
  (`MOST_UNREADY`: a missing program or model, a broken file) is not
  started again, and the journal says once that the check is off.
- **Shipped in the voice's folder.** `pai-same-voice` is an
  `optional` binary in `deploy/package-binaries.json`, so a published build
  carries it, and `lamp-update install` puts it beside `pai-voice` when the
  build carries it (`install::BESIDE_IF_CARRIED`; a build from before it
  still installs, and install says once that it was left out). The voice
  starts it only when `PAI_SAME_VOICE_MODEL` is set, which the product's
  `pai-voice.service` does since 4 November, for the linked services
  alone (`PAI_SAME_VOICE_FOR=services`). A round carries a voice folder's files
  forward and replaces the build's own, but adds none the old folder lacks
  (`round::wants_of`), so a lamp installed before this gets the binary at
  its next `lamp-update install`, not from a round; until then, a lamp that
  sets the model copies it beside `pai-voice` by hand, or the check is off
  after its three starts.

Tests: `same_voice::tests` (which lines are judged and when, the
conversation's voice, a line judged once, a late print, a refused one and a
busy child, the flag, the child's answers, a child that never gets ready
and one that hangs after it is ready, with stand-in programs),
`pai_same_voice::tests::serving_answers_each_request_with_its_print_or_why_not_until_its_input_ends`,
and through the worker's own loop
`with_the_switch_and_a_voice_check_another_voice_is_no_part_of_the_conversation`
and `with_the_switch_and_a_voice_check_a_line_held_as_another_voice_counts_as_talk`.
The child with the real model, its timing and memory on the A733, and
real voices are not shown.

The journal and hung-child restart fixtures retain the worker from their actual
`Prints` constructor. After the original assertions, they close its channels,
wait for its completion event with a five-second diagnostic bound, then join
the worker. The restart case still uses `Prints::timed` and checks the same
answer timeout and second start. Unwinding also retains the join; a stuck OS
spawn or reap requires the enclosing test-process watchdog. This fixture
cleanup does not change production supervision or establish the cause of a
historical native leak.

## The caller's voice only (#2602, 21 October)

On lamp-4ace on 21 October at 20:06 (sv-ab, after a quiet-gated restart),
the check held none of the two-person scenes' talk: scene replies were 2 5 5
with the model, against 2 3 4 without it. Every scene line printed read as
the conversation's voice, at 0.55 to 0.84, while two voices were speaking;
at 18:33, with the conversation still the caller's alone, the other person
read 0.11 to 0.29. The conversation's voice had taken in the second person:
`Voices::adopt` kept the print of every line let out as the conversation
going on, and once one of theirs was let out before its print was back,
their voice was the conversation's too.

With `PAI_SAME_VOICE_CALLER_ONLY=on` on the second route
(`Voices::callers_only`), the conversation's voice is its caller's only:
the prints of lines let out for themselves (the name, a call, a face turned
to it). A line let out only as the conversation going on is judged against
it and never added to it, so the second person's lines stay another voice
(a line let out for a face turned to the lamp is a new call, as for the
caller's face, so its speaker's voice becomes the conversation's: the
Reviewer's P2 on #2650, `a_caller_let_in_by_a_turned_face_takes_the_conversations_voice`)
(`with_the_caller_only_a_going_on_line_never_becomes_the_conversations_voice`).
A caller whose call was too short to print has no voice known for that
whole conversation, unlike without the switch, where the next going-on
line's print becomes its voice: the check then stays silent until the next
call, on the side of holding nothing, unless the eyes tie a follow-up to
the caller: a going-on line seen spoken by the call's one face and no other
(`seen_from_the_caller`, the worker's `spoken_by_the_caller_alone`) gives
a conversation with no voice its voice, and nothing else ever does (the
first builder on #2602, 21 Oct 21:19;
`a_short_call_takes_its_voice_from_the_callers_first_follow_up_seen_spoken`).
A call seen spoken by two faces names no caller, so nothing is taken. The
one line marked is the newest seen so: a later one seen before an earlier
one's print is back takes its place, and that earlier print is never taken,
on the side of holding nothing. The caller's face can also come from the
first going-on line's face turned to the lamp when none was seen speaking
the call (#2341), which may be someone who never called; and a moving mouth
is not the sound's source, so lips moving under a TV voice pass too.
Not yet run on a lamp.

## The asker's voice (#4306, 30 October)

The conversation's voice is for the rule, and a line let out as the
conversation going on can add to it (above). For the Policy the voice
keeps one more print: the asker's, the print of the line that began the
conversation (`Voices::like_asker`). It is the print of a line let out for
itself, or, with the caller's voice only, of the first going-on line seen
spoken by the caller when the call was too short to print. A line let out
only as the conversation going on never becomes it, so a second person
whose line was taken for the conversation's is never the asker. A
conversation of its own begins it afresh: a new call's print is the asker
from then on, and a call too short to print leaves none.

For each request, `attention/addressed` then says `like_asker`: the cosine
of the request's print against the asker's, from -1 to 1. It is read
without using up the line's one judgement, and is left out while no
conversation is going on (the voice's thread has no exchange with the
lamp's words in it from the last 45 s), while
either print is not known, and without the check. The prints stay in the
voice; only the number is told. No rule in the voice reads it. On
lamp-4ace's played rounds (#4306, 30 Oct) a follow-up and desk talk inside
a conversation looked alike to the Policy's seven questions; whose voice it
is should tell them apart, and the Policy's weight for it stays 0 until it
is fitted on a lamp's run with the sign ([policy.md](policy.md), "How
alike to the asker").

Shown in tests only (`like_asker_is_against_the_line_that_began_the_conversation_alone`,
`like_asker_is_told_only_in_a_conversation_and_high_in_the_askers_voice`):
no unit in `deploy/` sets `PAI_ADDRESSED` yet, and the product's
`PAI_SAME_VOICE_MODEL` comes with `PAI_SAME_VOICE_FOR=services`, whose
prints the Policy's `like_asker` never reads (below), so no lamp says it.

## For the services only (`PAI_SAME_VOICE_FOR=services`, 4 November)

The linked services judge a line by its print ([services.md](services.md)):
a read is said in full only for a line in the conversation's voice
(`VoiceAsk::Conversation`, at `SERVICES_SAME_FROM`, 0.55, or over). A
write's send is held to no voice since the owner's call of 10 Nov (natural
confirmations, no read-back or asker condition: whoever agrees sends it),
but in a line begun in the lamp's 1.5 s echo tail with any of its words
(#6009, `services::Turn::in_echo_tail`): that one must be in the asker's
voice (`VoiceAsk::Alike` against the line that prepared the write, or
`VoiceAsk::Owner` with the owner's enrolled print, at 0.55 or over), so the
lamp's own short "Yes." or "Send it." heard back never sends. It needs the model, and
until now the model came with every conversation rule that reads a print.
`PAI_SAME_VOICE_FOR=services`, beside `PAI_SAME_VOICE_MODEL`, makes the
prints for the services alone:

- **Where it starts.** On the second route as the only voice, and only
  while the linked services are on (its worker is given the services'
  folder): then the child starts whatever `PAI_SPOKEN_TO` and the other
  rules say. With no services it is not started, and the journal says so.
  The coordinator passes it as `--same-voice-for-services`, right after the
  model's path. In the private room (`PAI_PRIVATE_ROOM=on`) it is not started
  either, as no line is held to a voice there. A privacy change (a mute, the
  camera closed) lets the caller's print go (`Voices::forget_the_caller`).
- **Only while a service is linked** (the reader's P3 on #5293). The
  services being on is only their folder being there, which every product
  lamp has. So a heard line is printed only while the owner has at least
  one service linked; with none, the child is asked nothing for any line,
  the owner's or a guest's, and uses no CPU on them. The voice asks
  `pai-services` `services_connected` on the folder's socket, which it
  already may (`services::Linked`): once at start, then as a line begins,
  at most once a second, on a thread of its own. A link whose token is
  expired with no refresh counts as none. The answer decides when the
  line's print would be asked for, 1.2 s or more after it began
  (`Voices::asking_only_while`), so the line said right after a link, the
  one a write is prepared in, is printed, with no restart; after the last
  unlink, the next line is not. The journal says each change once. The
  owner's enrolled print and its forgetting are as before.
- **What is fed.** Each line's sound feeds the prints
  (`LineVoices::hear`: `began`, `heard`, `ended`). They decide no line: whom a
  line is for is `pai-call`'s to say.
- **Any other value** (`Services`, `everything`, empty) fails closed, said
  once in the journal: the coordinator passes no model, so no print is made
  for anything, as without one; a read is brief (the reader's P3 on #5293: it had been every use, the
  widest). The journal holds counts and cosines only, never a print.

Shown in tests only (`the_services_alone_start_the_same_voice_for_themselves`,
`the_services_print_a_line_only_while_a_service_is_linked`,
`a_line_is_asked_for_only_while_the_gate_is_open`,
`a_link_is_known_from_lamp_services_at_start_and_as_a_line_begins`,
`prints_for_the_services_alone_feed_their_judge_and_no_conversation_rule`,
`a_late_other_voice_ends_no_conversation_for_the_services_alone`,
`the_prints_are_for_the_services_only_with_services_exactly`). The
product's `pai-voice.service` sets it, beside `PAI_SAME_VOICE_MODEL` at
CAM++'s pinned path, since 4 November ([services.md](services.md)); a lamp whose voice
folder lacks the model or `pai-same-voice` has the check off after its
three starts (`MOST_UNREADY`), and no read is said in full.

## The owner's voice print (`PAI_SAME_VOICE_FOR=services`, 4 November)

**Since 26 December none is kept:** only `pai-mind` answers, so nothing makes a
print or goes by one, and the eyes remove what an earlier build left, once
the update is final ([eyes.md](eyes.md), `old_print.rs`). What follows is how
the old voice did it, and goes with it.

On lamp-9adf a "send" line's 1.8 s print against the preparing line's 1.8 s
print scored the owner's own voice 0.37-0.70 against `SAME_FROM`, 0.70, so
their sends were refused. With the prints for the services only, the lamp
can learn the owner's voice from several of their lines, once they say yes,
and hold a send to that print (`crates/voice/src/owner_voice.rs`). Nothing
of it runs without `PAI_SAME_VOICE_FOR=services` and the services on (the
second route calls `owner_voice::enable` where it starts the services'
prints).

**Since the owner's call of 10 Nov** (natural confirmations, no read-back or
asker condition) a send is held to no voice, but in a line begun in the
lamp's echo tail with any of its words (#6009), and `services::run` no
longer asks after a send (`owner_voice::ask_after_send` is no longer
called): a print already kept is still used for a read in full and for such
a send, and the rules below are otherwise as they were.

- **Asked once, of the setup owner alone.** After a `service_write` send by
  the owner (`person::owner_ids`, as the send gate's owner), sent or
  refused as `OTHER_VOICE`, whose face was seen saying it, with no print
  kept, the model is told, as `then`: "Then ask, in the conversation's
  language, exactly: "May I learn your voice, so I only send mail when it's
  you?" (in Vietnamese "Cho tôi học giọng của bạn nhé, để tôi chỉ gửi thư
  khi đúng là bạn?"). If they say yes, say you will learn it from the next
  few things they say; if no, say that's fine." (`owner_voice::ask_after_send`).
  Not again in that run for a day (`ASK_AGAIN_AFTER`), nor at the prepare,
  whose read-back and "send" are the very next turns.
- **Only a spoken yes.** The lamp's words in that request must hold "learn
  your voice" (or "học giọng") in order, and the first later request's line,
  within 60 s (`ANSWER_WITHIN`), must be a plain yes (`yes`, `yeah`, `yep`,
  `yes please`, `sure`, `ok`, `okay`, `of course`, `go ahead`, `yes you
  may`, `you may`, `yes go ahead`, `vâng`, `có`, `ừ`, `được`, `dạ`, `dạ
  được`, `ừ được`, `được chứ`, `có chứ`, `vâng được`, nothing more); the
  owner's face must be seen saying it and no other face
  (`services::seen_saying_owner`), read at the next line's verdict. A plain
  no (`no`, `nope`, `no thanks`, `no thank you`, `not now`, `don't`,
  `không`, `thôi`, `không cần`, `không được`, `không nhé`, `thôi không`) is
  kept in the same file, with no print, and the owner is not asked for a day
  (`NO_FOR`); a no older than that is dropped (the file removed) when it is
  next read, so the owner's id and the time are not kept longer. Anything else learns nothing (`thread::Thread::lamp_for` →
  `owner_voice::lamp_answered`).
- **Learnt from the owner's next lines.** At each line's verdict
  (with the services' prints, `owner_voice::offer`), each line
  after the yes whose print has come and that the owner's face alone was
  seen saying is taken, unless its print is unlike the mean of those so far
  (cosine under `same_voice::DIFFERENT_BELOW`, 0.30): being seen saying a
  line proves the face moved, not whose voice it was, so another voice from
  off camera is not used, and the next line is waited for. The owner's own
  lines scored 0.37-0.70 against each other on lamp-9adf, above the cut. If
  the first line taken is another voice, the owner's later lines are the
  ones left out, and no print is made unless enough of that voice follows.
  The print is made from at least 2 lines (`LEAST_LINES`) and
  3 s of speech (`LEAST_SPEECH`): each line's print is of its first 1.5 s
  of speech at most and 1.2 s at least, so 2 to 3 lines (the owner, 4
  November: most owners are alone with the lamp, so the print need not be
  strict). It is their mean, each made unit length first. Not made within 15 minutes of the yes
  (`LEARN_WITHIN`), what was gathered is dropped, never kept.
- **Kept on the lamp only,** beside the faces: `/var/lib/pai-eyes/owner-voice.json`
  (the eyes' `people.json` folder, 0700), its own file, root's, mode 0600,
  written whole through `owner-voice.json.new` and renamed
  (`owner_voice::Store`). The folder is `pai`'s, who can unlink or swap
  the file though not read it, so it is opened without following a link or
  waiting on a FIFO (`O_NOFOLLOW | O_NONBLOCK`) and its type, owner and mode
  are checked on the open file (`fstat`). A file that is not a regular
  root-owned 0600 one is never read and is removed, so a copy chowned to
  `pai` (as systemd's `StateDirectory=` does) is not left readable; the
  journal says only a fixed reason ("the kept file was not its owner's 0600:
  removed"). Nothing else on the lamp names it, so no list sends, uploads,
  shares or backs it up, and its path and the lamp's store are private to
  the module, whose naming files are pinned to today's seven
  (`nothing_but_the_reset_names_the_print`).
- **Wiped** by the reset plan (both paths, `reset-plan-product.json`, hash
  in `RESET_PLAN_SHIPPED`; setup.md, "The person's data, which reset
  wipes") and by the owner's "forget everything" on the second route's mark,
  beside the owner's place and name (`tools.rs` →
  `owner_voice::forget_with_everything`, its answer `voice_print:
  "forgotten too"`), whether or not the switch is on. Another person's or
  the room's forget leaves it. A sign-out wipes it too, with the services'
  tokens: the voice reads `account/state` every 5 s and removes it once a
  spell (`owner_voice::watch_sign_outs`).
- **Used:** a read in full is held to it (`VoiceAsk::Owner`, at
  `SERVICES_SAME_FROM`, 0.55) in place of the conversation's voice
  ([services.md](services.md)); with none, as before. A send was held to it
  too until the owner's call of 10 Nov; since then only a send in a line
  begun in the lamp's echo tail with any of its words (#6009).
- **The services' bar, 0.55** (`same_voice::SERVICES_SAME_FROM`): the
  read in full passes (and so does a send in the lamp's echo tail; every
  send did until the owner's call of 10 Nov) at 0.55 or over, looser than the
  conversation's `SAME_FROM`, 0.70, which every conversation rule keeps.
  Most owners are alone with the lamp, so a lower bar keeps the owner from
  being refused while still turning away a clearly different voice: CAM++
  cosine for one speaker usually runs above 0.6, for two 0.2-0.4.
- **The journal** says "pai-voice: owner print: …": the ask, the answer,
  a line not seen said by the owner alone, "N lines, S s: kept", and the send's
  cosine. Never a print.

Shown in tests only (`owner_voice::tests`,
`a_send_is_held_to_the_owners_enrolled_print_when_there_is_one`,
`the_owner_is_asked_to_learn_their_voice_once_after_a_send`,
`two_lines_and_three_seconds_make_a_print`,
`a_services_likeness_of_0_6_passes_and_0_4_is_refused`). The product's
`pai-voice.service` sets `PAI_SAME_VOICE_FOR=services` since 4 November
("For the services only", above); played check: see the PR's Lamp check.

## Not shown

- **People.** Every voice was synthetic and played from one loudspeaker.
  Real voices at 0.5, 1 and 2 m, in Vietnamese and English, are needed
  before any threshold is chosen (asked for on #829).
- **The lamp.** No timing or memory on the Orange Pi.
- **A reference against PyTorch.** The filter banks were checked against
  their definition (a tone lights its band; the mean is off), not against
  torchaudio's numbers. The same voice scoring 0.95 says they are close.
- **Many voices.** Three voices, 47 clips.

### Pending writes and forget delivery

With a bus available the second worker checks for memory forgets every
500 ms. It handles them inline, even with summaries off, so pending writes
are cleared. With summaries enabled it also updates the thread and notes.
