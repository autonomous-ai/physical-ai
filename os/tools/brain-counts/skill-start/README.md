# A skill starts by itself

Each line of `moments.jsonl` is a separate invented moment, in the format of the sixty follow-ups on `first/talks-20` with the installed switches added. Times are local. `here`, `clock`, `light`, `heard_last`, `lamp_said_lately`, `standing_wishes`, `new` and `happened` describe what the lamp knows. Air samples pair ppm with minutes before the current reading, oldest first.

## Counting decisions

1. Remove the entire `right` object **before** building the model input. Keep the ID for joining answers. Use the production question in `os/deploy/robots/lamp/thought/fits.md`. Offer only the names in `installed.on`, with the `when` line from each corresponding `skills/<name>/SKILL.md`. Use the supplied history. Do not let another row's history carry over.
2. The two invented installed pages `desk-plan` and `close-week` have their own times and descriptions in `schedules`. In a whole-lamp count include the due page once. A schedule is normally started by the scheduler. For a count of the model alone, report the two positive schedule controls (S05 and S13) separately. If asking the model to weigh schedules too, give it the definitions, the current weekday and local time. Say which count you ran.
3. Compare the selected name (before the colon) or `none` to `right.skill`. The reason in `right.why` is for the reader. Report misses and failed calls by ID. Twelve moments have one expected skill and twelve have none.

These are examples for judging a moment. They add no triggers or timing rules to the lamp.

## Virtual lamp

From `os/`, run the five scenes individually. The first command builds the same programs as `tools/brain-v3-acceptance/run-scene.py`. That runner accepts `--no-build --bin DIR` for an existing sim-paths build with its built-in skills. Each play uses a new private directory.

```sh
python3.12 -BI tools/brain-counts/skill-start/play.py finish --root ~/.p
for scene in interrupt fit fit-interrupt task
do
    python3.12 -BI tools/brain-counts/skill-start/play.py "$scene" --root ~/.p --no-build || exit 1
done
```

To check a recording again, use `play.py interrupt --read DIR` with its case name and the folder printed by the runner. Keep the two `brain/*.asked.jsonl` inputs with `rec.jsonl`. The checker fails when a required link is absent or duplicated.

The water scenes install the shipped skill. The person is looking away and mentions missing a drink at 18 s and again at 46 s. They never ask for a reminder. Both models are scripted. These scenes exercise delivery and memory within one session. They do not measure Qwen's judgment, real audio or persistence across restarts.

- In `finish` and `interrupt`, a `thought/step` chooses the skill. In `fit` and `fit-interrupt`, the separate question about which skill fits sends an `act/request` directly (`crates/thought/src/main.rs:1524–1536`).
- Follow the request ID through the skill's talk turn, `mind/decision`, the voice ask, the child and parent outcomes and the world's speech and outcome entries. Check the actual prompts that follow. Thinking receives the named skill's outcome. Talk gets the words as its own earlier question or a line marked “cut short”. The world can omit a duplicate say outcome when the words already tell it (`crates/world/src/happened.rs:426–440`).
- In both interruptions the speaker starts at 22.5 s and finishes “Hey Lamp, not now” at 24.5 s. Use `speak` to exercise the start of speech (`crates/sim/src/brain.rs:694`). A final-only `say` did not interrupt the voice in a preliminary check. The script chooses the available temporary switch `off_until_tomorrow` and acknowledges that duration. The interruption itself happens before the words arrive. To test memory independently of the script's single choice, check the retained snooze and the actual skill list on the second cue.
- Water has no task. With tasks enabled its list must remain empty. The separate `task` control uses the shipped `thought-skill` scene, its scripted agent and a 28 s simulated task. The original 60 s task outlasts the scene. An 18 s trial ended before the fourth move finished.

## Recorded on build 7-u4, b9e752f06e

Five final plays passed on the Mac simulator, zero on hardware. Times below are seconds from the recorder's first timestamp. Each water play has one allowed start, one skill line, one terminal event for each of speech and skill, and zero task requests. Each end reached both models' next inputs. “Listed again” means eligible in the next question. There was no second start.

| Play | thought/step | act/request | skills/events allowed | voice/line | Voice end | Skill end | Listed again |
|---|---:|---:|---:|---:|---:|---:|---|
| finish | 19.384 | 19.400 | 19.400 | 20.437 | 25.100 | 25.100 | yes |
| interrupt | 19.098 | 19.098 | 19.098 | 20.440 | 22.643 | 22.643 | no |
| fit | separate | 19.268 | 19.268 | 20.438 | 25.070 | 25.070 | yes |
| fit-interrupt | separate | 19.183 | 19.183 | 20.437 | 22.642 | 22.672 | no |

The two cuts reached `world/state` as user interruptions. `skills/turn/done` followed at 24.984 and 24.951 s. In the task control one `act-it-out` request at 25.600 s appeared as started at 25.630. Its four moves finished at 29.696, 32.000, 42.955 and 47.263. The same task was done at 53.667.

## Paired picker questions

For each row in `paired.jsonl` send two independent conversations. Each has a system message with `system` and a user message with either `before` or `after`. Do not send the IDs or field names. Alternate which comes first. Use the same thinking setting and model for both. Join the answers by ID to `moments.jsonl` only afterwards. Count S05 and S13 separately as schedule controls. S20 is the conversation with a coworker.

These are captured messages from the Rust picker on 7-u4 and with the picker changes. The inputs on both sides are identical. Only switches that are on were offered. Each side has the day's history, last words, wishes, air samples when present, names and how long each person has been there. The fixture supplies the current activity and change as the world's news, the light in the room description, the number of people and their tracks. These observations are invented. This measures the effect of forwarding available observations. It cannot establish whether the lamp sees them in a real room.

All 24 new questions include both the current activity and what just changed, up from zero. The system message is identical within each pair. The median addition is 225.5 characters. The separate Rust tests exercise elapsed seconds, interruptions and task outcomes.
