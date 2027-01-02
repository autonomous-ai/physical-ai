# Sing along: design (draft, 1 Jan 2027)

**Goal.** When music plays in the room, or somebody sings, the lamp may join in: it hums a little tune of its own in
the music's key and on its beat, sways, and stops at a touch. Words only for a public-domain song it has. Never the
music's own melody or lyrics.

**Home: an app (`sdk/apps/sing-along/`), with a skill page that comes later.** It needs code that keeps time and the
singing server, as `sdk/apps/sing` does, so it is a Python app that reuses sing's singer. A `skills/` page alone
can't do this:

- the lamp's agent runs a page in tens of seconds (`os/docs/skills.md` 2611-2614: 43 to 53 s for a brief);
- a `run` step or task starts only when a person asks (`os/docs/skills.md:10957`);
- a step's `sound` is 3 s at most (`os/docs/skills.md:478`).

The page below becomes the app's companion skill once the platform installs those and lets such a skill call its
app's tool (contract change D). Until then the lamp sings along only when somebody asks ("Hey Lamp, sing along").

## The owner's word (2 Jan 2027): by itself, level 1 first

"It must be automatic: when it hears and sees its owner singing, it sways and sings along by itself." Level 1 is
what is built first: **sway and hum along, in the key and on the beat, with no audio leaving the lamp.** Level 2,
naming the song from a few seconds of the owner's singing sent to be transcribed, is held: it needs the owner's
own opt-in and the PM's word on privacy, and words are sung only for a public-domain song.

Level 1 by itself needs B and C (singing heard, with its key and tempo, beside the owner's face and its
`speaking`) and D (the lamp's own pick reaching the app's tool). Nothing in the app decides that the owner is
singing: the brain reads those facts with the skill's `when` and picks. Until they land it runs on a person's ask
("Hey Lamp, sing along, it's in C major at 100"), which is how it is tried on the test lamp now.

**Tried on the team's test lamp (2 Jan, 09:30-09:35):** our own C-major track at 100 bpm played from a computer,
then the ask above. The tool was called and answered in 1.1 s, the first hum came 2.5 s later, and it swayed each
line under the body's lease (`move`, 10 frames at 600 ms). Each try was cut after 2 or 3 lines by a `done` of
`dropped: uncertain`, the same as the sing app on 1 Jan (an end that `pai-act` never published; reported to its
owner).

## What the lamp does (as the person sees it)

Music has been playing for a while. If the moment fits (somebody is there, nobody is talking to it, it isn't
private or asleep), the lamp starts to bob on the beat. On the next bar it hums along: "doo, da-da, doo... mm", a
short phrase in the music's key that lands on the downbeat. It does this for a verse of about four short phrases,
then lets the music go on without it. If you sing, it may hum a harmony under you. If you say "sing Twinkle with
me", it sings the words. A hand on its head stops it at once. So does "stop".

Rule 8 (living thing): it joins the way a person humming at a desk would. It hums a few bars, not the whole
playlist, and its moves are small (yaw ±6°, roll ±3°). It never shows the room a beat counter or plays a backing
track. If it doesn't know the key, it doesn't sing out of tune: it just sways.

## Today's facts, with evidence

1. **What it hears.** `pai-ears` runs YAMNet (AudioSet's 521 classes) every 0.5 s on 0.96 s patches
   (`os/crates/ears/src/classes.rs:95,102-133,137-140`). It publishes `ears/classes`
   (`os/crates/msgs/src/sound_classes.rs:110`) with:
   - `scores` for speech, music, laughter, door and footsteps (`:36-48`);
   - the music's likeliest `styles`: classical, hip hop, jazz, rock (`:52-59`, `classes.rs:117-124`);
   - the top 5 named `kinds` with no bar (`sound_classes.rs:98-103`, `named.rs:1-3`).

   "Singing", "Choir", "Rapping" and "Humming" are among the names (`named_kinds.txt:25,26,32,33`), but they show
   only when they are in a window's top 5. `pai-world` turns music into `heard.music_playing_s` once it has lasted
   10 s, plus `music_stopped_ms_ago` and `music_style_guess_best_first` (`os/crates/msgs/src/brain_world.rs:763-778,795`;
   `os/crates/world/src/view.rs:82-89,1437`). Nothing tracks beat, tempo, pitch or key: there is no hit for
   tempo/bpm/beat/onset/chroma in ears, hear, world or eyes. No skill reads the scores
   (`os/docs/sound-events.md:224`). While the lamp itself sounds, windows are `own_voice: present` and say nothing
   about music (`view.rs:1431-1436`), so the lamp can't hear the music while it sings.
2. **What it sees.** `humans/faces/tracked` carries `speaking` for each face: `yes`, `no` or `unknown`, from mouth
   corners or Face Mesh lips (`os/crates/msgs/src/lib.rs:901-928`, `os/crates/eyes/src/speaking.rs:1-21`). With
   `PAI_EYES_SPEAKING_ASD` it adds Light-ASD's `lips.fit` (lips against sound), but only "while a line is heard"
   by the Silero speech gate (`os/crates/eyes/src/asd.rs:1-12,53`). Sung vowels may not open that gate. A mouth
   that moves while "Singing" is heard is evidence that this face sings, but no program puts the two together, and
   none should judge "is singing". The brain can, given both facts with their ages.
3. **Who starts it.** On Brain v3 a trigger starts nothing (`os/docs/skills.md:10954`). `pai-thought`'s "does a
   skill fit this moment" picks from each skill's `when` sentence and the facts (`os/docs/thought.md:1060-1066`).
   A number in the skill file (here `ears/classes scores.music above … for N s` becomes `SkillNeed::Music`,
   `os/crates/skills/src/moment.rs:171-173`, `os/crates/thought/src/needed.rs:261-264`) only decides whether the
   skill is offered. The model decides whether now is right. That is the right path: the sense reports, the brain
   picks, the app only does it. An app that subscribes to `sound.heard` (`os/docs/control.md:95`) and starts
   singing on its own would be a second judge, so not that.
4. **What's missing.** See "Contract change" below: the beat and key fact (A), singing (B, C), and an action for
   the lamp's own pick to reach an app tool (D).
5. **Copyright.** See below.
6. **Latency.** See below. Real-time accompaniment isn't possible on this path. The plan is short phrases timed to
   the beat.

## Contract change needed (first-hey assigns the numbers; one note each, `os/docs/contract/0.5xx.md`)

| | Program (owner) | Fact or action | Why |
|---|---|---|---|
| A | `pai-ears` | new topic **`ears/music`**, latest, every 500 ms, lasting 1.5 s: `{status, bpm, beat_at_us, bar_at_us?, beats_per_bar?, key?, own_voice, tempo_sure, key_sure}` | a fact the model and the app are missing: where the beat falls and the key |
| B | `pai-ears` | `ears/classes` `scores.singing`: the highest of Singing (24), Choir (25), Child singing (29), Rapping (31), Humming (32); not Synthetic singing (30). Added to version 1, as `door` was, `#[serde(default)]` | a voice singing in the room, now visible only when it makes the top 5 |
| C | `pai-world` | `world/state.heard`: `singing_ms_ago` (like `laughed_ms_ago`) and, while music is told, `music_beat: {bpm, key}` | the brain sees them beside `speaking` and `music_playing_s` |
| D | `pai-skills` + `pai-control` (PM) | an app's companion skill (`apps.md:121`; "this build places no companion skill", `:277`) gets a step `[[do]] app = { tool = "sing_along" }`, run through `pai-control`'s `apps/call` as the voice runs a call (`os/docs/apps.md:400`) | an action the lamp's own pick can't ask for today |
| E | `pai-control` | door event **`music.beat`** from `ears/music`, grant `sound`, like `sound.heard` | the app reads a fresh beat at the moment it starts, not a model-relayed one that is seconds old |

**A, precisely (Rust, `os/crates/ears`; not built here).**

- **Tempo and beat.**
  - Input: the same 16 kHz mono blocks the classifier gets.
  - Onset strength: spectral flux, half-wave rectified, on a 1024-point FFT with a 10 ms hop (the classifier's
    HOP is 160).
  - Tempo: autocorrelation over the last 8 s, peaks searched from 40 to 240 bpm, with a log-Gaussian prior around
    120 bpm (standard signal processing, design rules §2).
  - Phase: a comb filter at that period gives `beat_at_us`, the newest beat on the capture clock, which
    `ears/classes`' `window` already uses.
  - Bar: 3 or 4 beats per bar from accent periodicity. `bar_at_us` is sent only when `tempo_sure` is high enough.
- **Key.**
  - Chroma from a 4096-point FFT (about 3.9 Hz bins at 16 kHz, usable from about 100 Hz), smoothed over 8 s.
  - Correlated against Krumhansl major and minor profiles. `key` is like "A minor".
- **When it is sent.**
  - It goes out while the classifier's music score is at its own bar (`MUSIC_HEARD` 0.5, `classes.rs:130`);
    otherwise it is `status: unavailable` with a reason, as `ears/classes` does.
  - In windows with `own_voice: present`, the old values are kept and marked `own_voice: present`, never
    recomputed from the lamp's own singing.
  - It reports facts only. Nobody's "join now" is in it.
- **Privacy.** Like `ears/classes`: the privacy gate holds it, and no audio is kept or sent.
- **Tests.** Synthetic click and chord WAVs made from our own notes at 60, 92, 120 and 174 bpm, in C major and
  A minor (fixtures beside `crates/ears/examples/score_wav.rs`). Target: tempo within ±1 bpm, phase within ±30 ms.

Draft note, `0.5xx.md`:
> `ears/music` is new. `pai-ears` says the room's music's tempo, the time of its newest beat (and of a bar's first
> beat when it is sure), and its key, every 500 ms, while the music score holds. It is a fact, with the capture
> clock's times. Nobody reacts to it by rule. `pai-world` carries `heard.music_beat` (C), `pai-control` gives apps
> `music.beat` (E). Why: a lamp that joins in with music must keep its key and its time, and nothing said either.
> Written by `pai-ears`, read by `pai-world` and `pai-control`.

**Rules this adds.** The app adds none that decide behaviour. These numbers are in it:

- plumbing: the door's `move` limits (step 40 to 1,000 ms, a move of 1.5 to 10 s); `FACT_LASTS_S` = the topic's
  lifespan; `SING_ALONG_LATENCY_MS`, a measured hardware delay;
- the voice's range, G3 to F#4;
- the sway's size;
- the default of 4 phrases, used when the model names none. PM: keep it, or make `phrases` required?

A's tempo prior and bars are signal processing.

## The skill page (for the companion skill, once D exists)

```markdown
---
name: sing-along
description: When music plays in the room, or you sing, the lamp may hum along in its own la-la tune, in the music's key and on its beat, and sway; the words only for an old song it knows. A hand on its head stops it.
when: Joins in, humming and swaying, with music playing or a person singing at the desk, when they would enjoy company in it.
---

# Sing along

When music plays or you sing, the lamp may join in. It hums a short tune of its own ("doo, da-da, mm") in the
music's key, coming in on the beat, and sways a little. After a verse it lets the music go on without it.

The lamp decides by itself when it fits, from what it knows of the moment and the sentence above (`when`). No
timer or trigger starts it.

- It hums its own tune, never the song you are playing: it hears only the music's key and its beat. It sings words
  only for an old song in its own songbook, when you name it ("sing Twinkle with me").
- Never while you talk to it or someone else, on a call, or while the lamp is private, paused or muted.
- A hand on its head, or "stop", stops it at once.

It keeps nothing of what it heard: no recording, no notes of the music. Its singing voice is made by the singing
server the lamp is set up with, which receives only the lamp's own tune.

Say "not today" and it leaves the music alone until tomorrow; "stop singing along" turns it off until you say "turn
it back on".

An installable skill: its owner puts it on from the Skills Store and takes it off. Not in the product.

If asked about it, the lamp says something like: "When you play music, I sometimes hum along. Just my own little
tune, never the song itself."
```

Its `skill.toml`, sketched: `needs = ["voice", "body"]`, `kind = "installable"`, `[permissions] speak = true, body =
true`. A start `ears/classes scores.music above` with `for` gives `SkillNeed::Music`, so it is offered only while
music plays, with no `between` (`needed.rs:311`: one run per spell of music). The `[[do]] app` step (D) is the open
part. The "a person singing" half has no number until B and C land; it stays in `when` alone.

## Copyright: what is safe and why

| | Safe? | Why |
|---|---|---|
| Hum vocables on a motif the lamp made, from the music's **key and tempo only** | yes | Key and tempo aren't protected expression. The motif comes from a seed and the key's five-note scale (`harmony.py`), and no note of the music comes in. A test checks this through the function's signature (`test_nothing_of_the_music_but_its_key_can_come_in`). |
| Sway and light on the beat | yes | Movement to a beat copies nothing. |
| Words and tune of a song in sing's own catalog, or the owner's `mine/` (`sing/app.py:58-59`) | yes | Public domain, already vetted by sing's free check. Sing-along only uses `find` on its catalog. It never runs `look_up` while music plays (tested), and a found song keeps sing's pre-1930 rule. |
| Following the playing song's melody note for note, a "harmony a third above" it, or its rhythm | **no** | That is a derivative of the melody, even with "la" for words. |
| Lyrics of the music playing, or naming it by fingerprint | **no** | Copyrighted words. Fingerprinting would send room audio to a third party (privacy too). |
| Recording or keeping the room's music | **no** | Nothing is kept. `ears` keeps no audio. |

The person's own singing: the lamp hums under it in the key (B and C), never repeats their words or tune.

## Latency

| Stage | Time | Evidence |
|---|---|---|
| Music to a scored window | 0.5 to 1.5 s | patch 0.96 s, hop 0.5 s, `classes.rs:137-140` |
| Window to `heard.music_playing_s` | 10 s held | `brain_world.rs:795` |
| Picker asks, on a change | 1.4 s median, 1 in 5 over 10 s | `thought.md:1076,1079` |
| Tool call, then queued at the server | ≤ 3.5 s (call answered within 4.5 s) | `sing/app.py:436-440`, `apps.md:400` |
| First clip on the lamp | about 2.5 s after the call | `sdk/apps/sing/README.md:23` |
| Wait for the next downbeat | ≤ 1 bar (2 s at 120 bpm) | `beat.Grid.next_onset` |
| `sound` ask to the speaker | **unknown, to measure** | `SING_ALONG_LATENCY_MS` |

That is roughly 15 to 30 s from music starting to the first hum: fine for "joining in", impossible for live
accompaniment. There is no stream (`speaker.stream` is refused on brain-v3, `sing/app.py:9`), so a sound is played
as uploaded clips. The plan:

1. Phrases two bars long, built to an exact number of beats.
2. The first one is sent at `onset - latency`, so it is heard on a downbeat.
3. Each next clip is chained by sing's singer (`sing/app.py:561-568`: the voice queues it about 50 ms before the
   last one ends).

Drift: with a 1 bpm error at 120 bpm, a 4-phrase verse (16 s) ends about 0.13 s off. Two ways to limit it: ask A for
0.1 bpm precision, and later re-anchor each phrase to a fresh `music.beat`. While the lamp sings its own windows are
deaf, so a fresh beat needs the gaps between phrases or the echo-cancelled mic (question 2).

## Test plan on the real lamp (the team's test lamp, under its lock)

1. **Unit tests** (done): `python3 -I -m unittest discover -s sdk/apps/sing-along/tests`, 20 tests, no network.
2. **Install.** As sing's README says, with `entry.env` set to `ENTRY=sing_along.app`, the sing route's key and
   voice, and grants `speak` and `body`. The package carries `sing/` beside `sing_along/` (a `pack.py` like sing's
   is still to write).
3. **Measure play latency.**
   - Ask `sound` for a clip that starts with a click, and log `time.monotonic()` when the ask is sent.
   - Record the speaker with a mic beside the lamp and read the onset.
   - Do it 20 times. The median goes into `SING_ALONG_LATENCY_MS`.
4. **In time.**
   - Play test tracks we made ourselves from our own notes (click plus chords, 92 and 120 bpm, C major and A minor),
     never commercial music.
   - Until A and E land, ask by voice ("Hey Lamp, sing along, it's in A minor at 120") so the call carries the key
     and bpm.
   - Record and measure each hum phrase's onset against the track's bars. Target: |offset| ≤ 60 ms on the first
     phrase, ≤ 120 ms on the fourth.
5. **Stops.**
   - A pet or hold stops it within 300 ms, and the server is told to cancel the lines not yet sung.
   - "stop" stops it, and so does a cut line (`done: cut_short`).
6. **Loudness.** The hum stays under the file-sound cap (sing's `wav_of`). Check it isn't drowned out by the music
   (#13196).
7. **Living-thing review.** Film it before and after, with the PM. Look at: whether it reads as joining in or as a
   machine, whether the sway is too big, and whether a verse is too long.
8. **After A to E.** Play music for over 10 s with somebody at the desk. Check that the picker offers `sing-along`
   with `Now: music for N s … (met)`, and that it picks it some of the time, not every time.

## Open questions

1. **PM, D.** How should the lamp's own pick reach an app's tool: a companion skill with an `app` step,
   `pai-thought` offering app tools directly, or something else? Until it's decided, sing-along runs only when a
   person asks.
2. **ears owner, A.** Can beat and key tracking run on the echo-cancelled mic while the lamp itself sounds
   (`sound/src/reference.rs` `EchoProcessor`)? Or is the music lost while it sings? Is the capture clock's `*_us`
   the same CLOCK_MONOTONIC that apps' `time.monotonic()` reads?
3. **eyes owner.** Does Silero's gate open for singing, so `lips.fit` is read while somebody sings? If not, should
   ASD also run while `scores.singing` holds? That would be a fact for the brain, not a "singing" verdict.
4. **singing server.** Can it sing a rest, so phrases breathe while staying exact in length? Does `transpose: 0`
   keep the written key exactly?
5. ~~**pai-control.** Degrees or counts for `move`?~~ Counts (`control.md:127`, `body/src/moves.rs`); `beat.sway`
   converts, and takes the body's lease first (`no_lease` otherwise).
6. **PM.** Should a sung public-domain song be moved into the music's key? That needs the song's own key, which
   the catalog doesn't record.
