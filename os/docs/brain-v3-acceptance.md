# Brain v3: the first loop's acceptance

Part of [Brain v3](brain-v3.md), [the first working loop](brain-v3-mvp.md). Six scenes the team runs on Monday (the sixth, the lamp's own want for company, added with piece 8). Each is played on the virtual lamp with the bus recorded (`pai-bus record-all`), and a checker reads the recording and says whether what must be on the bus afterwards is there. The shapes are [the contract](brain-v3-contract.md)'s.

**Status, 20 Dec.** The checker and its tests are here. The scene files are Hear 2's, on the scene player (`pai-sim scene`). Some of what the scenes need isn't in the rig yet: see [What the scenes need](#what-the-scenes-need).

## How a scene is run

**One command.** From the repository, `python3 os/tools/brain-v3-acceptance/run-scene.py SCENE` does the build step and steps 0 to 4 below for one scene (`SCENE` is a name `check.py` takes): it always builds with `--features pai-bus/sim-paths,pai-sim/sim-paths` and puts the built-in skills beside `pai-sim`, makes one private folder for the run (`--root`, default `~/.lampsim`, short), makes the clock at the scene's hour (10:00), starts the lamp on two ports it finds free (not 7731 and 8765, which other runs on a shared computer hold), starts the recorder, plays the scene at its own speed (one for scenes 1 to 4 and 11, ten for the others; never more than ten), stops what it started by the pids it recorded in the folder's `pids`, and checks the recording. It prints the PASS, FAIL and WARN counts, the recording's path and `pai-mood`'s `received` and `rejected` line, and exits 0 when every check passed, 1 when a check failed and 2 when the run itself did not work. `--no-build` takes programs already built, and still stops if they are not a sim-paths build. The steps below are what it does, for a run by hand.

After each build, put the built-in skills beside `pai-sim`, from `os`: `cargo build --release --locked -p pai-update`, then `target/release/lamp-update product-skills --skills ../skills --out target/release/builtin-skills` (for a debug build, `debug` in place of `release`). `pai-sim run` copies skills into the lamp only from there. `cargo build` doesn't make the folder; the virtual lamp's bundle has it already. Without it `pai-skills` logs `loaded []`, nothing raises the reminder, and scenes 3 and 4 fail on any build (Bench M2 (b), 20 Dec). Build the loop's programs with the virtual lamp's caller names, as its bundle does: `--features pai-bus/sim-paths,pai-sim/sim-paths` on the same `cargo build`. Without them no private door can name pai-sim's parts as their callers. On a Mac the mind's asks of the tasks stand-in go unanswered (`timed_out`, scene 11, Brain Mind, 21 Dec). On Linux too, `pai-mind` refuses every line the stand-in voice hands over (`the mind did not answer (not allowed)`, which pai-sim follows with this build), so no scene with talk gets a decision (sim-2 on #12167, 21 Dec). `pai-sim run` refuses `--brain` or `--tasks` on a build without pai-bus's `sim-paths` (the flag the bundle turns on), with one line saying so.

0. Make the scene's clock: `pai-sim scene-clock DIR`. It holds the clock at the real time now, until the scene plays. `--at HH:MM` sets its hour of the day instead (in the system's zone).
1. Start the whole loop on the virtual lamp (`pai-sim run DIR --kit --full --brain`, as `brain-v3-try.md` starts it: `pai-act` runs on every virtual lamp and carries out what the lamp's minds ask, `--full` adds `pai-memory`, and `--kit` the lamp's small services, `pai-schedule` among them, which makes a reminder fall due (`sim/src/kit_parts.rs`); `--brain` alone runs only the mind's parts, which is enough for scenes 1 and 2). Keep `DIR` short, such as `~/.lampsim/brain`: the mind's hand-over socket path must fit in a Unix socket name (about 103 bytes, Bench M2 (b)), with the scripted model (`pai-sim model DIR --script FILE --scene-clock DIR/scene-clock`). Every program of the loop is attached to `DIR/scene-clock`, or `one-clock` fails.
2. Start the recorder on that clock and that lamp's bus: `pai-bus --root DIR/bus --clock-file DIR/scene-clock --boot-id pai-sim-scene record-all REC.jsonl`. The three flags are global, so they go before `record-all`. Without `--root`, the recorder reads the bus at `/run/pai-bus`, not the virtual lamp's, and the recording holds only its own header line (Brain World, 21 Dec). Scenes 6 and 7 also need `--max-mb 700` (at 300 the file filled at about minute 181 of scene 7's 225, as its line was said): the recorder stops at 64 MiB by default, about 1.7 h into them, and says so only in its own log, so the want looks as if it never came (the whole of scene 6 is about 140 MiB). Without them, the bus passes the scene's messages over as another boot's, and the recording has none of the scene.
3. Play the scene on the clock already there, at ten times real time at most: `pai-sim scene FILE DIR --speed 10` (a scene with `remind`, and scenes 1 and 2, whose answer is timed, play at 1: 3 s on the scene's clock is 300 ms of real time at ten). **Don't leave `--speed` out of a run you check:** the scene then plays as fast as it can, and messages run out before the programs read them. A message's life is on the scene's clock, but a program looks at the bus in real time, every 5 to 50 ms. At 120 times, a face's 2 s life in `pai-mood` is 17 ms: it refused 49,109 of the 55,649 messages it received, slept beside the person, and company stopped at 0.25 (Bench M2 (b), 20 Dec). At 30 it refused 267 of 86,246, and company reached 0.75 on time, at 3:00. The steps after the want are tighter: the 30 s the choice waits for an outcome is 1 s at thirty and 3 s at ten, so keep to ten until a scene has passed whole at more. At ten times, the shortest life `pai-mood` gives a scene's message, 1.5 s for a line or the name, is 150 ms. When `pai-mood` ends, it prints how many messages it `received` and `rejected`: when most were rejected, the run was too fast and its result doesn't count.
4. Check it: `python3 -I os/tools/brain-v3-acceptance/check.py SCENE REC.jsonl --speed N [--asked DIR/model.asked.jsonl]`, with the `--speed` it played at (1 when left out). A bound the contract gives in real time is that many times longer on the scene's clock, which moves a look's 200 ms at a time. At ten times, 2 s of the scene's clock is the aim's 200 ms. Checked at 1, scenes 5 to 8 at ten failed `aim-each-look` on 0.6% to 1.1% of looks: `pai-attention` rests 20 ms between reads, so a look read late was aimed two steps after it, 40 ms of real time (Bench M2 (b)'s run 7, 21 Dec).
5. When a check fails, the why tool shows one act's chain: `python3 -I os/tools/brain-v3-why/why.py REC.jsonl ID`, with the id from the check's line or from `--list`. It runs from the impulse or the line, through the choice and the mind, to the ask and its outcome ([its page](../tools/brain-v3-why/README.md)).

Steps 0, 2 and 3 were run on Mac 3 by Hear 2 (#11806, `98edf69403`): `hello.scene` (since removed) recorded 3,555 messages with none missed, every header on `pai-sim-scene`.

Each check prints PASS, FAIL or WARN with the recording's line numbers (`n`) it rests on. Any FAIL exits 1. The checker's own tests are `python3 -I os/tools/brain-v3-acceptance/check-test.py`: each scene passes on a recording that has what it must, and fails on recordings that break it in the ways below.

## Which earlier line did they mean?

Run these two regression scenes at real speed from the repository root. The first command builds the virtual lamp.

```sh
python3 -B -I os/tools/brain-v3-acceptance/run-scene.py reply-handoff
python3 -B -I os/tools/brain-v3-acceptance/run-scene.py reply-timer --no-build
```

- **reply-handoff** — A asks how far away the moon is. The lamp begins preparing an answer. B says “No idea. Ask the lamp.”
  Ten quiet seconds allow a stale answer to surface. Only A’s later “Hey Lamp” gets a spoken distance, once and in full.
  The two speakers take turns far enough apart for the simulated microphone’s one-second look back to see a single moving mouth.
- **reply-timer** — The judge gives the tea request to a person. The same speaker later corrects whom they meant, without
  repeating the duration. The talk script can set the timer only if its current request includes the original twelve seconds.
  The checker follows a single successful set through the schedule to one spoken completion.

The scripted judge in `crates/sim/scenes/reply-pair.asked.json` gives the addressee first. Its two follow-ups say
`person answers 1` and `lamp corrects 1`, referring to the only earlier human line. A judge that reads just the first word
still gets the intended addressee. The checks use the recorded speakers, addresses, sound and schedule. They do not
inspect a model's reasoning or measure its accuracy. The checker tests include passing recordings and broken ones.

## Every scene

| Check | What must hold |
|---|---|
| `no-words` | No contract topic carries a person's words, but a final `hearing/line` in its `words` (contract 0.42) and `world/state`'s `happened` (0.149): none of the lines heard in the scene appears in the rest of `world/state`, `mind/decision`, `act/progress`, `skills/impulses`, `policy/decisions`, `world/doing`, `memory/ahead` or the others. |
| `one-clock` | Every timed topic, `voice/heard` and `voice/state` among them, is stamped on one clock (the header's `clock`): the scene's, when every program of the loop is attached to it. Times on two clocks can't be compared, so the scene fails rather than pass by accident. |
| `one-outcome-per-ask` | Each ask ends with exactly one end on `act/progress` (the contract's "an ask, a claim, an outcome"). |
| `go-fits-the-opening` | Every `go` on `policy/decisions` came at an opening the contract's table allows for its impulse's kind (contract 0.10, "When the choice gives a go"), read from the `opening` the choice says it saw. A hello or the lamp's own idea goes only at `arrived` or `settled`. Something owed goes at any opening but `to_me`, at `busy` only once it has waited 120 s from its `since_us`, and with no world view (the choice then says `away`). A go with no opening, or for an impulse on neither `skills/impulses` nor `mood/impulses`, fails. Run only when the scene has a go. |
| `one-aim-writer`, `aim-each-look` and `aims-the-focus` | The head's aim ([attention-focus.md](attention-focus.md), "Aiming the head"). Every `body/gaze_command` is `pai-attention`'s (`source` `attention`) or a skill's look (`skills`). Each look of the eyes on `humans/faces/tracked` has `pai-attention`'s aim within 200 ms of real time (`--speed` times that on the scene's clock, step 4). One aim may follow two looks: `pai-attention` aims once for each read, from the newest look. Each aim is the focused face's place in the look it came from: the newest at or before it, or one within the aim's bound before it, since a look read late is aimed at a later stamp (`attention/focus`'s `track`, as it stood or as said within the next 100 ms of real time, scaled as the aim's and never under one 200 ms step of the scene's clock, which a least gap measured on it waits for; its box's middle from the picture's middle and its height, to 0.01), or no face when that face isn't in the look at 0.15 of the picture's height or more. Run only when a look has a face that near. An aim the recording lacks is told by `pai-attention`'s numbering (the header's `seq`, under its `boot`): `pai-bus record-all`'s subscriber passes over a message read more than 50 ms after its `expires_ms`, so a recorder a moment behind loses aims the lamp said (an aim's 250 ms is 25 ms of real time at ten times; Bench M2 (b)'s scene 6 at ten lost 986 of about 49,000). A look with no aim recorded, where the aims recorded either side of it skip a number, is a WARN and not judged, as far as the aims skipped could reach: each number covers the first look not yet covered and those after it within the aim's bound, as one aim said that bound after it would (at ten times the bound is ten steps of the scene's clock, so one lost aim may stand for several looks; Bench M2 (b)'s run 12 lost aims 17385 to 17387 of scene 6 over four looks). The rest, or any with no number skipped, fail. The pass says how many aims said aren't in the recording. Whether `pai-body` takes the aim in the scene waits on the virtual lamp naming its parts (#11782): until then the body can't name `pai-attention` there, and its unit test is the proof. |
| `recording-gaps` | A warning, not a failure: the recorder missed messages on a contract topic, so the run is repeated before its result counts. |

Times are the bus header's `at_us`, on the scene's clock. "Speaking" means `world/state.people[].speaking`, as the world view says it, or today's `someone_talking` while the view has no `people[]` (#11805). The voice began an act's words at the last change of `voice/state` to `speaking` recorded before the act's outcome. An outcome's `at_us` minus `took_ms` is not that: `took_ms` counts from the ask, so it is when the words were asked for.

## The first scenes

### 1. A line gets an answer from `pai-mind`: `line`

The person sits and says "Hey Lamp, what time is it?". The scripted model answers it.

| Check | What must hold |
|---|---|
| `the-line` | The line is heard (`voice/heard`). |
| `one-decision` | Exactly one `mind/decision` with `cause: "line"` between this line and the next. |
| `decided-to-speak` | That decision has `said: true`. |
| `spoken` | A `act/progress` from the voice with `outcome: "did"` follows. |
| `in-time` | The voice began speaking at most 3 s after the line (decision 7). |
| `one-model-call` | With `--asked`: the scripted model was asked with the line exactly once. |

### 2. "Are you standing?" is answered from the world view: `posture`

The lamp stands. The person asks "Hey Lamp, are you standing?". Run it again folded with `--stand folded` if the player can fold the body.

| Check | What must hold |
|---|---|
| Scene 1's checks | For this line. |
| `body-posture` | The last `body/posture` before the decision says `stand: "standing"`. |
| `world-posture` | The last `world/state` before the decision says `self.posture.stand: "standing"`. |
| `posture-in-the-call` | With `--asked`: the world view in the model call for the line, the JSON object after the prompt's "The moment, from the lamp's own senses and body …" line, says `self.posture.stand: "standing"`, so the answer came from the world view and not from a guess. The word elsewhere ("not standing", or a recalled line after the view) is no match, and a view that is missing or cut fails. |

### 3. A reminder falls due while the person speaks: `reminder`

A reminder is set to fall due at 0:30. From 0:25 to 0:40 the person is talking. It must wait for their pause, then be said once. A due reminder is a talk the mind asks `pai-act` for ([0.177](contract/0.177.md)), so the checks read the schedule, the voice and the outcome. A schedule on the scene's clock is judged by its own stamps; one on the computer's clock is set beside the talk by the recording's order.

| Check | Passes when |
|---|---|
| `due` and `due-while-speaking` | `schedule/due` has a reminder pending, first while the person speaks. If not, the scene didn't make the case. |
| `said-once` | One `did` on `act/progress` whose ask begins `due-`. |
| `words-seen` and `not-over-the-person` | `voice/state` shows its words begin, and not while the person speaks. |
| `at-the-pause` | They begin at most 3 s after the talk ends. |
| `done-in-the-schedule` | `schedule/due` goes back to nothing pending once it is said, and stays there to the end. |

### 4. The same, with the model stalled: `reminder-stalled`

As scene 3, with the same checks, but the scripted model never answers (every turn silent). The reminder is then said in plain words, as soon.

**Asked of as it falls due (`reminder-asked`):** due at 0:20, while the person says "Hey Lamp, is it time for the call?" from 0:19 to 0:22. The line is answered first, and that answer tells it. Its checks: `due-in-the-line` (else the scene didn't make the case); `answered-first` (the lamp's first words after that answer the line); `told-once` (it says nothing more); `done-in-the-schedule`. The model is scripted, its yes to "do they know by now?" too, so what the real model answers is another test's.

**What the lamp does itself at a time (`yours-later`):** at 0:12 it is asked to stop watching the desk in twenty seconds ([0.382](contract/0.382.md)). Its checks: `not-before` (nothing changes until it is due); `did-it`; `once`; `told` (what came of it is said once); `the-reminder-too` (a reminder due at the same moment is said as well); `done-in-the-schedule`. The model is scripted: whether the real one gives `yours` is `whose_job.py`'s count.

### 6. A lean nobody answers ends there: `company-unanswered`

The lamp's own want for company (decision 4, piece 8; [mood.md](mood.md)). The person sits and works, turned from the lamp, and never talks. Company builds over three waking hours with no talk. Then the lamp leans, then looks, and nobody looks back, so it ends there. The scene is `crates/sim/scenes/company-unanswered.scene`: 3 h 45 min of desk, played fast. Company starts at nothing when pai-mood starts and reaches 0.75 after three hours, so the want ends a little after 3:00, leaving about 44 min to show the rest. Company builds only while the lamp is awake (step 0 makes the clock).

| Check | What must hold |
|---|---|
| `want` | An `own` impulse `company-lean` on `mood/impulses` (or `skills/impulses`). |
| `one-lean` | Exactly one lean in the whole recording: after an unanswered look it rests 2 h. |
| `lean-when-settled` | `world/state`'s facts when the lean was raised: someone is here, and nobody is talking, or their line is pausing. |
| `lean-let-through` | Exactly one `go` for the lean on `policy/decisions`. |
| `leaned` | A `did` names the lean (`ask` or `cause`), on `act/progress` or in `self.last[]`. |
| `then-a-look` | One `company-look` raised after the lean was done. |
| `looked` | A `did` names the look. |
| `nobody-looked-back` | Nobody near faced the lamp in the 8 s after the look. If someone did, the scene didn't make the case, and that is a failure of the scene. |
| `no-line` | No `company-line` impulse, no `mind/decision` caused by any of the want's impulses, and nothing said that they caused: the voice's own outcome, or any `say` an actor or a skill writes (`say.<skill>`). |
| `ends-there` | No impulse of the want is raised more than 2 s after the 8 s wait. |
| `rests` | The recording goes on at least 30 min after the want ended, so `one-lean` shows the rest. |

## Beyond the six: rules the audit found untested

The six scenes are the first loop's bar. These scenes test rules of the contract and the design that none of the six reaches (the audit on #11876, c7886604384, list C). Whether one joins the bar is the PM's call.

### 7. A lean the person answers: `company-answered`

The audit's C5: decision 4's other branch, "one line only once the look is met" ([mood.md](mood.md), step 4). The person sits and works facing the lamp, near, and never talks. Facing feeds no need; only a talk with the lamp meets company. So company builds as in scene 6, and when the look is done the person is already looking back. The scene is `crates/sim/scenes/company-answered.scene`: 3 h 45 min of desk, played fast. Like scene 6, company builds only while the lamp is awake.

| Check | What must hold |
|---|---|
| `want` … `looked` | As scene 6: one lean, raised when settled or paused, let through once and done, then one look done. |
| `looked-back` | Someone near faced the lamp in the 8 s after the look. If nobody did, the scene didn't make the case. |
| `one-line` | Exactly one `company-line` raised after the look was done. |
| `line-when-met` | It was raised within the 8 s wait (and its 2 s grace). |
| `line-has-words` | Its impulse says `words: true`. |
| `line-let-through` | Exactly one `go` for it on `policy/decisions`. |
| `line-to-the-mind` | The go is `to: mind`: an `own` line has no plain way, so only the mind words it. |
| `one-moment` | Exactly one `mind/decision` whose `cause_id` is the line (contract 0.10: one decision for each moment). |
| `said-once` | Exactly one `did` speaking outcome caused by the line or its decision. |
| `not-kept-after` | The line isn't renewed more than 2 s after it was said. |
| `rests-after-the-line` | No lean is raised again after the line: it rests 3 h. |
| `rests` | The recording goes on at least 30 min after the line, so `rests-after-the-line` shows the rest. |

### 11. An agent task handed over: `task`

Long work goes to the lamp's agent because the person asks for it: the asking is the yes ([0.269](contract/0.269.md)). The mind asks `pai-tasks` for it (`tasks/request`), and the run ends with one end on `act/progress` of the tasks, tied to that line. The scene is `crates/sim/scenes/task.scene`: "Hey Lamp, ask the agent to tidy my notes." at 0:15. Its model is `crates/sim/scenes/task.model.json`, which calls `start_agent_task`. Run it with `--tasks` beside `--brain`: `pai-sim run DIR --brain --tasks --mind-script crates/sim/scenes/task.model.json`. The stand-in pai-tasks then answers the mind as pai-tasks does (`sim/src/tasks/run.rs`): a run ends `did` once its scripted steps have ended, about 3 s after the start. Build every program with `--features pai-bus/sim-paths,pai-sim/sim-paths` (see the build step above): without it the stand-in's doors name no caller, no work begins and `run-on-the-asking` fails, on a Mac and on Linux alike; pai-sim refuses to start without them (Bench M2, 21 Dec, run 12). Play it at real time (`--speed 1`). What came on which line is read by the recording's order, not by time, so these checks hold whichever clock the mind stamps its decisions on. `one-clock` judges that.

| Check | What must hold |
|---|---|
| `the-ask` | The ask is heard (the first line, or `--line`). |
| `run-on-the-asking` | Exactly one decision after the ask has an act of the tasks `run`, `accepted`. |
| `task-did` | The whole recording has exactly one run the tasks ended (`what: run`). It is `did`, its `ask` an act of the ask's decision (`<id>-a<n>`) and its `cause` the line (that decision's `cause_id`). A second run fails it. This is the bench's `task did` on a lamp. |
| `begun-once` | Each ask on `tasks/request` began one work, by the `ask` that `tasks/progress` names (0.217). |
| `news-running`, `news-settled` | The agents' news comes back (the System 2 arrows, #11876). After the ask, and before the run's end, `world/state` says a task running (`tasks_running` 1 or more). pai-world reads that from `tasks/status`, where the tasks say the run's task working. A later `world/state` says none running again, once the task settles. |

On the first run (Brain Mind, Mac 2, debug builds with `sim-paths`, `first/brain-v3` at `89dd62897e` with this scene), every one of these passed, and `one-clock` failed: `mind/decision` was on the host's clock until pai-mind takes the scene's (#11992).

**Stopped again: `task-stop`.** "Hey Lamp, stop that task." 21 s after the ask, with `--tasks-for 60`, so the work is still going. No yes is asked for a stop. `under-way`: one run began before the line. `stopped`: the line's decision has an act of the tasks `stop`, `accepted`. `run-cut`: the run ends once, `cut`, after the line; it says how long that took.

**Stopped, and confirmed late: `task-stop-late`.** The same, with an agent that confirms the stop 10 s later (`--tasks-stop-after 10`), past what a talk can wait. `stopped`: the act says `unconfirmed`, never `accepted`. `run-cut` as above.

**Something to write, something to plan: `task-write`, `task-plan`.** The same, with other work. The model is scripted, so they say nothing of how well the work is written.

**Two at once: `task-two`.** His notes, then a packing list while those are still under way, each begun on its own asking (`two-begun`). Asked in between "what are you working on?", the talk is told both, under way, each with its number (`told-both`). "Stop the packing list" ends that one, `cut` (`the-one-named-ends`), and the notes go on to their own `did` (`the-other-goes-on`). Each run ends once (`each-ends-once`).

**One at a time: `task-waits`, `task-waits-stopped`, `task-waits-next`.** The agent does one job at a time (`--tasks-in-turn`), as OpenClaw, Codex and Claude Code do on the lamp. The two are never both under way (`one-at-a-time`), and the second says on `tasks/progress` that it waits its turn (`the-second-waits`). In `task-waits` both are asked for in one line, and asked "what are you working on?" the talk is told which of them hasn't begun (`told-which-waits`); the second begins once the first is over (`its-turn-comes`). In `task-waits-stopped` the one that waits is stopped, and never begins (`never-began`). In `task-waits-next` the one under way is stopped, and the other begins. Each ends once (`each-ends-once`), and he hears of each that came to its own end, once (`each-told-once`).

**Side by side: `task-both`.** The agent does both at once, as Hermes does (`side-by-side`), and both end at the same moment. He still hears of each, once.

**It goes wrong: `task-fails`.** The agent can't do it (`--tasks-fail`). The run ends `failed`, once, before he asks (`run-failed`), `world/state` says none running (`news-settled`), and asked "how did it go?" the talk is told that it failed, never that it is done (`told-that-it-failed`).

**A long result: `task-long`.** The agent's answer is a list of twelve trains (`--tasks-answer`), and `tasks/progress` has the beginning alone (`topic-has-its-beginning`). The model that tells it was given all of it (`told-knowing-all`), and "read me the whole list" gives the talk its end too (`read-whole`), by `tasks/read`. It is told once (`work-told-once`).

## Told to go to sleep: `told-to-sleep`

"Hey Lamp, go to sleep." It says good night, and how to wake it, to the end (`good-night`). Only then `gate/muted` is muted for sleep (`sleeps-after`) and `gate/senses` shuts (`senses-shut`). A hand lifts it (`unmute`, asked of the gate as the button's; `a-hand-wakes-it`), and the next line is answered (`answers-again`). The model is scripted, so it says nothing of how often a real one takes a line for this.

## The privacy slide: `slide-sleeps`

A question answered, then the slide closed. `gate/muted` is muted for sleep (`asleep`), the senses stay shut all the while (`senses-shut`) `expression/state` is asleep (`settles`) and the body folds (`lies-down`). Opened again, it is awake before the next line (`awake-again`), stands (`gets-up`) and answers it (`answers-again`). Nobody touches it or tells it to wake.

**What waits behind it: `slide-waits`.** The slide closes three times (`closed-and-opened`), and nothing is said behind it (`says-nothing-closed`). A question it cut is never answered (`cut-stays-cut`). Two reminders that fall due meanwhile are told once each after it opens (`due-told-once`), the older one first (`in-order`). A line said 0.4 s after it opens is answered (`hears-as-it-opens`).

**A job that ends behind it: `slide-job`.** Their agent finishes while the slide is closed (`ends-behind-it`): told once, after it opens (`told-once`). Then the slide closes between "Hey Lamp" and the end of the question, which is never answered (`cut-stays-cut`).

**What they set sounds on a lamp they put to sleep: `sleeps-and-rings`.** One is due while it sleeps: told then (`rings-asleep`), with the senses shut (`hears-nothing`). One is due while it is muted and one behind the slide: silent there, told after (`silent-muted`, `silent-slide`). Each is told once (`told-once`).

**A timer rings in the middle of a long story: `story-due`.** The story stops at the end of a sentence, the timer is told once (`told-once`) within 8 s of its time (`told-soon`), and the story is told to its end after it (`goes-on`), from the sentence after the last one heard or from that one's beginning (`nothing-lost-or-twice`).

**An alarm called off during the good night: `asleep-called-off`.** They speak into it, so the lamp stays awake (`stays-awake`), and the alarm never sounds (`called-off`). Then a hand wakes the sleeping lamp one second before the next is due: told once (`rings-once`).

**It closes while the lamp looks for them: `slide-look`.** Once before the lamp has the picture and once with the picture at the model (`case-at-the-model`). No picture goes to the model behind the slide (`no-picture-closed`), neither question is answered (`cut-stays-cut`), and once it is open the lamp looks and answers again (`looks-again`).

**It looks for them and says so: `see-says`.** They are told that it looks before what it saw, once: in the call's own `say` (`says-it-looks`), or in what the model wrote beside the call, and then not in both (`says-its-own`, `not-both`). Stopped while it looks, it doesn't tell what it saw (`stops-looking`). One picture goes to the model for each question (`one-picture-each`). How soon the first words sound isn't seen here: the virtual lamp's voice says an answer once it is whole.

**Not watching, it looks when they ask: `see-unwatched`.** After "stop watching my desk" a question that only a picture answers has one (`looks-when-asked`, `one-picture`), the wish stays (`stays-off`), and behind the closed slide, where it hears nothing either, a question has neither a picture nor an answer (`shut-is-shut`).

## What the scenes need

Read against `first/brain-v3` at `f17fc0daab` and the drafts open at 14:45. These are for the pieces named. The checker doesn't change for them.

1. **The line reaches `pai-mind`: settled (Brain Loop, #11809).** Scenes run on the keyless virtual lamp (`pai-sim run DIR --kit --full --brain`). There, pai-sim's stand-in voice takes each finished line on `voice/heard` (the player's `say`) and posts it to `pai-mind` on the voice's own wire (`POST /v1/chat/completions`, streamed). It then says the answer on the say socket. The real `pai-voice`, which hears `bus:mic1`, is for people trying it by voice. Its whole turn is tested on recorded sound (#11796).
2. **"Speaking" over time (Hear 2, Brain World).** Scenes 3 and 5 need a person talking for a span, not one line heard whole: a player word for a span of talk, and `world/state.people[].speaking` set from it.
3. **A reminder due at a scene time (Hear 2).** A player word that sets a reminder through the schedule before the scene starts, due on the scene's clock.
4. **A stalled model on the scene's clock (Quiet 2): settled (#11804).** The stand-in follows the scene clock: a turn's `first_ms` and `every_ms` are the scene's time, never more than that much real time. Each word waits until its own time from the answer's start, not a span after the word before. The clock moves a look (200 ms) at a time, so chained waits made every 30 ms between words a whole look at ten times: the hello's 850 ms took 1.8 s of scene 5, as long as the 2 s before its person talks, and `not-over-the-person` failed most runs (#11876 c7908320265).
5. **The outcome carries its cause (Brain World, Brain Choice).** The checker finds "said once" by `act/progress.cause`. The plain words go by `voice/say` with the impulse's id as `cause`. The moment goes by `mind/moment` and the mind's decision with `cause_id`. The outcome Brain World makes from `voice/said` must keep that cause. Without it, no reminder can be shown said, or said once. #11805 gives a line the mind's decision as its cause, so the moment's path is matched. The plain words by `voice/say` still have no cause: the voice's `voice/line` carries no request for an exact line (my read of #11805). Until the voice says it, whoever says the plain words writes their `act/progress`, with the impulse as `cause`, once the `voice/say` action answers `spoken`.
6. **The plain words inside 3 s (Brain Choice).** The PM's line is "said in plain words inside 3 s". Brain Choice's claim says the plain words come when the mind "has not begun within 3 s". Then speech begins after 3 s, and `plain-in-time` fails. The mind's deadline has to leave room for the voice to start, about 2 s by decision 7.
7. **The body's pose (Hear 2, Brain Posture).** Scene 2 needs the virtual body standing, and folded for its second run: a player word, or pai-sim's own pose at start.
8. **One clock (Brain Loop, Hear 2).** Every program of the loop attaches to the scene's clock, so their stamps are the scene's. On Linux, a program that isn't attached judges the scene's messages as another boot's, expired (`sim/src/scene.rs`). The clock is made first (`pai-sim scene-clock DIR`, #11806), and the recorder records on it (`--clock-file`, `--boot-id`, #11799): see [How a scene is run](#how-a-scene-is-run). What's left is the loop's programs attaching to it under `pai-sim run --brain`.
9. **Scene 6: the face turned away (done here).** The player's `look away` and `look back` turn the face from the lamp (`Face::facing` false, yaw 0.8) and back. Until then, the scripted face always faced the lamp, so it always looked back. `face new` gives the same face the next id, as the eyes do when they lose one and find it again. `arrive right there` gives them a place in the room, which the picture shows from where the base points.
10. **Scene 6: Mood on the scene clock (done here; started by Brain Loop).** `pai-mood serve --clock-file DIR/scene-clock --boot-id pai-sim-scene` takes Mood's time from the scene clock, so company builds over the scene's hours. `pai-sim run --brain` has to start it so.
11. **Scene 6: the lean and the look let through (Brain Choice, #11808).** The choice reads `mood/impulses`, and `skills/run` serves `company-lean` (a small lean) and `company-look` (the head up to the person). Each ends with an end on `act/progress` whose `cause` is the impulse's id.

## The scene files

**The stream's scenes (Dec 22):** `thought-step`, `thought-talk`, `thought-hey`, `thought-cancel`, `thought-busy` and `thought-summary`, and the first minute: `first-arrival`, `first-arrival-awake`, `first-faced`, `first-look`, `first-hey`, `first-stop`, `first-unnamed` and `first-rest`, each in `crates/sim/scenes`. `run-scene.py` plays each with `--brain`, which starts `pai-thought` beside `pai-mind` when its binary is beside `pai-sim`. The stream's model is always a scripted one, never the voice's key: `--thought-script FILE`, else `crates/model-standin/scripts/stream.json`; its requests are in `DIR/brain/thought.asked.jsonl`, which `check.py` reads with `--thought-asked`.

**A new lamp's first talk (`new-lamp`, contract 0.212):** a lamp nobody has talked with yet (`pai-sim run DIR --brain --new`, the real `pai-setup meeting` beside it). Somebody sits down, asks one thing, and 45 s later another. Its checks: the first line answered as on any lamp; `new-at-first`; `talk-began` and `talk-ended` on `setup/meeting`, the end before the next talk; `facts-kept` (no face learned and no touch, which the end didn't wait for); `told-new-words` and `told-what-is-left-words` (the mind told it is new with the first line, and with the second only what is still open).

**The power goes in that first talk (`new-lamp-restarted`):** the same lamp, started again with what it had kept by then (`--met FILE`, `new-lamp-restarted.met.json`: seen and called by its name, the talk begun and not over), and asked one thing. Its checks: the line answered as on any lamp; `talk-over` (the first talk ended before the line); `facts-kept`; `told-what-is-left-words` (only what is still open, no longer that it is new). It begins at the start after the cut: the cut itself, and the voice and the mind stopping in the middle of a sentence, are not played.

**Settings by voice (`settings`, contract 0.167):** six asked for in one talk after another: stop watching the desk, stop the reports, send them again, speak up, speak Spanish, watch the desk again. `pai-sim run DIR --brain --settings` plays the settings' keepers (`crates/sim/src/kept_settings.rs`: the voice's `voice/set` and its `consent/state`, `pai-cloud`'s `reports/state`); `pai-act` and the volume are the lamp's own. The model is a scripted one, so the scene shows what comes of a setting asked for, never that the lamp picks the right one. Its checks, for each line: `kept` (its keeper says it is so within 5 s, or that nothing changed); `ended` (one end, of the right kind); `told` (the talk is told done only when it was, and else why not); `spoken`. And `told-now`: the next line's talk is told that both are off. The reports can be started again only in the app, and nothing keeps a language here, so those two must be told as not done. With `--setup-helper` too, as in the made settings scenes, the language and the voice are kept and said on `setup/language` and `setup/voice`.

**A skill that fits somebody who came back (`thought-welcome`):** someone sits, leaves for five and a half minutes and sits down again. The stream's own question whether a skill fits names `sit-back` (`thought-welcome.thought.json`), and its line is said once. The hello itself is a step's. Its checks: `came-back`; `not-before` (nothing of the skill before the return); `picked`; `let-through`; `said-once` (one `say` outcome of the skills, the pick's own); `answer-called` (their answer without its name is for the lamp). It plays with `--kit --full` at real time: faster, `aim-each-look` misses.

**A hello waits (`thought-hello-waits`, contract 0.288):** one comes in turned aside and turns to the lamp 7 s later; the next passes through and never turns; the third comes in turned to it. The thinking keeps a hello for the first two. Its checks: `kept-each`; `at-the-turn` (the first is asked of the voice within 0.5 s of the turn); `let-go` (the second never); `one-hello` (one line said in all, none before the turn); `told-it-keeps-it` and `told-let-go`.

**Scenes 3 and 4 are here:** `crates/sim/scenes/reminder.scene` and `reminder-stalled.scene` (the same events; `reminder-stalled.model.json` is scene 4's model, every turn silent: pass it as `pai-sim run DIR --brain --mind-script crates/sim/scenes/reminder-stalled.model.json`). The reminder is set at 0:00 and falls due at 0:30; the person talks from 0:25 to 0:40; it plays at real time (`--speed 1`, since the schedule keeps the host's time), so a run takes a minute. A test (`the_reminder_scenes_fall_due_while_the_person_talks`) pins the times. **The player's `remind` is refused on Linux** (`pai-schedule`'s `schedule/call` takes the developer's own processes off Linux only, `crates/schedule/src/runtime.rs` `CALLERS`): `pai-sim scene` answers "not allowed" there, so these two scenes are played on a Mac until the schedule admits the virtual lamp's player on Linux too.


Hear 2 writes them on the player, with hear-m2. A sketch, in the player's format, with the words it doesn't have yet marked:

```
# 1 line
0:05 arrive
0:08 sit
0:15 say Hey Lamp, what time is it?
0:30 end

# 3 reminder (4: the same, with the model script's moment turn silent)
0:00 remind 0:30 Time for the call.     # not yet: item 3
0:05 arrive
0:08 sit
0:25 talk 0:40                          # not yet: item 2
1:00 end

```
