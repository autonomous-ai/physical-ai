# Make a lamp skill in an hour

Give a theatre crew a backstage cue. When someone asks for it, the ring goes
blue for three seconds and gives the light back. When two actors discuss the
next scene, the lamp leaves the light alone.

You'll build both cases on your laptop, then prepare a [four-mark trial](#count-the-four-marks).
Already looking for a skill to improve? [Start with the lowest marks](#skills-at-2230).

## 0–10 min · Make the folder

Start in the repository root on `first/brain-v3`, with Rustup and Python 3.
Run the shell blocks in order in a POSIX shell. Cargo picks up the pinned
toolchain in `os/`. Allow extra time for a cold Rust build. The two local tests need
neither a lamp nor a model key.

```sh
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

Ask for the backstage cue. The ring goes blue at level two for three
seconds, then gives the light back. This skill asks for no movement.
PAGE
```

Read the page aloud. Can a new person tell **what will happen, when, and
what will be left afterwards**? Keep each field above the heading on one line.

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

## 20–30 min · Give it one action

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

Look for **ready to push** and the grant **light**. Nothing has been installed.
`needs` describes the parts required, `permissions` limits what the skill can
use, and each `[[do]]` gives the next step. Here `for` limits the glow.
`keep = true` would change the person's light permanently. See the
[folder format, steps and permissions](../os/docs/skill-format.md).

## 30–45 min · Prove both cases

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

Expect **2 cases pass, 0 have no recording yet**. Change only the plan to
four seconds and run the test again. It should fail. Put it back to three.

The first case injects the function call and checks the exact light request.
The second replays voice state without a call and expects silence. An empty
case with neither a recording nor a call is skipped. Neither case asks a
model to decide what a person meant or proves the ring actually lit up.

## Count the four marks

**45–60 min · Prepare the round and try the first pair.** A second person
writes the asks and similar moments, mixes their order and keeps the answer
key until the run ends. Try “Backstage cue, please” and “Did we miss the
backstage cue yesterday?” with the other skills also available. Record the
first choice before reading the answer key. Use made-up scenes throughout.

| Mark | Trials | What earns one yes |
| --- | ---: | --- |
| Comes | 10 | It chooses this skill at the right moment or when asked in different ways. |
| Stays out | 10 | A similar moment calls for something else or silence. This skill stays out. |
| Does it | 10 | A whole run on the virtual lamp does what the page promised once. For this cue, watch for blue, level two, three seconds, then the previous light. |
| It's yours | 5 | Try pause for today, stop, turn off, turn back on and explain. Check the next opportunity after each change. A promise alone earns nothing. |

For the ten full runs, follow the [virtual lamp instructions](../os/docs/brain-v3-acceptance.md#how-a-scene-is-run).
In a fresh native trial with `pai-sim run DIR --kit --full --brain`, copy
`"$cue"` into the trial's `DIR/skills/` before startup. Create that directory
first. Check `DIR/skills.log` for `scene-cue`. Compare `skills/events` with `light/reached` and
`light/drawn`. For speech and movement, check what was actually heard and seen.
The default scripted model can exercise an action. For the choice marks,
use the team's Qwen model and [blind trials](https://github.com/autonomous-ai/physical-ai/tree/a3c27ce620/os/tools/brain-counts/skill-moments).
Label which model, build and lamp each result used.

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
To propose a team skill, copy the finished folder to `skills/<name>/` and
keep the sheet outside it. Update the [skill inventory](../os/crates/skills/tests/it/skills.rs)
and [product selection test](../os/crates/update/tests/install.rs) with the
team's decision on inclusion. Run `(cd os && cargo test --locked -p pai-skills)`.
Open the PR against `first/brain-v3` and request a read on the issue with the
full commit ID.

## Skills at 22:30

**27 December 2026 · [Round and assignments](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8121131937).**
Each cell is right/played. The weakest measured mark sets the order,
lowest first, with ties alphabetically. A dash means unmeasured. Completely unmeasured
skills come last. These are raw trials across different builds and rigs.
A readiness grade of 9 or 10 needs a real lamp. A skill never run on
one is capped at 6 under the round's rules.

**Free to take** · The round lists 37 skills with leads and two switched off.
None is explicitly open. Confirm a handover on [#13006](https://github.com/autonomous-ai/physical-ai/issues/13006)
with the lead in the last column.
The two room readings are off because their sensor picks up the lamp's own
heat. For a first contribution, offer a fresh set of near misses for a row
with a gap, such as `light-out`.

[FAQ and Ask Grok](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8123965465)
used experimental descriptions at 22:30. Those were later held back.
Follow the link for the retained versions.

| Skill | Comes | Stays out | Does it | It's yours | Lead / report |
| --- | ---: | ---: | ---: | ---: | --- |
| [comfort-break](comfort-break/) | 0/4 | 2/2 | 10/10 | 2/5 | [Builder 3](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8123641871) |
| [desk-tutor-marks](desk-tutor-marks/) | 3/10 | 8/10 | 0/2 | 3/5 | [Look-up](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8122695082) |
| [morning-mail](morning-mail/) | 0/10 | 10/10 | 10/10 | 4/5 | [Results](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8123721588) |
| [prepare-unplug](prepare-unplug/) | 7/10 | 10/10 | 0/10 | 4/5 | [Rebrand](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8123759779) |
| [startle](startle/) | 0/20 | — | 40/40 | — | [Moves](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8123641780) |
| [act-it-out](act-it-out/) | 1/10 | 10/10 | 10/10 | 4/5 | [Moves](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8123641780) |
| [meal-check](meal-check/) | 1/10 | 10/10 | — | 3/10 | [Quiet](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8122044716) |
| [wind-down](wind-down/) | 10/10 | 10/10 | 1/10 | 3/10 | [Welcome](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8123901487) |
| [faq](faq/) | 9/10 | 8/10 | 6/10 | 1/5 | [Arena](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8123024677) |
| [pose](pose/) | 6/10 | 9/10 | 20/20 | 1/5 | [Moves](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8123641780) |
| [posture](posture/) | 14/14 | 11/12 | 4/10 | 2/10 | [Welcome](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8123901487) |
| [quiet-focus](quiet-focus/) | 10/10 | 10/10 | 2/10 | 2/10 | [Welcome](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8123901487) |
| [sit-back](sit-back/) | 8/14 | 12/12 | 3/10 | 2/10 | [Welcome](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8123901487) |
| [stretch-break](stretch-break/) | 10/14 | 11/12 | 3/10 | 2/10 | [Welcome](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8123901487) |
| [tomorrows-plan](tomorrows-plan/) | 2/10 | 9/10 | 10/10 | 5/5 | [Results](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8123721588) |
| [sip-of-water](sip-of-water/) | 3/10 | 10/10 | — | 4/10 | [Quiet](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8122044716) |
| [point-light](point-light/) | 26/30 | 30/30 | 10/10 | 4/12 | [Light](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8123218148) |
| [desk-tutor](desk-tutor/) | 8/10 | 10/10 | 6/10 | 2/5 | [Look-up](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8122695082) |
| [guard-mode](guard-mode/) | 4/10 | 10/10 | 10/10 | 5/5 | [Rooms 16](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8122771830) |
| [look-for-things](look-for-things/) | 7/10 | 10/10 | — | 2/5 | [Look-up](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8122695082) |
| [move](move/) | 7/10 | 10/10 | 17/20 | 2/5 | [Moves](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8123641780) |
| [not-feeling-well](not-feeling-well/) | 19/20 | 20/20 | 10/10 | 2/5 | [Rebrand](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8123759779) |
| [rest-your-eyes](rest-your-eyes/) | 7/10 | 9/10 | 10/10 | 2/5 | [Builder 3](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8123641871) |
| [stuffy-air](stuffy-air/) | 10/10 | 10/10 | 10/10 | 4/10 | [Stage](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8123774530) |
| [dusty-air](dusty-air/) | 4/4 | 2/2 | 10/10 | 5/10 | [Stage](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8123774530) |
| [who-was-here](who-was-here/) | 5/10 | 10/10 | 10/10 | 5/5 | [Rooms 16](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8122771830) |
| [bedtime-morning](bedtime-morning/) | — | — | — | 8/15 | [Light](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8123218148) |
| [light-out](light-out/) | — | — | 10/10 | 7/12 | [Light](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8123218148) |
| [ask-grok](ask-grok/) | 10/10 | 9/10 | 7/10 | 3/5 | [Arena](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8123024677) |
| [calendar](calendar/) | 6/10 | 10/10 | 10/10 | 4/5 | [Results](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8123721588) |
| [mail](mail/) | 6/10 | 10/10 | 10/10 | 5/5 | [Results](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8123721588) |
| [morning-agenda](morning-agenda/) | 6/10 | 10/10 | 10/10 | 4/5 | [Results](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8123721588) |
| [smoky-air](smoky-air/) | 10/10 | 10/10 | 6/10 | 6/10 | [Stage](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8123774530) |
| [stand-up](stand-up/) | 3/4 | 2/2 | 10/10 | 3/5 | [Builder 3](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8123641871) |
| [light-scenes](light-scenes/) | 22/30 | 30/30 | 10/10 | 10/12 | [Light](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8123218148) |
| [company-lean](company-lean/) | — | — | — | — | [Moves](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8123641780) |
| [company-look](company-look/) | — | — | — | — | [Moves](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8123641780) |
| [room-humidity](room-humidity/) | — | — | — | — | [Off](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8121131937) |
| [room-temperature](room-temperature/) | — | — | — | — | [Off](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8121131937) |
