# Habits: what a person asks often, offered once as a routine

**State: a design for reading, 21 Dec 2026. No code yet.** Brain v3's habits, the basal
ganglia's other half ([brain.md](brain.md), design 7: "Asked three times: offered as a
routine"; [brain-v3.md](brain-v3.md), piece 8). The contract rows at the end go into
[the contract](brain-v3-contract.md) with the first code PR, once this note has its reads.

## What it does for a person

Someone asks the lamp for the same thing at about the same time on three different days:
"warm light, please" around nine in the evening. On the third day, once that ask is done and
the person has let it be, the lamp offers once: "You've asked for the warm light around nine a
few evenings now. Shall I just do that each evening?"

- **Yes:** from then on, around nine, if that person's lamp has someone there and nothing holds
  it, the lamp puts the warm light on by itself. If they've already asked that evening, it
  doesn't do it again.
- **No, or no answer:** it never offers that habit again.
- **They undo it twice running** (cut it off, or ask again at once): the routine stops,
  quietly, the way a pet stops doing what you don't like. Asked three more times, it may be
  offered again.
- **"Stop doing the light every evening"** stops it. **"What do you do by yourself?"** lists what
  is kept.

It reads as a living thing: one offer, said at a quiet moment, never while someone talks, and
never a list of habits read out. A routine that isn't wanted fades on its own.

## What counts as a habit

**Only acts with closed settings**, the ones that name a setting and carry no words:

| Counts | Never counts |
|---|---|
| `pai-actions`' light (`light_on`, `light_off`, `light_colour` with its colour, `light_brighter`, `light_dimmer`, `light_warmer`, `light_cooler`) and volume (`volume_up`, `volume_down`, `volume_mute`, `volume_unmute`) | reminders and timers (they carry words: `set_timer`, `set_reminder` and the rest) |
| a skill run by name (`run_skill`, no arguments or closed ones) | `remember` and anything `pai-memory` keeps |
| the stand (`set_pose`: `normal`, `lower`, `sit`) | agent tasks (`tasks/run`), apps, and a body move (`nod`, a look) |

**An ask counts** when all of these hold:
- `mind/decision` for a line (`cause: line`) lists the act;
- its actor's `robot/outcome` says `did`. The two match by the line (the outcome's `cause` is the
  decision's `cause_id`) and the verb;
- `learn/notes` for that outcome says `went_on`. A `cut_in`, `repeated` or `left` doesn't count,
  and nor does a later `corrected`.

**A habit** is the same act (actor, verb, setting) counted on **3 different local days within
14**, each inside one **60-minute window** of local time (the window is centred on the asks'
median). Two asks on one day count once.

## How it runs

```
mind/decision ─┐
robot/outcome ─┼─> pai-skills: counts asks ──3 days──> raises an offer (own, words) ──> pai-choice ──go──> pai-mind words it
learn/notes ───┘                                                                                             │
                                                                       person: "yes" ──> pai-mind ──skills/routine keep──> pai-skills keeps it
kept routine, in its window, someone there ──> pai-skills raises a run (own, no words) ──> pai-choice ──go──> skills/run ──> the act
```

- **The owner is `pai-skills`.** The design table already names it "habits: an impulse, then a
  run". It keeps state on disk, which the choice doesn't, and it already reads `mind/decision`
  and `robot/outcome`. Its built-in skill **`routines`** raises both impulses and holds the
  kept routines in its private state.
- **The choice is unchanged.** Both impulses are `own`, so they go only at `arrived` or
  `settled`, wait through talk and pauses, and are held by a hold of their scope and by the
  person's kept rules ([choice.md](choice.md)). A routine runs for someone who said yes days
  ago, not for a live ask, so it is held like anything else the lamp starts by itself.
- **Ids.** Each raise takes the impulse side's own id, `routines-<tag>-<count>` (`impulses.rs`:
  the process's start tag and a count, so an id is never made twice, across restarts too,
  contract 0.2). An offer and a run are told apart by their facts (`offer` or `run`), and which
  habit or routine it is goes there too (`habit`, `routine`: short opaque ids that pass
  `pai_msgs::is_id`, never a setting's words such as "warm white"). So an offer raised again
  on the habit's next day is a new impulse to the choice, not the one already decided.
- **The offer:** `kind: own`, `words: true`, `plain: false`. Only the
  mind words it, from `skills/brief`'s line for `routines`. Its facts are the habit, the act and
  its time, as ids, names and numbers. If the mind doesn't take it, the offer waits as the choice waits any
  `own`, and expires at the end of that day's window. It is raised again on the habit's next
  day, three days at most, then let go. It is **said** once at most: once `mind/decision` says
  it was said, it is never raised again.
- **The yes.** For 60 s after the offer is said, the mind may call `skills/routine` with
  `{op: keep, offer, keep}`. Its model decides, from the person's next line, whether that was a
  yes, a no or neither. A no keeps nothing, and the offer is never raised again. Neither, or no
  line in the 60 s, is a no.
- **A run:** `kind: own`, `words: false`, its routine in its facts. It is raised at the window's
  start and kept until its end, but only on a day the act hasn't already been asked for. On the
  choice's go, `skills/run` makes the act through its actor, at priority `skill`, and weighs
  `gate/hold` first, as for any run (#11902). The run's `learn/notes` count towards the two undos.
- **What the first code PR has to meet** (Hear 2's read of this note, 21 Dec):
  - **The run's act.** Today `skills/run` refuses a skill that raises impulses (`gone`) and runs
    only a loaded skill's own steps, and a routine's act is no step of a `routines` manifest.
    So either the go builds the act from the kept routine and `routines` is let past that
    refusal, or each routine runs by the act's own path: a skill habit through that skill, and
    the stand through Pose (#12077).
  - **The no-orphans line** for the new reader `learn/notes` → `pai-skills`: `awaited.tsv`'s row
    for it names `pai-policy and pai-mood` today.

## Topics and services

- **In:** `mind/decision`, `robot/outcome`, `world/state` (local time and the opening, through
  the choice), and **`learn/notes`, a new reader in `pai-skills`**.
- **Out:** `skills/impulses` (two new impulse ids, no new fields) and the acts themselves, by
  `skills/run`'s existing path.
- **New service:** `skills/routine` (private, `pai-skills`, called by `pai-mind`).
- **Kept on disk:** the counts and the kept routines, in `pai-skills`' private state, as names,
  settings, minutes of the day and dates. No words and no person's id.

## What it replaces

Nothing yet. Today nothing on the lamp learns when to do something: the 11 skills that start
themselves run on fixed timers, and "make a skill by voice" (marked to go in
[brain-v3-voice-rules.md](brain-v3-voice-rules.md), row 91) is the slow, worded path to the same end. Habits are the quick one: no words, closed settings only, and
nothing kept without a yes.

## How it is measured with a real person at a lamp

- **On the virtual lamp first:** a multi-day scene (`scene-clock --at` for each day) where the
  person asks for the warm light at 21:00 on days 1, 3 and 4. The checks:
  - one offer, on day 4, after that ask's `went_on`;
  - a yes keeps the routine, and day 5 runs it once at 20:30 with nobody having asked;
  - day 6 with the person away runs nothing;
  - a no keeps nothing, and nothing is offered again;
  - two undone runs stop the routine.
- **With a person, over two weeks on the main test lamp:**
  - each habit is offered at most once;
  - no offer while someone talks;
  - none for an act that never counts;
  - at least half of the offers get a yes, or the numbers are wrong;
  - at most 1 in 10 routine runs is undone.

## Open questions for the PM

1. **Whose habit:** this note keeps habits per lamp, not per person. `robot/outcome` doesn't say
   who asked, and a person's memory id never travels on a topic. Two people with different
   evenings would mix. Per person needs the voice's `who` (as hear-m2 laid out for reminders on #11876, 21 Dec 00:42)
   and is a later step.
2. **Holds:** a routine is held like the lamp's own acts. The other reading is that the yes made
   it the person's ask, which would pass every hold.
3. **The numbers:** 3 days in 14, a 60-minute window, a 60 s yes, 3 days of offering, and two
   undos running.

## Contract rows (proposed, for the next version)

| Name | Kind | Writer | Readers | Shape |
|---|---|---|---|---|
| `learn/notes` | event | `pai-learn` | `pai-choice`, `pai-mood`, **`pai-skills`** (added: a habit counts only an act its note says `went_on`) | unchanged |
| `skills/impulses` | kept | `pai-skills` | `pai-choice` | unchanged. The `routines` skill raises offers (`own`, `words: true`, `plain: false`, facts `{offer, habit, actor, verb, setting, at_min, days}`) and runs (`own`, `words: false`, facts `{run, routine}`), each with the impulse side's own fresh id (`routines-<tag>-<count>`) |

| Name | Provided by | Called by | Shape |
|---|---|---|---|
| `skills/routine` | `pai-skills` | `pai-mind` | Private. `{op: "keep", offer: impulse id, keep: bool}` within 60 s of the offer said; `{op: "list"}` gives `{routines: [{id, actor, verb, setting, at_min}]}`; `{op: "stop", routine: id}`. Accepted, or refused with a short code (`no_offer`, `too_late`, `unknown`) |
