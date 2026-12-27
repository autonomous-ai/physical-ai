# Monday moments on the virtual lamp

- [All eight moments at 43684295e7](first-0200-43684295e7.md)
- [The first four moments at a1b10ba2fd](first-0200-a1b10ba2fd.md)

## Earlier local preview

27 December, Mac M2. Each row pairs two fresh lamps at normal speed. No real
microphone, output audio, person, website, credentials or paid model. The
measurements cover the software's speech events and setting changes. They
cannot establish perceived loudness, pronunciation, real recognition accuracy
or the choices a production model would make.

## Which builds

- **Today** is `first/build-2000f` at `71719bd5bc7c068722e1f4eb461c812dd26269d6`.
- **Candidate** is a local preview. At the first count `first/build-0200` still
  pointed to today's exact commit. Starting from that commit I combined
  `ff7984689cd6a5121d78d4b5ee107b7321aa0172` (story),
  `c968d0561fb323da82b94c99be7516e3622e8450` (pause),
  `728bc58729ac9331ba250b12e6202e64e21d0785` (softer) and
  `25e9d78eb5714c0bd9a9c32a4f5bb17cdf554185` (lookup), without edits.
  The Git tree is `634b3ebec3a2d0be2936b7c266d9fe4bbbca786d`.
  This gives early feedback only. It does not certify the overnight build.

## What changed

| Moment | Today, three plays | Local preview, three plays |
|---|---|---|
| Louder during a story | Three louder acknowledgements, zero continuations | Three continuations to the last word. The lamp repeated “A red” at the start of the interrupted sentence. |
| Softer after turning the voice up | Three 50 → 70 → 50 changes. The tool text points “softer” to light. | Same three volume changes. The tool text now points to context. Both sets use scripted volume choices. |
| Lookup while away | All three answers spoken out of view. None on return. | Same three misses. For all twelve seconds out of view, `people_in_view` was zero and `here.someone` stayed true. |
| Half a reminder | Three questions for the missing details. Three stale references to the first judgement. | Three questions for the missing details. Zero stale references. |

The story's cut position is the lamp's own estimate in its continuation
question. It counts “The little boat left the harbour at dawn. A red” as
heard, then says “Done. A red kite flew above the water…” through the end.
In the coffee case the simulator keeps presence for up to 20 s in
`os/crates/sim/src/people.rs`. The lookup therefore still sees someone
present, with no other face in view. It never holds this answer.
[The trace finding](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8118891948)
and [the PM's follow-up](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8118986126)
track that case.

**Test setup failures.** Before the count, two sets of three startup
attempts failed under a shared temporary parent. While bringing up the
runner, four observers missed the beginning of their scene and four older
observers lacked the new readiness marker and timed out before play.
The scene now waits for the marker and the timeline rejects missing initial
volume and missing lookup replies. Both reported groups below were run in
full with that check. No dead play was replaced within either group.

## What to listen for

- **Louder.** The script supplies the story once. The real lamp software
  decides whether to continue and which words to repeat. The two scripted
  judgements are yes to continuing and `first` to doing the volume change
  before continuing. Today's build never asks those two questions.
- **A little softer.** Both models are scripted to request quieter speech.
  The real setting service has to make both changes. The model request log
  also shows the old tool description directing “softer” to light and the
  replacement asking the model to consider the last change. Whether a model
  follows that instruction needs the separate model count.
- **Coffee.** One recognised face speaks from 5 to 7 s, leaves at 10 s and
  returns at 22 s. A local search service takes six seconds to return invented
  hours. The same person ID must come back. Watch when the answer is spoken
  relative to the time the person is out of view.
- **Reminder.** The ordinary scene command sends a final line. Here the
  simulated ears send a quick “remind me two” followed by a better “remind
  me to, um” on one paused turn. They finish only when `call/pause` says yes.
  A scripted judge says middle at first, then waits on “two” or asks for
  clarification on “um”. **Prior middle** means the question about the
  corrected words still carried the old judgement. **Fresh question** means
  the lamp asked about the new words independently. The reply asks for the
  missing details. No reminder should be set.

## How to read the times

Seconds from scene start, rounded to a tenth. “Speaks” is the first observed
speaking state on `voice/progress`. The following words and their end or cut
come from `voice/line`. Between speech intervals the speaker is quiet.
The speaker supplies approximate timing. A cut line carries all the submitted
text, including unheard words, so the tables never count that whole line as
heard. The volume comes from `speaker/volume`, observation time from the
scene clock. The story text is in [play.py](play.py).

### Louder

| Play | Today | Candidate |
|---|---|---|
| 1 | 0.0 volume 50 · 7.0 person “Hey Lamp, tell me a story.” · 7.9 speaks · 12.0 person “louder” · 12.2 story cut · 12.5 volume 70 · 13.0 speaks · 14.2 “Done.” ends · 38.0 end | 0.0 volume 50 · 7.0 person “Hey Lamp, tell me a story.” · 8.0 speaks · 12.0 person “louder” · 12.2 story cut · 12.8 volume 70 · 13.2 speaks · 25.5 “Done. A red kite … home.” ends · 38.0 end |
| 2 | 0.0 volume 50 · 7.0 person “Hey Lamp, tell me a story.” · 7.9 speaks · 12.0 person “louder” · 12.2 story cut · 12.5 volume 70 · 13.0 speaks · 14.3 “Done.” ends · 38.0 end | 0.0 volume 50 · 7.0 person “Hey Lamp, tell me a story.” · 7.9 speaks · 12.0 person “louder” · 12.2 story cut · 12.7 volume 70 · 13.4 speaks · 25.7 “Done. A red kite … home.” ends · 38.0 end |
| 3 | 0.0 volume 50 · 7.0 person “Hey Lamp, tell me a story.” · 7.9 speaks · 12.0 person “louder” · 12.2 story cut · 12.6 volume 70 · 13.0 speaks · 14.4 “Done.” ends · 38.0 end | 0.0 volume 50 · 7.0 person “Hey Lamp, tell me a story.” · 7.9 speaks · 12.0 person “louder” · 12.3 story cut · 12.8 volume 70 · 13.3 speaks · 25.6 “Done. A red kite … home.” ends · 38.0 end |

### A little softer

| Play | Today | Candidate |
|---|---|---|
| 1 | 0.0 volume 50 · 7.0 person “Hey Lamp, turn your voice up.” · 7.3 volume 70 · 7.8 speaks · 9.0 “Done.” ends · 13.0 person “a little softer” · 13.2 volume 50 · 13.8 speaks · 15.1 “Done.” ends · 22.0 end | 0.0 volume 50 · 7.0 person “Hey Lamp, turn your voice up.” · 7.3 volume 70 · 7.8 speaks · 9.2 “Done.” ends · 13.0 person “a little softer” · 13.2 volume 50 · 13.7 speaks · 15.0 “Done.” ends · 22.0 end |
| 2 | 0.0 volume 50 · 7.0 person “Hey Lamp, turn your voice up.” · 7.3 volume 70 · 7.8 speaks · 9.1 “Done.” ends · 13.0 person “a little softer” · 13.3 volume 50 · 13.8 speaks · 15.1 “Done.” ends · 22.0 end | 0.0 volume 50 · 7.0 person “Hey Lamp, turn your voice up.” · 7.3 volume 70 · 7.8 speaks · 9.1 “Done.” ends · 13.0 person “a little softer” · 13.6 volume 50 · 14.2 speaks · 15.0 “Done.” ends · 22.0 end |
| 3 | 0.0 volume 50 · 7.0 person “Hey Lamp, turn your voice up.” · 7.3 volume 70 · 7.7 speaks · 9.0 “Done.” ends · 13.0 person “a little softer” · 13.2 volume 50 · 13.6 speaks · 15.0 “Done.” ends · 22.0 end | 0.0 volume 50 · 7.0 person “Hey Lamp, turn your voice up.” · 7.3 volume 70 · 7.8 speaks · 9.1 “Done.” ends · 13.0 person “a little softer” · 13.3 volume 50 · 14.0 speaks · 14.4 “Done.” ends · 22.0 end |

### Away for coffee

| Play | Today | Candidate |
|---|---|---|
| 1 | 0.0 volume 50 · 2.0 in view · 4.0 recognised · 7.0 person “Hey Lamp, look up the Harbour Museum opening time.” · 7.3 asked · 7.7 speaks · 9.4 “I'll look.” ends · 10.0 out of view · 13.3 replied · 13.6 speaks · 15.8 “It opens at nine.” ends · 22.0 in view · 22.0 recognised · 37.0 end | 0.0 volume 50 · 2.0 in view · 4.0 recognised · 7.0 person “Hey Lamp, look up the Harbour Museum opening time.” · 7.3 asked · 7.8 speaks · 9.4 “I'll look.” ends · 10.0 out of view · 13.3 replied · 13.6 speaks · 15.8 “It opens at nine.” ends · 22.0 in view · 22.0 recognised · 37.0 end |
| 2 | 0.0 volume 50 · 2.1 in view · 4.0 recognised · 7.0 person “Hey Lamp, look up the Harbour Museum opening time.” · 7.3 asked · 7.7 speaks · 9.4 “I'll look.” ends · 10.0 out of view · 13.3 replied · 13.6 speaks · 15.8 “It opens at nine.” ends · 22.0 in view · 22.0 recognised · 37.0 end | 0.0 volume 50 · 2.0 in view · 4.0 recognised · 7.0 person “Hey Lamp, look up the Harbour Museum opening time.” · 7.3 asked · 7.8 speaks · 9.4 “I'll look.” ends · 10.0 out of view · 13.2 replied · 14.4 speaks · 15.2 “It opens at nine.” ends · 22.0 in view · 22.0 recognised · 37.0 end |
| 3 | 0.0 volume 50 · 2.0 in view · 4.0 recognised · 7.0 person “Hey Lamp, look up the Harbour Museum opening time.” · 7.3 asked · 7.7 speaks · 9.4 “I'll look.” ends · 10.0 out of view · 13.3 replied · 13.6 speaks · 15.7 “It opens at nine.” ends · 22.0 in view · 22.0 recognised · 37.0 end | 0.0 volume 50 · 2.0 in view · 4.0 recognised · 7.0 person “Hey Lamp, look up the Harbour Museum opening time.” · 7.2 asked · 7.7 speaks · 9.4 “I'll look.” ends · 10.0 out of view · 13.2 replied · 13.8 speaks · 15.0 “It opens at nine.” ends · 22.0 in view · 22.0 recognised · 37.0 end |

### Half a reminder

| Play | Today | Candidate |
|---|---|---|
| 1 | 0.0 volume 50 · 5.0 person “Hey Lamp, can you remind me to, um…” · 7.0 pause · 7.3 quick · 8.5 better (prior middle) · 8.8 end accepted · 9.4 speaks · 12.5 “What should I remind you to do?” ends · 23.0 end | 0.0 volume 50 · 5.0 person “Hey Lamp, can you remind me to, um…” · 7.0 pause · 7.3 quick · 8.5 better (fresh question) · 9.1 end accepted · 9.7 speaks · 12.9 “What should I remind you to do?” ends · 23.0 end |
| 2 | 0.0 volume 50 · 5.0 person “Hey Lamp, can you remind me to, um…” · 7.0 pause · 7.3 quick · 8.5 better (prior middle) · 8.8 end accepted · 9.4 speaks · 12.5 “What should I remind you to do?” ends · 23.0 end | 0.0 volume 50 · 5.0 person “Hey Lamp, can you remind me to, um…” · 7.0 pause · 7.3 quick · 8.6 better (fresh question) · 9.1 end accepted · 9.8 speaks · 12.8 “What should I remind you to do?” ends · 23.0 end |
| 3 | 0.0 volume 50 · 5.0 person “Hey Lamp, can you remind me to, um…” · 7.0 pause · 7.4 quick · 8.6 better (prior middle) · 8.8 end accepted · 9.4 speaks · 12.6 “What should I remind you to do?” ends · 23.0 end | 0.0 volume 50 · 5.0 person “Hey Lamp, can you remind me to, um…” · 7.0 pause · 7.4 quick · 8.6 better (fresh question) · 9.0 end accepted · 9.7 speaks · 12.8 “What should I remind you to do?” ends · 23.0 end |

## Reproduce on macOS

From each source checkout use the same directory of test scripts, with a
fresh absolute Cargo target per build. The Rust toolchain and build
prerequisites are those of the OS workspace. Use a short, private home
directory for the simulator's Unix sockets. Each play prints its temporary
folder. Keep that folder private. The observer subscribes only inside the
synthetic lamp. Don't publish the raw directories or the local model files.

```bash
here=/absolute/path/to/os/tools/brain-v3-acceptance/monday
export CARGO_TARGET_DIR=/absolute/path/to/fresh-target
bash "$here/build.sh"
bash "$here/run.sh" > today.log
# Repeat in the second checkout with its own target and candidate.log
python3 "$here/timeline.py" today.log candidate.log
```

A nonzero exit or a FAILED cell needs investigation before using the count.
By default each of three rounds runs two groups of four independent lamps.
To repeat just the original twelve plays, pass `story soft find um` to
`run.sh`. To play only the new twelve, pass `both box knock phone`.
A table cell reports missing observations separately from the lamp's
behaviour. Check that all requested sections are present.
All scenes use the full virtual lamp, the bus, mind, volume, presence,
speech and action services. Talk, the short judgements and thought use
local model stand-ins. Baseline and candidate share the same inputs.

## The four additional scenes

- **Two wishes.** At startup the lamp is at its dimmest. First ask for
  level 4. Then ask for a ten-minute timer and less light in a single line.
  One scripted response requests both operations. Check the new timer's
  due time against its creation time, the two completion events, the saved
  brightness and the levels the ring actually draws. The play ends at 36 s,
  before the timer is due.
- **Box.** The virtual camera uses two generated test cards. At 10 s a
  red box appears beside a notebook. The local stream model names the
  box only if the newest JPEG in its request matches the changed card.
  A separate caption request compares the two images for the day log.
  At 22 s the person asks what is new. The scripted answer can name the
  box only if it is in the conversation's context. Check for unprompted
  speech separately. This measures the camera and conversation path.
  Recognising a real object and deciding whether to comment on it need
  real models.
- **Knock.** At 8 s send the simulator's knock and a scored `Knock`
  through the virtual ears. At 10 s ask “What was that?” The talk script
  distinguishes a named knock in its context, a sudden sound without a
  name and no evidence. The question gives no clue.
- **Phone.** Start a story, then send four scored `Telephone bell ringing`
  windows at 12, 13, 15 and 16 s, each with the lamp's own voice present.
  Look for a speech cut or pause, a new line or an uninterrupted ending.
  Both sound scenes start at the classifier output. Neither tests the
  microphone or classifier.
