# A reference that stays put

> **Software V3.** For echo cancellation see [`pai-sound`](programs/pai-sound.md). The `pai-voice` flags on this page apply to the earlier implementation.

Task 10 of the running list ([work-split.md](work-split.md)), by the second
builder, 2026-10-14. Built and measured on a laptop and its Linux virtual
machine; nothing here ran on a lamp.

The echo canceller (WebRTC's AEC3, the `sonora` port) is handed the
speaker's sound and learns where in it the lamp's echo lies in the
microphone. Its linear filter removes the echo only while it stays there.
On lamp-4ace it did not: against the speaker samples handed to the
canceller, the lamp's own voice reached the second microphone 91 ms late at
one moment and 129 ms late 23 s later, in steps of about 5.4 ms, and then
stepped back and forth by one such step every few seconds
([duplex-listening.md](duplex-listening.md), "On lamp-4ace, 2026-10-14").
While the canceller re-learns, its suppressor does the work and takes a
person with the echo.

`pai_audio::steady::SteadyReference` stands between the reference and the
canceller and holds the echo in one place as the canceller sees it. Since 26
December 2026 it knows the microphone's jumps beforehand, because they keep a
beat ([below](#the-beat-26-december-2026)). `pai-sound` always uses it. In
`pai-voice` it is off unless asked for (`--echo-reference steady`).

What this page says of 14 October was measured with the follower of that day,
which looked for the echo anew after each jump. It is gone.

## The beat (26 December 2026)

By Echo, on four recordings of one lamp: microphone 2 before any canceller,
beside what the speaker was given (`tools/echo-pair`). Three have 40 "stop"s
from another player over the story; in the fourth the lamp speaks alone.

**Microphone 2 gives a block of 5.3 ms every 3.328 s. From about 40 s after it
is opened it also takes two blocks every 5.785 s.** All four recordings agree on
both, 0.99 of 1, and 90% of the jumps lie within 0.15 s of the beat, seen every
0.1 s. On lamp-4ace in October the echo went from 91 to 129 ms in 23 s: seven
such blocks, one every 3.3 s. So the beat seems to be the chip's. Raw sound of a
second lamp has not been looked at.

**What it does** (`crates/audio/src/place.rs`):

- Ten times a second it compares the last 400 ms of the microphone with what
  the speaker was given, and keeps the likeliest way through all these looks.
  What that way says of the moment 0.9 s ago is nearly certain: right 99% of the
  time and more.
- The jumps on that way teach the two beats. A beat is believed from the second
  jump on, and only while its jumps agree.
- The place now is the certain one, less the beats up to then, plus the beats up
  to now. So a jump is known as it comes, and also after a pause in which the
  lamp was silent.
- **A microphone without a beat** is followed as it is found, 0.9 s late, and
  nothing is made up.

**Real "stop"s heard / its own voice taken for one,** `pai-stop` at its bar of
0.7 on `mic2/over_voice`:

| Recording | Canceller as given | With the beat |
|---|---:|---:|
| volume 71, 40 "stop"s | 11 / 1 | 24 / 1 |
| volume 35, 40 "stop"s | 29 / 0 | 33 / 0 |
| volume 35, 40 more | 27 / 1 | 33 / 0 |
| volume 35, the lamp alone for 205 s | – / 1 | – / 0 |

Five builds that differ in small things gave 23 to 26 at volume 71, 65 to 69 of
the 80 at 35, and 0 to 4 false ones in all four together. So more real ones is
sure, and fewer false ones is not.

**What is left of the lamp's own voice while it speaks alone:** stretches of 100 ms
and more above −45 dBFS, a minute.

| Recording | Sound | As given | Follower of October | With the beat |
|---|---|---:|---:|---:|
| volume 71, 145 s | `mic2/audio` | 20 | 20 | 4 |
| volume 71, 145 s | `mic2/over_voice` | 84 | 106 | 18 |
| volume 35, 200 s | `mic2/audio` | 10 | 16 | 4 |
| volume 35, 200 s | `mic2/over_voice` | 61 | 95 | 29 |

October's follower left more than no follower at all, which fits what was played
on lamp-4ace that day: 35 pauses for nothing against 3.

**Whose a sound is, is judged by the reference as the speaker was given it.** Only the
canceller gets the one that moves with the echo. When both had it, each move looked
like a person, and the lamp's own voice opened more than twice as many lines. On nine
recordings (21 minutes of the lamp alone, 280 "stop"s; `pai-hear`'s own line opener):

| | As given | Both by the beat | Canceller by the beat, judge as given |
|---|---:|---:|---:|
| "stop"s heard, `own`, bar 0.7 | 126 | 177 | 177 |
| its own voice taken for one | 8 | 11 | 11 |
| lines its own voice opens, `mic2/over_voice` | 44 | 100 | 47 |
| lines its own voice opens, `mic2/audio` | 9 | 33 | 17 |

**The reference jumps with the microphone.** At first it began to move when the jump was
heard, and took three blocks over it. But what the canceller is given is heard 20 ms
later, so for about 50 ms at every jump the two didn't fit, and the lamp's own voice came
through. Now the delay is the one the echo will have when it is heard, sample by sample,
and changes at once. On the same nine recordings (15.6 minutes in which the lamp speaks
and nobody else; 280 "stop"s):

| | As given | Moved when heard | Moved with the jump |
|---|---:|---:|---:|
| leaks in `mic2/audio` not known as its own (over -30 dBFS, 40 ms or more) | 38 | 22 | 5 |
| lines its own voice opens, `mic2/audio` | 9 | 17 | 6 |
| the same, `mic2/over_voice` | 44 | 47 | 25 |
| "stop"s heard, `own`, bar 0.7 | 126 | 177 | 181 |
| its own voice taken for one | 8 | 11 | 9 |

With each jump's moment found afterwards from the recording, 2 leaks and 3 lines are left:
so little more is to be had from a better beat.

**Through a silence** the place goes on by what is known (Reviewer 4 found that it didn't: by the
two beats alone it moved 0.24 ms a second, always the same way). Between the jumps the echo slides,
in nine recordings by 0.068 ms a second and never more than 0.7 ms off that line. It is learned while
the lamp speaks. On a running lamp the ring that keeps the speaker's sound beside the microphone
moves the echo too, and says by how much (`EchoProcessor::read_at`). With the lamp's sound and the
microphone blanked for a while in nineteen places of seven recordings, in the first 0.8 s after it:

| Quiet | By the beats alone | Now |
|---|---:|---:|
| 60 s | 4.2 to 4.3 ms off | at most 0.1 ms |
| 100 to 160 s | 6.9 to 11.0 | at most 0.2 |
| 220 s | 15.1 to 15.2 | at most 0.3 |

**Only both beats together tell a silence** (Sounds found it): they are one buffer's, which stays within
its bounds, and one beat alone carries the place away for good, 1.6 ms a second. While one isn't known, as
after a first answer of eight seconds or on a chip whose beats are 3% longer, the place stays through a
silence where the lamp was heard last. A test plays such answers and quiets of up to ten minutes behind
the real ring: never further off than staying, and with both known at most 1.5 ms.

**What nobody can know yet:** a microphone opened afresh only gives at first, 12 or 13 blocks in some 42 s,
until its buffer is full; one that was open just before takes from the start. So in a silence in that first
minute the echo moves away by up to 72 ms, and is found again within about a second of the next answer, as
without any beat.

The nine recordings count as before: 5 leaks, 7 and 31 lines, 183 "stop"s, 3 false ones.

**Microphone 1 can't say whose a scrap is.** It stands still, and hears the lamp so much
louder than a person that it takes most people's lines for the lamp's too (60 of 81).

**The cost on lamp-4ace** (26 December, `beat_probe`, 6,000 blocks, before the move was
made at once): 2.4 ms a block in the mean against 2.2, the longest 6.9 against 5.1.

**Not shown:** another lamp.

## What exists and what we take

- **WebRTC's AEC3** (what the lamp runs) estimates the delay itself and
  re-converges when it changes. It assumes the render and capture streams
  run on one clock; keeping them so is left to the audio layer under it.
  Taken as it is: nothing in the canceller changes.
- **PulseAudio's echo-cancel module** keeps a speaker and a microphone on
  different cards together by measuring how far apart their buffers are and
  resampling to hold that steady (its `adjust_time` and `adjust_threshold`
  settings; read from its documentation, not measured here). PipeWire's
  echo canceller relies on its graph clock and adaptive resampling to the
  same end. Taken: the idea of resampling the reference to hold the echo
  still. Not taken: steering by buffer levels. Here what moves the echo is
  not in any buffer the lamp can read (below).
- **Phones and desktop assistants** take the reference from the same clock
  as the microphone, often in the audio hardware. The lamp's first
  microphone is on the speaker's card and its echo did not move by more
  than 0.1 ms; its second, the one used, is not.
- **The lamp's own capture-clocked reference** (`--reference-clock
  capture`, `crate::drift`) already resamples the reference onto the
  capture clock and keeps its ring at a steady fill. Taken: its
  interpolator, and the place in the voice where the reference meets the
  canceller.

## Why the echo moves, as far as the code says

These are readings of the code against what was recorded, not
measurements.

- **Not the speaker's queue, in the mode the lamp runs.** The speaker holds
  at most 960 frames (40 ms) accepted and unplayed, filled a period at a
  time, which is the size of the swing recorded. But with `--reference-clock
  capture` every frame the speaker accepts goes into the ring, so a jump in
  its queue is a jump in the ring too and leaves where the echo sits
  unchanged; the ring's controller then drains the extra over about ten
  seconds (at most 500 ppm). That makes a slow slide, not a step.
- **The steps are on the microphone's side, most likely.** Steps of about
  5.4 ms that go back and forth every few seconds, on the second microphone
  only, a USB device with an asynchronous endpoint and a chip of its own,
  while the first microphone on the speaker's clock held still: that is the
  second microphone's own buffering giving or taking a block. Nothing the
  lamp reads reports it.
- **The delay hint does not carry it either.** In capture-clocked mode the
  hint the voice passes the canceller is the speaker's queue less the
  frames waiting in the ring, floored at zero, plus the capture delay. The
  ring holds about 1,200 frames and the queue at most 960, so that part is
  always zero: the hint is the capture delay alone.

So the steady reference finds the echo from the sound itself, and needs
nothing from the speaker or the microphone's driver.

## What it does

- [`EchoPlace`](#the-beat-26-december-2026) says how long after the newest
  render the echo arrives.
- Once it has found the echo, the reference is delayed so that the
  canceller finds the echo 20 ms after it (`HOLD_FRAMES`), and that delay
  goes with the echo.
- The delay is the one the echo will have 20 ms on, by the beats, and changes
  at once, as the microphone does. Between two samples `drift`'s windowed-sinc
  interpolator reads. Until the echo is first found the reference passes 0.5 ms
  late, the least the interpolator needs.
- Where it holds the echo depends only on where the echo is found now, so a
  first match that was wrong costs time and nothing after.
- The delay hint given to the canceller shrinks by the delay applied. The
  canceller alone sees the delayed reference; the echo evidence and the
  speaker plays what it is given.
- Bounded: rings of fixed length, no allocation after construction, no clock,
  no I/O. On reset of the canceller it is reset too.

## The rig

`crates/audio/tests/it/steady_reference.rs`, no lamp in it:

- **The lamp's voice**: speech-like sound made in the test (a voice source
  at 205 Hz through moving formants, consonant noise, syllables, pauses), at
  24 kHz, as the speaker is given it.
- **The speaker** plays it on a clock 98 ppm fast (as measured on
  lamp-4ace) and accepts it in 240-frame packets with two packets queued.
- **The path**: a direct sound and four reflections over 15 ms, and a delay
  that jumps as the microphone does: 85.6 ms, from 10 s on one block later
  every 3.328 s, and from 40 s on two blocks earlier every 5.785 s. One scene adds a distortion that makes half of the echo not a
  linear copy.
- **The microphone** at 16 kHz on a clock 200 ppm slow (300 ppm from the
  speaker), a −63 dBFS noise floor, the echo at −14 dBFS.
- **A person** at 118 Hz speaks over the lamp six times for 1.5 s, level
  with the echo or 15 dB under it, and once alone at the end.
- **The voice's side** is the capture-clocked reference as the lamp runs it:
  accepted packets into `drift::Resampler`, one render block read for each
  capture block at the rate `drift::Controller` asks, as
  `ReferenceAssembly::render_for_capture` does.

Measured, from the rig's own ground truth: how much of the echo the
canceller takes off while only the lamp speaks (median of 1 s windows); how
much of the person it leaves while both speak and while the person is alone
(the person's part of the output against the person passed alone through a
canceller that hears no lamp, so the canceller's own filtering counts as
nothing lost); and where the echo sits as the canceller sees it.

## The two measures, as given and steady

`cargo test --release -p pai-audio --test it steady_reference:: -- --include-ignored --nocapture`:
the rig is deterministic; 60 s
scenes, the first 6 s not measured. The figures are of 26 December, on an
M-series Mac.

| Echo | Reference | Person against echo | Echo removed | Person kept, over the lamp | Person kept, alone | Echo as the canceller sees it (ms) | Within 1 ms | Canceller's estimate (ms) |
|---|---|---|---|---|---|---|---|---|
| still | AsGiven | 0 dB | 45.0 dB | -3.8 dB | 0.0 dB | 36.7 to 45.2 | 24% | 28 to 40 |
| still | AsGiven | -15 dB | 45.1 dB | -9.4 dB | 0.0 dB | 36.7 to 45.2 | 24% | 28 to 40 |
| still | Steady | 0 dB | 47.0 dB | -3.4 dB | 0.0 dB | 20.2 to 20.5 | 100% | 12 to 16 |
| still | Steady | -15 dB | 46.2 dB | -7.8 dB | 0.0 dB | 20.2 to 20.5 | 100% | 16 to 16 |
| moving | AsGiven | 0 dB | 47.4 dB | -4.1 dB | 0.0 dB | 36.7 to 95.9 | 6% | 28 to 100 |
| moving | AsGiven | -15 dB | 46.8 dB | -10.1 dB | 0.0 dB | 36.7 to 95.9 | 6% | 28 to 92 |
| moving | Steady | 0 dB | 46.7 dB | -3.1 dB | 0.0 dB | 9.6 to 25.8 | 90% | 4 to 16 |
| moving | Steady | -15 dB | 47.3 dB | -7.0 dB | 0.0 dB | 9.6 to 25.8 | 90% | 4 to 16 |
| moving, half of it not linear | AsGiven | 0 dB | 44.2 dB | -4.3 dB | 0.0 dB | 36.7 to 95.9 | 6% | 28 to 96 |
| moving, half of it not linear | AsGiven | -15 dB | 44.9 dB | -9.5 dB | 0.0 dB | 36.7 to 95.9 | 6% | 28 to 96 |
| moving, half of it not linear | Steady | 0 dB | 42.1 dB | -4.4 dB | 0.0 dB | 4.4 to 25.8 | 90% | 0 to 16 |
| moving, half of it not linear | Steady | -15 dB | 40.2 dB | -8.5 dB | 0.0 dB | 4.4 to 25.8 | 90% | 0 to 16 |

A person alone was kept at 0.0 dB in every scene, before and after.

On this rig the canceller copes with a moving echo better than on the lamp, so
the rig shows only that the echo stays put, and that a person over the lamp is kept
as well or a little better (-0.1 to 3.1 dB). In the hardest scene 4.7 dB less of the echo is
removed. What it gains on the lamp's own sound is in the recordings above.

The default tests (`cargo test -p pai-audio`) hold that: as given the echo moves
over more than 40 ms; steadied it is within 1 ms of where it is held for more than
85% of a 45 s scene (89% measured). Once the beats are known it is so in 99% (97% when the move began at the jump). `place.rs` tests a microphone on its beat, one
without a beat, one that stands still, and a pause of ten seconds.

## On the lamp (14 October 2026, with the follower of that day)

Wiring, for the first builder: where the capture worker makes its
`EchoProcessor::new(noise_suppression)`, make it
`EchoProcessor::with_reference(noise_suppression, Reference::Steady)` behind
a voice option (for example `--steady-reference`), off unless set.

Before that, over the recordings of 2026-10-14 (or any recorded with the
audio diagnostics), run the replay twice:

```sh
pai-audio replay-aec RUN artifacts/replay-given
pai-audio replay-aec RUN artifacts/replay-steady --steady-reference
```

Each segment of `report.json` now says, over the blocks while the lamp was
sounding (`lamp_sounding_blocks`): `lamp_sounding_echo_removed_db`,
`lamp_sounding_internal_alignment_ms` (the canceller's own estimate, lowest
and highest) and `lamp_sounding_internal_alignment_changes`, and with the
option `steady_delay_ms`. Each `capture_pair` in `operations.jsonl` carries
`steady_reference` (the delay applied, its target, and the echo's delay as
followed). What it should show: the canceller's estimate within a few
milliseconds and changing rarely with the option, against 80 to 128 ms as
given; and in the played-word runs, the words over the lamp louder in
`segment-*-aec_only.wav` with the option than without. The person's words
are in the echo-removed figure too, so compare the files by ear at the
words.

**Where it is most likely to be wrong on the lamp:** the follower. It needs
a linear fit at one alignment to explain at least half of the microphone's
energy, and on the second microphone little of the echo is a linear copy
(1.8 to 14.3 dB of possible linear removal, median under 7). Where it
explains less, the follower keeps its last delay, and the reference stays
as it was; where a match one pitch period of Gemini's voice away explains
more, it may hold that for a while. The replay's `steady_reference.echo_ms`
over time shows which: it should step as the recording's echo stepped, by
about 5.4 ms.

## Taken by the first builder (2026-10-14)

On `main` as it was made (`64ebb8b33`); the audio crate's tests
pass on the first builder's Mac (153, two ignored) and clippy is clean.

**The replay could not be used on the lamp's recordings.** `pai-audio
replay-aec` was run over four of the recordings of 2026-10-14
(`cut-a`, `cut-b`, `cut-c`, `cut-d`: words played over the lamp's voice),
as given and with `--steady-reference`. Three stopped at once with
`insufficient_evidence_for_dsp_replay` and no frame replayed ("stopped at
first unsupported/ambiguous boundary: capture/analysis cursor, phase
count or clock continuity is insufficient"), and the fourth could not
read the recording's events. Those recordings were made as the lamp
runs, with the capture-clocked reference, and the replay does not take
them as they are. So nothing was learned from a replay, in either
direction.

**So it is wired, to be measured live.** The voice has
`--echo-reference steady` (`EchoReference` in
`crates/voice/src/options.rs`), which reaches only the capture worker and
makes its canceller with `Reference::Steady`. Without the flag every
argument and every canceller is what it was. It is not on the lamp's
unit. The measure that counts is the one the lamp fails today: of ten
sentences and seven short words played over its own voice with nobody
in the office (`cutins.sh`), how many stop it, with and without the
flag, the same evening.

## The replay takes the lamp's recordings (task 20, 2026-10-14)

`pai-audio replay-aec` now follows a recording made with the
capture-clocked reference, as the lamp runs, through to its end.

- **How it knows.** The session's `events.jsonl` says, in its `run_start`,
  `reference_clock` (`fixed` or `capture`) and `echo_reference`. A session
  too old to say is known by its first capture record: a capture-clocked
  ring has read nothing past its lead there, a fixed margin has already
  taken the prime. `report.json` says which (`reference_clock`,
  `reference_clock_from`).
- **What it does.** It rebuilds the voice's ring from what the recording
  kept, as `ReferenceAssembly` builds it (`crates/voice/src/reference.rs`):
  at each start or reset, the lead and the prime, all silence; before each
  capture block, every frame the speaker had accepted by then
  (`reference.accepted_through`); one block taken for the canceller; then
  the rate for the next, from the ring's fill and the frames owed since the
  last packet (`reference.analysed_at_us` less `reference.accepted_at_us`,
  at most 20 ms). After each block its cursor must be the lamp's
  (`reference.analysed_through`). The canceller is given the same blocks in
  the same order as on the lamp, so its output is the lamp's, sample for
  sample.
- **Where it cannot follow** it stops at that capture record, says which
  and why in `limitations` ("capture record N: …"), and keeps every block
  before it, written out as usual.
- **The session's events** are read a line at a time (up to 4 GiB), keeping
  only the diagnostics' start and receipt and the run's start. A last line
  cut off part way, as when the lamp is stopped mid-write, is not read and
  is reported (`events_cut_off`); a line over 64 KiB is passed over and
  counted (`events_long_lines`); any other line that is not JSON is an
  error naming its number.
- **Which reference.** Without an option the replay gives the canceller the
  reference the recorded voice used (`echo_reference`). `--steady-reference`
  or `--as-given-reference` chooses one.

Tested on recordings made in the tests as the voice makes them
(`crates/audio/tests/it/replay.rs`): a capture-clocked one of 300 blocks, the
speaker 1,000 ppm fast and every seventh packet late, replays whole and
gives the canceller's own output sample for sample; one with a reset in the
middle, two segments, both exact; one whose events end in a cut-off line;
one whose 61st capture record has its cursor moved by a frame, which stops
there, names the record and keeps the 60 blocks before it. Not tested on a
recording from a lamp: the voice's recorder is not run against scripted
devices in a capture-clocked session anywhere in the tests.

On the lamp's recordings, with nothing played by people in them:

```sh
pai-audio replay-aec RUN artifacts/replay-as-recorded
pai-audio replay-aec RUN artifacts/replay-steady --steady-reference
```

The first should say `replay_complete_for_recorded_capture: true` and,
for each segment, `aec_only_mismatched_samples_vs_recorded: 0` (the lamp
runs without noise suppression; with it, `aec_ns_…`). Then compare the two
reports' `lamp_sounding_internal_alignment_ms`, `…_changes` and
`lamp_sounding_echo_removed_db`, and listen to `segment-*-aec_only.wav` at
the words played over the lamp. A mismatch in the first is where the
replay and the lamp part: its `limitations` name the record.

**On lamp-4ace, 2026-10-14, 12:50 (first builder).** Last night's six
recordings of played scenes (cut-in scenes `cut-q`, `cut-a` to `cut-d`
and `both-a`, made between 05:19 and 05:33 with nobody in the office),
replayed on the lamp itself with the build of `03ebfbb3b`:

- As recorded: five of the six followed to their end
  (`replay_complete_for_recorded_capture: true`, one segment each) and
  gave the lamp's own canceller output sample for sample
  (`aec_only_mismatched_samples_vs_recorded: 0`). The sixth, `cut-c`, was
  never finished (its scene was stopped while it was being written; its
  `result.json` is empty and it has no `complete.json`), and the replay
  stopped on a bare JSON error. It now says "the recording was not
  finished" (first builder's mend, with a test). One run took 15.7 s for
  87 s of recording.
- Steady against as recorded, while the lamp sounds:

| Recording | Blocks with the lamp sounding | Echo removed, dB, as recorded → steady | Changes of the canceller's alignment, as recorded → steady |
|---|---|---|---|
| `cut-q` | 119 → 129 | 23.2 → 19.1 | 1 → 1 |
| `cut-a` | 4,460 → 4,470 | 14.6 → 13.1 | 7 → 7 |
| `cut-b` | 5,080 → 5,091 | 12.2 → 14.6 | 11 → 6 |
| `cut-d` | 5,484 → 5,482 | 13.4 → 16.2 | 11 → 6 |
| `both-a` | 4,969 → 4,968 | 13.2 → 13.4 | 10 → 18 |

So on the lamp's own sound it is not the clear gain the rig showed: it
holds the echo steadier and removes more of it in two of five, removes
less in two, and in the fifth moves it more. One run each, played voices,
the measures of the lamp's own echo only. What decides is what it does to
a person speaking over the lamp, which these numbers do not measure: that
is the played comparison of stops with the switch on and off.

## Played on lamp-4ace, off and on (2026-10-14, 18:00 to 19:35)

The measure the section above asked for. The voice `e93b96849` for the first
two runs and `41d09542f` for the other four (between them only the
attention and air notes changed, nothing in the audio crate or the
voice's hearing), with the fast end-of-turn model, in the office after hours with a few people still about; played
voices from the Mac's loudspeaker a metre away. Six runs, alternating
after the first two: off (`base2`), on (`steady2`), off, on, off, on. Each
run is ten story requests with a sentence spoken over the story about
four seconds into it (`cutins.sh`) and ten with one short word
(`shorts.sh`: seven that ask it to stop or wait, three listening sounds,
"Mm-hm", "Yeah", "Uh-huh"). Counted by `stops_count.py` (kept with the
played-test tools) from each scene's record: only scenes in which the lamp
had begun its answer before the second line are trials; it **stopped** if
it committed to the new turn within 4 s of the line; a **pause for
nothing** is a yield at any other time while it spoke; it **stopped
itself** if it committed before the line or more than 4 s after it.

| Echo reference | Sentences: stopped | Stop words: stopped | Listening sounds: stopped (should not) | Pauses for nothing | Stopped itself |
|---|---|---|---|---|---|
| As recorded (off), 3 runs | 13 of 28 | 5 of 17 | 2 of 8 | 3 in 53 trials | 0 |
| Steady (on), 3 runs | 14 of 27 | 5 of 16 | 2 of 9 | 35 in 52 trials | 6 |

Per run, sentences stopped: off 3 of 8, 4 of 10, 6 of 10; on 5 of 9, 5 of
8, 4 of 10. So with the steady reference the lamp is stopped by a person
no more often, and it hears its own voice far more: about one pause for
nothing in every scene and a half (each a halt of about a second, then the
story goes on), and six times it gave up its own story after hearing
itself as a word ("¿Qué haces?", "¿Qué?"). **It stays off on lamp-4ace.**
The rig's gain is real for the echo the rig makes; on the lamp, the echo
it leaves is the more speech-like.

## Not shown

Whether a person over the lamp is kept better: no recording of a person's words over the lamp was compared, and the played comparison above is loudspeaker voices only. The lamp; the lamp's second
microphone and its chip, which change the sound
in ways the rig does not copy; a person's voice; whether the 2 dB the rig
gives back is heard by anyone; the cost on the lamp's processor; the
steady reference inside a running voice. The causes of the movement are
read from the code and the recordings' description, not measured.
