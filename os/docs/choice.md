# pai-choice: the choice

What the lamp would start by itself waits for a good moment, and `pai-choice`
picks it. It is Brain v3's choice (the basal ganglia row in
[brain-v3.md](brain-v3.md)), and the [contract](brain-v3-contract.md) fixes
its shapes. Until 20 Dec 2026 it ran inside `pai-policy`; the owner split it
out into its own small program, unchanged, so the old decision model can go
on its own.

## On the lamp

- **Its unit, `pai-choice.service`:** `pai-choice --zone system --bus-root /run/pai-bus`, as the
  lamp's user `pai`. It needs only the bus and the local time: no model, no
  key, no network, no state on disk. `--utc-offset-minutes N` stands in for
  the zone; with neither, the people's time-of-day rules hold all day.
- **On the bus** it keeps the name `policy`, as it had inside `pai-policy`,
  and the same topics and services as the contract names them:
  - it reads `skills/impulses` (pai-skills), `mood/impulses` (pai-mood),
    `world/state` (pai-world), `gate/senses` and `gate/hold` (pai-gate),
    `robot/outcome` (every actor), `mind/decision` (pai-mind),
    `memory/rules` (the people's kept rules), `thought/step` (pai-thought)
    and `call/verdict` (pai-call);
  - it publishes `policy/decisions`, and `light/request` for a step's light;
  - it asks `mind/moment` (pai-mind, which takes it from
    `pai-choice.service` as `pai`), `body/move` (pai-body) and `skills/run` (pai-skills, private,
    which takes it from `pai-choice.service` as `pai` and takes only
    `pai-skills.service`'s answer).
- **On the virtual lamp's scene clock** (`--clock-file FILE --boot-id ID`,
  as `pai-posture`, `pai-mood`, `pai-world`, `pai-attention` and `pai-mind`
  take them; `pai-sim scene-clock` gives `DIR/scene-clock` and
  `pai-sim-scene`): its topics and its own times follow the file's
  `MONOTONIC_US WALL_MS`, read at each use, and what it publishes is stamped
  as that clock's. Its asks (`mind/moment`, `skills/run`) and their claims
  stay on the host's clock, the one every actor's server judges a request by.
- It runs until SIGTERM or SIGINT. A loop that fails starts again after
  5 s, so the choice never stops for good while its process runs.

## The stream's steps (contract 0.33)

Since the Dec 22 design, the stream (`pai-thought`) decides when, and
`pai-choice` carries out what each step asks (`crates/choice/src/steps.rs`,
the bus side in `run.rs`). It reads `thought/step` and asks each action of
its actor, the step as the act's cause and `<step id>-<n>` as its id:

| Kind | Asked of | How |
|---|---|---|
| `body` | `pai-body`, `body/move` | by name. The stream's words map to the body's names: `look` is `look_at_face`, `glance` goes `look_left`, then `look_right` the next time, and `turn away` is `look_down`. Any other word goes as it is, and the body refuses one it doesn't play |
| `light` | `pai-light`, `light/request` | `warm` (level 3), `dim` and `lift` (one level down or up from the light last asked, 1 to 5), `settle` (the claim asked again, already lapsed and with no id, which gives the ring back and ends the light it gave back; no outcome of its own), `off`, or one of the ring's ten colours. Anything else is passed over |
| `skill` | `pai-skills`, `skills/run` | `{skill, impulse: null, args}` |
| `talk` | `pai-mind`, `mind/moment` | `{impulses: [], opening, deadline_ms: 3000, talk: {id, what, answers}}`. The talker words every line, so the lamp has one voice. One that answers a person's line goes only when `pai-call`'s `call/verdict` said that line was for the lamp |
| `task` | not yet | passed over until a task's prepare and confirm with `pai-tasks` are agreed |
| `note`, `intention` | nobody | `pai-memory` reads the step's notes itself, and the stream keeps its intentions in its own history |

- **One at a time for each of the head, the light and the voice.** An act on
  an output still under way, until its `robot/outcome`, its refusal or 10 s,
  passes the next one over: the stream steps again soon and asks again if it
  still wants it. A light is free once it's sent, since the ring keeps the
  newest. A talk the mind didn't say frees the voice at once.
- **The ring rests 20 s after the stream changed its light**
  (`steps::LIGHT_REST_US`). Another change within it is passed over
  (`resting`), while the step's move, talk and skill go.
  - **The same light renews and never rests.** A step's light holds its
    claim only 10 s (`HOLDS_US`). So while the stream's light still shows,
    the same colour and level asked again goes, and starts no rest. A mood
    the stream keeps asking for stays lit, and never pulses between its
    colour and the ring's own.
  - **A renewal is the same ask.** It goes under the id of the ask it
    renews, with its own step as the cause, so the ring keeps one ask and it
    ends once, `did`, when the stream stops asking (Quiet 2's c7976272570;
    in World's run of nonstop, c7975822251, a new ask at every step replaced
    the one before, and all 112 ended `cut`). It goes only once the claim
    has 5 s left at most (`steps::RENEWS_WITHIN_US`, half the claim), and
    the same light asked sooner is passed over (`kept`). Half the claim keeps
    the light lit with steps as far as 5 s apart.
  - **After the claim lapsed or a give-back,** the ring shows its own light
    again, so the same light is a change.
  - **`settle` and `off` always go,** since they give the ring back. They
    start the rest too, so the ring never flickers between a colour and its
    own light.
  - **The word is evened out** (trimmed, lower case, no end punctuation):
    "Settle." is `settle`.
  - **`dim` and `lift` go from the light shown:** a light passed over isn't
    the light last asked.

  With one thought a second, a change at every step would read as a switch,
  not as a mood (CLAUDE.md rule 8). Tests:
  `the_ring_rests_after_the_streams_light`,
  `the_same_light_renews_and_only_a_change_rests`.
- **A step's own moves follow one another** ("lean, then look"). A later
  move of the step that is moving waits in the step's order (`follows` in the
  journal). It goes once the move before it ended, after a beat that differs
  from one time to the next (180, 260, 220 and 320 ms in turn,
  `steps::PAUSES_US`), as a person's second move comes just after the first
  and never on a metronome. The gate and the world view's holds are weighed
  again as each goes; held, what still waits is passed over. Only a move
  that ended `did` lets the next go: one `cut` (a person's stop), `dropped`
  (its holder refused it) or `failed` passes over what waits after it, so
  the lamp never carries on with its plan after being told to stop
  (`the move went cut, the 2 after it passed over` in the journal). A person's kept
  rules hold no move (they hold only what speaks on its own).
  A newer step with moves of its own replaces what still waits; a move from
  another step while the head moves is still passed over (`busy`).
  A lean is said `did` once it is in (0.7 s, `pai-body`), so the look after it
  goes a beat later, over the lean's way back, and not after its whole 2.9 s
  (`body.md`, "A lean and the look after it overlap").
- **Every hold kept, as the impulse path keeps them** (`decide`). Each act is
  the lamp's own (`ActFor::Own`):
  - a `gate/hold` of its output holds it, and a skill is held as a move
    without words is;
  - an unheard or stale `gate/hold` or `gate/senses` holds every act, a skill
    included;
  - a talk also waits while `gate/senses` is shut;
  - `world/state`'s `hold[]` holds its scope;
  - a person's kept rule (`memory/rules`: "don't say hello", "no news before
    nine", quiet hours) is about the lamp speaking first. So it holds a talk
    that answers nobody and a skill, which may speak. A nod, a light and a
    talk answering a line said to the lamp still go. It reads only the
    step's typed `kind` and `answers`: no word list reads the stream's text.
- A step the stream says again asks nothing twice, and at most six actions a
  step are taken. Each one passed over is a journal line with its short code
  (`busy`, `resting`, `kept`, `held`, `shut`, `world_holds`, `kept_rule`, `not_for_lamp`,
  `not_ours`, `empty`, `too_long`, `too_many`). No words are logged.
- Its claims are `skill`, the lamp's own, from `pai-choice`, on the host's
  clock.

## What it decides

**Since the Dec 22 design, only what is owed to a person goes this way**
(`kind: owed`: a reminder, a timer, a task's news). The lamp's own impulses
and the hello are still read, from `skills/impulses` and `mood/impulses`,
and never let through: the stream decides when the lamp acts by itself, and
its steps are carried out as above. What follows is the rule for what is
let through.

What the lamp would start by itself is raised as an impulse (`skills/impulses` from pai-skills, `mood/impulses` from pai-mood), and one function, `pai_choice::decide`, says go, wait or dropped on `policy/decisions` (today's `pai_msgs/Decision` with `about: "impulse"`, the contract's fields added: `impulse`, `verdict`, `why`, `to`, `opening`, `deadline_ms`, `skill`). It runs on its own thread in this process from its start, with no flag, and only listens while nothing is raised (`docs/brain-v3.md`, piece 5).

- **The rule.** The hello (`moment`) goes when someone has arrived or is settled, waits through talk and pauses, and is dropped when they leave, and once an hour to each person. The lamp's own idea (`own`) goes only to someone settled. Something owed to a person (`owed`, a due reminder) goes at any quiet, never over someone talking to the lamp, and over others' talk only after 120 s.
- **Holds hold their own scope.** `gate/hold` and `world/state.hold[]` are asked of `pai_msgs::GateHold::holds` (contract 0.9, "What a hold holds"), never weighed here. An impulse is the lamp's own act (the hello too) on one output: `speak` when it has words, a move when it has none. `own` and `all` hold it whatever its output, each other scope only its own output (a `light` hold holds no move), a scope this version doesn't know is passed over, and nothing holds what is owed. The voice's mute and the slide hold speaking. The gate starts shut: nothing of the lamp's own goes before `gate/senses` and `gate/hold` are heard. The people's kept rules (`memory/rules`, as `rules.rs` reads them) hold the hello and the lamp's own. **What a person asked for passes every hold** (the voice keeps its own mute for a reminder, as it always has).
- **Where a go goes.** With words, to the mind (`mind/moment`, every words impulse at one opening in one call, the hello first, a 2 s deadline the mind may not begin after); without, to its skill (`skills/run`, private, one at a time, each ask with its id, its cause and today's `Claim` at priority `skill`). With the mind not there (a call never sent, or refused unread), the go goes to the skill: a reminder to its own run, the hello to Welcome back's own hello; the mind is then skipped for 30 s. One `go` is told an impulse, whatever tries follow (a cut, a refusal, the mind leaving it to its skill): the skill's ask names the impulse as its cause. Each try that ends without it said doubles the wait before the next, from 5 s to 5 minutes at most, so a muted voice is not asked every 5 s. **One deadline for the choice, the mind and the voice:** the ask's `deadline_ms` is what is left of the 2 s window as it is sent (time it waited in the choice's queue counts), the mind counts it from the ask's stamp on the bus, and its ask of the voice expires with it. **The plain way goes only on the mind's answer, never on the choice's own clock,** so a taken answer late on its way is never passed over for a plain way already gone. The answer comes by the deadline; one not had 1.5 s past it is asked again under the same call id for 500 ms, and the bus gives back what that mind's server kept under the id, or the answer still to come. The second ask names no impulse, so a mind restarted since (fresh tables), or one that never had the first, refuses it unread and begins nothing. **Anything but that kept answer may have begun the words** (no answer, no server, a refusal): no plain way goes, and the impulse waits as begun for its own outcome (through the mind's decision, or its skill's), or 30 s without one decides it again; the mind is then skipped for 30 s. **A moment with a plain way goes plain once** (contract 0.8): the hello the mind has not begun in its window, or answers without taking, goes to Welcome back's own hello, once; not said then (refused, cut, no outcome), its moment has passed. The plain way goes on the mind's answer (by 2 s), so an impulse is never started twice. A moment with no plain way the mind leaves waits with the same doubling. A decision is the contract's `ImpulseDecision`: `to` and `deadline_ms` only for a go (2000 ms for the mind or the skill), `opening` one of the six (`away` with no world view). An impulse its skill let go is forgotten once its act ends.
- **Said once.** An owed impulse is ended only by words said (`robot/outcome` from the voice or a skill's `say`, matched by its cause, or by a `mind/decision` on that moment, or the kept `world/state.self.last`), whenever they come. A nod never ends it. A cut or refusal puts it back to wait for the next opening.
- **What happened next makes it more careful** (`learn/notes`, contract; Reviewer 1's HOLD on #12017). The choice keeps the newest 64 acts it let through that ended, by their outcome's ask, with their impulse, skill and kind. A note on one of those that is the lamp's own (`own`):
  - **`cut_in` or `left`:** that impulse is over, `dropped`, `not_wanted`, said as the note comes. It is never tried again, even while the skill still raises it. (`pai-learn` says `cut_in` only for an act that was `cut`, which alone would try it again 5 s on.) The skill's own impulses then wait, `wait`, `not_wanted_lately`: 10 min after the first such note, doubling with each one in a row, at most 1 h (`NOT_WANTED_WAIT`, `NOT_WANTED_WAIT_AT_MOST`).
  - **`went_on`** on one of its own acts clears the wait: it was welcome.
  - **`repeated`** and the rest change nothing.
  - Nothing owed, no moment (the hello) and nothing a person asked is ever touched by a note. A pet shooed off a desk doesn't come back five seconds later; it waits a good while, and tries again gently.

  Test: `a_note_that_the_person_did_not_want_it_makes_the_skills_own_starts_wait`.
- **The voice is a reminder's one speaker.** With the product's `PAI_SCHEDULE_SPEAK=skill`, the voice holds each due reminder for its skill's ask; the choice's go makes Reminders' own run (its look, `say = { from = "schedule" }`), which the voice says on its own reminder path and tells Schedule of. Not asked within 10 s, the voice says it itself, and the impulse ends as Schedule moves on. Never two speakers.

Tests: `cargo test -p pai-choice` (the rule, each fallback, the gate, holds, the kept rules, the hello's hour, the asks of the mind on a bus, the command line, the clock file), and its `--test it choice::` (scenes in `crates/choice/tests/fixtures/choice` on a fresh bus: the lamp's own need on `mood/impulses`, and one on the scene clock).
