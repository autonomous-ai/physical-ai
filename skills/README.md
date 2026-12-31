# Make a lamp skill in an hour

[Browse the lamp skills by group](GROUPS.md) or build your own below.

An **act** is one expression, like a nod. A **skill** is a job the lamp
knows when and how to do. It can use several acts or just the light.
Here you'll build a team skill with a page, a plan and two tests. Asking
your own lamp to make a skill creates a [personal page](../os/docs/contract/0.298.md).

**The backstage cue.** Ask for a scene change and the skill requests blue
on the ring (the lamp's light) for three seconds, then releases it. Two actors
discussing yesterday's rehearsal should get no cue. We'll check the action
on a virtual lamp and [test that distinction separately](#count-the-four-marks).

Already building? [Nine skills are free to take](#skills-at-2230).

## 0–10 min · Make the folder

On macOS or Linux, open Terminal (zsh or bash). For a fresh checkout after this guide lands, run
`git clone --branch first/brain-v3 https://github.com/autonomous-ai/physical-ai.git`
and `cd physical-ai`. Otherwise start at the root of your Brain v3 checkout.
Keep **this terminal** open throughout so `$work`, `$cue` and `PATH` carry over.
You need [Rustup](https://rustup.rs/), the [native build dependencies](../AGENTS.md#rust-workspace)
and Python 3.9 or newer. Allow extra time for the first build. No lamp or model key needed.

```sh
python3 --version
(cd os && rustup show active-toolchain)
(cd os && cargo build --locked -p pai-skills --bin pai-skills)
export PATH="$(cd os && cd "${CARGO_TARGET_DIR:-target}/debug" && pwd):$PATH"
work=$(mktemp -d)
cue="$work/scene-cue"
mkdir -p "$cue/tests/on-cue" "$cue/tests/no-cue"
echo "$cue"
```

Open the printed folder in your editor. It has the same layout as a team
skill under `skills/`. Keeping this exercise in a temporary folder leaves
the shipped inventory unchanged. Use the same name for the folder and the
page's `name`. Use underscores in the function name.

## 10–20 min · Write the page and choose the moment

```sh
cat > "$cue/SKILL.md" <<'PAGE'
---
name: scene-cue
description: Give a quiet blue cue for a scene change during rehearsal.
when: When asked for the backstage cue. Leave the light alone if someone is only discussing a scene.
---

# Backstage cue

Ask for the backstage cue. The skill requests blue at level two for three
seconds, then gives the light back. It asks for no movement.
PAGE
```

Read the page aloud. Can a new person tell **what will happen, when, and
what will be left afterwards**? Keep each field above the heading on one line.
Limits below count UTF-8 bytes. One letter can take several bytes.

- **Someone asks.** Give the skill a `tool` in the next file. Its short `when`
  (up to 200 bytes) tells the model when to call it. Describe the nearest
  misunderstanding too. See [light scenes](light-scenes/SKILL.md).
- **The lamp notices.** For a moment the lamp picks itself, leave out `tool`.
  Write a `when` of up to 300 bytes about who would welcome the act and what
  the lamp can observe. Compare [a sip of water](sip-of-water/SKILL.md).
  A long sit without a drink and someone just setting down a cup are different
  moments. Let someone else write both trials before they see your wording.
- **A sensor event starts it.** For an existing signal with its own trigger,
  follow [smoky air](smoky-air/skill.toml) and its [recorded cases](smoky-air/tests/).
  Keep new decisions about the person in the [brain](../os/docs/design-rules.md).

## 20–30 min · Write the plan in `skill.toml`

A tool is the name the model can call. When it calls `scene_cue`,
`pai-skills` finds this folder and runs its `[[do]]` steps.

```sh
cat > "$cue/skill.toml" <<'PLAN'
kind = "installable"
version = "1.0.0"
needs = ["light"]
tool = "scene_cue"

[permissions]
light = true

[[do]]
light = { colour = "blue", level = 2, for = "3s" }
PLAN
pai-skills check "$cue"
```

Look for **ready to push** with just **light**. This validates the folder.
Installing it and granting access on a lamp are separate steps.
`needs` describes the parts required, `permissions` limits what the skill can
use, and each `[[do]]` gives the next step. Level 2 is the second of
five brightness settings. `for` limits the request. `keep = true` instead
would leave the new setting in place. See the
[folder format, steps and permissions](../os/docs/skill-format.md).

## 30–40 min · Test the plan

```sh
cat > "$cue/tests/on-cue/expect.toml" <<'CASE'
[[call_tool]]
name = "scene_cue"
at = "0s"
args = {}

[[expect]]
call = "light"
args = { colour = "blue", level = 2, for = "3s" }
CASE
echo 'none = true' > "$cue/tests/no-cue/expect.toml"
cp skills/light-scenes/tests/never-on-its-own/voice_state.jsonl "$cue/tests/no-cue/"
pai-skills test "$cue"
```

Expect **2 cases pass, 0 have no recording yet**. Change only `for` in
`$cue/skill.toml` to `"4s"` and rerun `pai-skills test "$cue"`. The first
case should fail. Restore `"3s"` and run it once more.

The first case injects the function call and checks the exact light request.
The second replays only voice state, with no words or call, and expects no action. An empty
case with neither a recording nor a call is skipped. Neither case asks a
model to decide what a person meant or proves the ring actually lit up.

## 40–55 min · See what the ring did

This checks the action. The virtual lamp's default script doesn't know
`scene_cue`, so supply its call and a 19-second scene. The [runner](../os/tools/brain-counts/skill-cue.py)
builds with the simulator features, makes a short private directory under
your home, copies your folder into its `skills/` before startup and runs
`pai-sim` with `--mind-script`. It records the trial, stops its own processes
and prints the light changes. Keep the terminal open until the trace prints.

```sh
cat > "$work/cue.json" <<'MODEL'
{
  "model": "lamp-mind",
  "turns": [
    {"when":"Backstage cue","calls":[{"name":"scene_cue","arguments":{}}]},
    {"role":"tool","say":"There."},
    {"again":true,"say":"Okay."}
  ]
}
MODEL
cat > "$work/cue.scene" <<'SCENE'
0:03 arrive
0:05 sit
0:08 say Hey Lamp, Backstage cue, please.
0:19 end
SCENE
python3 os/tools/brain-counts/skill-cue.py "$cue" "$work/cue.json" "$work/cue.scene"
```

Look for this sequence in the terminal. Here's part of one run in seconds
from the first recorded event. Your times may differ.

```text
11.542s  light/request   cue asks for blue 2
11.572s  light/drawn     blue 3
12.211s  light/drawn     blue 2
12.586s  light/reached   cue reached blue 2
14.576s  light/request   cue releases
14.599s  light/drawn     warm 1
14.601s  skills/events   done
```

The cue held its request for 3.034 seconds. The lamp was still responding
to its name at first. Level **two** was visible for 2.388 seconds before
warm level one returned. Check the request, what the ring drew and the return
separately. A `done` line alone proves none of those durations. If a line is
missing, look in the printed directory at `skills.log`, `sim.log` and `rec.jsonl`.
The [full trial guide](../os/docs/brain-v3-acceptance.md#how-a-scene-is-run)
explains the recording.

## Count the four marks

**55–60 min · Prepare the round.** A second person
writes the asks and similar moments, mixes their order and keeps the answer
key until the run ends. Try “Backstage cue, please” and “Did we miss the
backstage cue yesterday?” with the other skills also available. Record the
first choice before reading the answer key. Use made-up scenes throughout.

| Mark | Trials | What earns one yes |
| --- | ---: | --- |
| Comes | 10 | It chooses this skill at the right moment or when asked in different ways. |
| Stays out | 10 | A similar moment calls for something else or silence. This skill stays out. |
| Does it | 10 | A whole run on the virtual lamp does what the page promised once. For this cue, check a three-second request, visible blue at level two, then the previous light. Record the visible duration separately. |
| It's yours | 5 | Try pause for today, stop, turn off, turn back on and explain. Check the next opportunity after each change. A promise alone earns nothing. |

For **It's yours**, turn the cue off, ask for it and check that no new
`scene-cue` light request appears. Turn it back on and ask again. A stop
trial must interrupt a running cue. If the cue had already ended, repeat
the trial. Keep the first result in your notes.

For the two choice marks, ask the PM on [#13006](https://github.com/autonomous-ai/physical-ai/issues/13006)
to run the team's Qwen model. Supply the commit, skill, [mixed lines or moments](https://github.com/autonomous-ai/physical-ai/tree/a3c27ce620/os/tools/brain-counts/skill-moments),
the command that reads them and the number of calls. Ask the skill's contact
below for their existing trial command. For a new skill agree on a runner with
the PM. Keep the answer key separate. A forced call earns no choice credit.

Make a blank sheet **once** and open the printed path in your editor.

```sh
sheet="$work/marks.txt"
python3 os/tools/brain-counts/skill-marks.py scene-cue > "$sheet"
echo "$sheet"
```

Edit that file. Replace each `?` with `yes` or `no` after judging the trial.
Keep the case number and add a short observation if useful. A failed run gets
`no`. Leave an unplayed case as `?`.

```text
comes 01 yes chose scene_cue first
stays_out 01 no lit up during a question about yesterday
does_it 01 yes blue once and the old light returned
yours 01 ?
```

**One command counts all four** from your observations.

```sh
python3 os/tools/brain-counts/skill-marks.py scene-cue "$sheet"
```

Each pair is `[right, played]`. `null` means no evidence yet. `pending` shows
what remains. The command tallies human judgments. Keep the example lines
above out of the results. Report the four counts, setup, commit and worst
miss on [#13006](https://github.com/autonomous-ai/physical-ai/issues/13006).

### Offer a skill to the team

To propose a team skill, copy the finished folder to `skills/<name>/` and
keep the sheet outside it. Ask the PM which lamps should get it. Update the
[kind and version test](../os/crates/skills/tests/it/skills.rs) and the
[installer's lists](../os/crates/update/src/install.rs). Use `PRODUCT_SKILLS`
for the default set or `NOT_PRODUCT_SKILLS` with the reason for leaving it out.
Check [the product inventory tests](../os/crates/update/tests/install.rs).
Run `(cd os && cargo test --locked -p pai-skills -p pai-update)`.
Open a pull request against `first/brain-v3`. Ask another builder to review
it on #13006 with `READ ASK` and the full commit ID.

## Skills at 22:30

**27 December 2026 · [Round and assignments](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8121131937).**
Each cell is right/played. The weakest measured mark sets the order,
lowest first, with ties alphabetically. A dash means unmeasured. Completely unmeasured
skills come last. The table preserves the raw counts. For the separate
grade out of ten, scale the lowest fraction to ten, then apply the evidence
limit. For example 2/5 sets a ceiling of 4/10. Without any real lamp run
the ceiling is 6. Qwen plus virtual trials alone cannot earn 9 or 10.
[FAQ and Ask Grok](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8123965465)
used experimental descriptions that were later set aside.

**Free to take** · The [23:01 handoff](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8124476789)
opens ten skills and new ideas. The last column names whom to ask. A dash
there means the skill isn't on the open list. The two room sensors measure
the lamp's own heat and stay off.

Example proposal on #13006 — “I'll take `guard-mode` with Rooms 16. I'll
check ten ways to ask it to watch and ten similar questions about whether
it's already watching. I'll compare the first calls with 4/10 and 10/10.”

| Skill | Comes | Stays out | Does it | It's yours | Report | Free · ask |
| --- | ---: | ---: | ---: | ---: | --- | --- |
| [desk-tutor-marks](https://github.com/autonomous-ai/physical-ai/tree/2c68ee6de8492e80981d9578aeb5133e7d41f19d/skills/desk-tutor-marks) | 3/10 | 8/10 | 0/2 | 3/5 | [Look-up](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8122695082) | — |
| [morning-mail](morning-mail/) | 0/10 | 10/10 | 10/10 | 4/5 | [Results](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8123721588) | — |
| [act-it-out](act-it-out/) | 1/10 | 10/10 | 10/10 | 4/5 | [Moves](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8123641780) | **Free** · Moves |
| [meal-check](meal-check/) | 1/10 | 10/10 | — | 3/10 | [Quiet](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8122044716) | **Free** · Quiet |
| [wind-down](wind-down/) | 10/10 | 10/10 | 1/10 | 3/10 | [Welcome](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8123901487) | — |
| [faq](faq/) | 9/10 | 8/10 | 6/10 | 1/5 | [Arena](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8123024677) | — |
| [pose](pose/) | 6/10 | 9/10 | 20/20 | 1/5 | [Moves](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8123641780) | — |
| [posture](posture/) | 14/14 | 11/12 | 4/10 | 2/10 | [Welcome](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8123901487) | — |
| [quiet-focus](quiet-focus/) | 10/10 | 10/10 | 2/10 | 2/10 | [Welcome](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8123901487) | — |
| [tomorrows-plan](tomorrows-plan/) | 2/10 | 9/10 | 10/10 | 5/5 | [Results](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8123721588) | **Free** · Results |
| [sip-of-water](sip-of-water/) | 3/10 | 10/10 | — | 4/10 | [Quiet](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8122044716) | — |
| [point-light](point-light/) | 26/30 | 30/30 | 10/10 | 4/12 | [Light](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8123218148) | — |
| [desk-tutor](desk-tutor/) | 8/10 | 10/10 | 6/10 | 2/5 | [Look-up](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8122695082) | — |
| [guard-mode](guard-mode/) | 4/10 | 10/10 | 10/10 | 5/5 | [Rooms 16](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8122771830) | **Free** · Rooms 16 |
| [look-for-things](look-for-things/) | 7/10 | 10/10 | — | 2/5 | [Look-up](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8122695082) | **Free** · Look-up |
| [move](move/) | 7/10 | 10/10 | 17/20 | 2/5 | [Moves](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8123641780) | — |
| [not-feeling-well](not-feeling-well/) | 19/20 | 20/20 | 10/10 | 2/5 | [Rebrand](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8123759779) | — |
| [rest-your-eyes](rest-your-eyes/) | 7/10 | 9/10 | 10/10 | 2/5 | [Builder 3](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8123641871) | **Free** · Builder 3 |
| [stuffy-air](stuffy-air/) | 10/10 | 10/10 | 10/10 | 4/10 | [Stage](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8123774530) | **Free** · Stage |
| [dusty-air](https://github.com/autonomous-ai/physical-ai/tree/389deff4cffdd468d930e47a4aba95d0e73bf714/skills/dusty-air) | 4/4 | 2/2 | 10/10 | 5/10 | [Stage](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8123774530) | Now in stuffy-air |
| [who-was-here](who-was-here/) | 5/10 | 10/10 | 10/10 | 5/5 | [Rooms 16](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8122771830) | **Free** · Rooms 16 |
| [light-out](light-out/) | — | — | 10/10 | 7/12 | [Light](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8123218148) | — |
| [ask-grok](ask-grok/) | 10/10 | 9/10 | 7/10 | 3/5 | [Arena](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8123024677) | — |
| [calendar](calendar/) | 6/10 | 10/10 | 10/10 | 4/5 | [Results](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8123721588) | — |
| [mail](mail/) | 6/10 | 10/10 | 10/10 | 5/5 | [Results](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8123721588) | — |
| [morning-agenda](morning-agenda/) | 6/10 | 10/10 | 10/10 | 4/5 | [Results](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8123721588) | — |
| [smoky-air](smoky-air/) | 10/10 | 10/10 | 6/10 | 6/10 | [Stage](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8123774530) | — |
| [stand-up](stand-up/) | 3/4 | 2/2 | 10/10 | 3/5 | [Builder 3](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8123641871) | — |
| [light-scenes](light-scenes/) | 22/30 | 30/30 | 10/10 | 10/12 | [Light](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8123218148) | **Free** · Mood 2 |
| [room-humidity](https://github.com/autonomous-ai/physical-ai/tree/389deff4cffdd468d930e47a4aba95d0e73bf714/skills/room-humidity) | — | — | — | — | [Off](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8121131937) | — |
| [room-temperature](https://github.com/autonomous-ai/physical-ai/tree/389deff4cffdd468d930e47a4aba95d0e73bf714/skills/room-temperature) | — | — | — | — | [Off](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8121131937) | — |

## On a real lamp, 29 December

**29 December 2026, 15:00 · [Report](https://github.com/autonomous-ai/physical-ai/issues/13080#issuecomment-8178645950).**
Team tc69 played only **It's yours**, on one lamp running the Brain v3
trial. Each cell is right/played, and the first result of each trial is
kept. The two calendar reads ran with their `[stop]` block (1.2.0). Stop on
them waits for a running read: the agent can't read the calendar yet
([fault](https://github.com/autonomous-ai/physical-ai/issues/13080#issuecomment-8177993153)).
The misses on light-scenes and act-it-out come from the talk
([faults](https://github.com/autonomous-ai/physical-ai/issues/13080#issuecomment-8173981198)).

| Skill | It's yours | Pause today | Stop | Off | On | Explain |
| --- | ---: | --- | --- | --- | --- | --- |
| [point-light](point-light/) | 4/4 | — | yes | yes | yes | yes |
| [morning-agenda](morning-agenda/) | 3/3 | yes | — | — | yes | yes |
| [tomorrows-plan](tomorrows-plan/) | 2/2 | — | — | yes | yes | — |
| [light-scenes](light-scenes/) | 3/5 | no | no | yes | yes | yes |
| [act-it-out](act-it-out/) | 3/5 | no | yes | no | yes | yes |

## On a real lamp, 29 December, evening

**29 December 2026, 21:47–22:09 · [Report](https://github.com/autonomous-ai/physical-ai/issues/13080#issuecomment-8190459615).**
Team tc69 played **It's yours** on the same lamp for five skills that start
by themselves. The asks came from a speaker beside the lamp, and each
result was read from the skills journal. As above, each cell is
right/played and the first result of each trial is kept. Other speech near
the lamp joined some lines; each first-try miss worked when asked again.
Stop needs a running nudge and Explain needs a listener at the lamp, so
both are still to play.

| Skill | It's yours | Pause today | Stop | Off | On | Explain |
| --- | ---: | --- | --- | --- | --- | --- |
| [quiet-focus](quiet-focus/) | 3/3 | yes | — | yes | yes | — |
| [sip-of-water](sip-of-water/) | 3/3 | yes | — | yes | yes | — |
| [meal-check](meal-check/) | 3/3 | yes | — | yes | yes | — |
| [wind-down](wind-down/) | 2/3 | yes | — | no | yes | — |
| sit-back ([posture](posture/)) | 2/3 | no | — | yes | yes | — |

## On a real lamp, 30 December, morning

**30 December 2026, 10:20–11:16 · [Report](https://github.com/autonomous-ai/physical-ai/issues/13080#issuecomment-8209645017).**
Same lamp, same way: the asks came from a speaker beside the lamp, the
switches were read from the skills journal, and the answers were read from
what the talk said. Each cell is right/played, and the first result of each
trial is kept. People were talking near the lamp. Each first-try pause miss
worked when asked again. Stop is still to play for most.

| Skill | It's yours | Pause today | Stop | Off | On | Explain |
| --- | ---: | --- | --- | --- | --- | --- |
| [faq](faq/) | 4/4 | yes | — | yes | yes | yes |
| [guard-mode](guard-mode/) | 4/4 | yes | — | yes | yes | yes |
| [look-for-things](look-for-things/) | 4/4 | yes | — | yes | yes | yes |
| [rest-your-eyes](rest-your-eyes/) | 4/4 | yes | — | yes | yes | yes |
| [stand-up](stand-up/) | 4/4 | yes | — | yes | yes | yes |
| [who-was-here](who-was-here/) | 4/4 | yes | — | yes | yes | yes |
| [desk-tutor](desk-tutor/) | 3/4 | no | — | yes | yes | yes |
| [pose](pose/) | 3/4 | yes | — | no | yes | yes |
| [act-it-out](act-it-out/) | 3/4 | no | — | yes | yes | yes |
| [light-scenes](light-scenes/) | 3/4 | no | yes | — | yes | yes |

Explain was also right for quiet-focus, meal-check, posture and move.
Light-scenes' stop was played at 11:21: the reading light ended at once.
A stop said while guard-mode watched ended what played, and the watch stayed
on until asked off; that is not marked.
Pose ran with its 1.1.0 page (#13194).
