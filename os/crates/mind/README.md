# pai-mind

Brain v3's mind, first version ([brain-v3.md](../../docs/brain-v3.md), piece 6;
[the contract](../../docs/brain-v3-contract.md), `mind/hear` and `mind/decision`).
The page for readers is [docs/mind.md](../../docs/mind.md): what it reads, asks, answers, its rules
and its times.

One handler, `Mind::hear`, serves two doors:

- **The voice's hand-over** ([second-voice.md](../../docs/second-voice.md), "Local agent as the
  mind"): a loopback chat-completions endpoint, `POST /v1/chat/completions` on `--listen`
  (default `127.0.0.1:18454`). The voice sends the final line as one user message with model
  `lamp-mind`, streaming on, and speaks the answer as it streams back. The voice itself no longer
  uses it: it hands every line by `mind/hear` (`PAI_SECOND_AGENT_URL=bus:mind/hear`, its only way);
  the eval (`pai-mind-eval`) and the virtual lamp's stand-in voice still do. It takes a line from
  the voice alone: on Linux a caller inside any other systemd service (an agent's task, an app) gets
  a 403, found as the kernel says (its socket in `/proc/net/tcp`, the process holding it, its
  cgroup), because the mind acts at the person's priority. A caller in no service (a login
  session) is refused too where systemd runs the host, as on a lamp; it is taken only where no
  systemd runs (the simulator's container, off Linux) or with `--login-callers` (a test's).
- **The bus ask `mind/hear`** (private, the voice's unit): `pai_msgs::MindHearRequest`, checked and
  answered at once. The answer's words are then asked for by `mind/words` (private too), again after
  each reply, as they are written: `{words: [..], ended}`. A stop there, or a voice that began to ask
  and went silent for 3 s, is the hang-up of this door. Point the voice at it with
  `PAI_SECOND_AGENT_URL=bus:mind/hear`.

Every id the mind makes (a decision `d-…`, an act `d-…-a<n>`, a chat line `h-…`, a recall's call
id) carries a tag of the process's start (contract 0.2), so after a restart no actor answers a new
act from the replies it kept. The decision goes out as `pai_msgs::MindDecision`, checked first.

For each line it reads the kept `world/state` and the lamp's local time and date (`time.rs`, as
today's voice tells its second route), asks `memory/recall` (at most 400 ms, answered without it
after that), and asks the fast model with a small list of acts. On the chat door it sends
the model's text on as it comes, piece by piece, so the voice cuts its own first words and its
first sound waits for a few words, not a clause; the bus door gives the same pieces. It asks each act
of the actor that owns it, asks the model once more, with no functions, to word what the acts came
to, and publishes `mind/decision` (`{id, cause: "line", cause_id, acts: [{actor, verb, setting}],
said, quiet}`: names and closed settings, no words; `quiet` only when nothing was said, as the
contract has it). The decision is said as the first words go, because pai-world gives a reply to the
decision said before it began; if the mind acts after those words, it is said again, whole, under
the same id. A line that says nothing is decided at its end. A newer line from either door stops an
older answer at its next piece; the voice hanging up cuts it, and no act is asked after that. On the
chat door, an answer that ends whole ends with `[DONE]` (one that only acted, with no words, too); a
cut one doesn't, and a line with nothing said and nothing done gets a 502, so the voice knows. Each
line's journal line says how it ended, when its first words went and when it ended, and a model's
failure by its short code: never the words.

## Moments

`mind/moment` (private, `pai-act.service` as `pai`, and off Linux or in the virtual lamp's container (`LAMPOS_CONTAINER=1`) the mind's own user; `pai_msgs::MindMomentRequest`): the choice lets
the impulses with words through at an opening (`{impulses, opening, deadline_ms}`) and asks the mind
to say them. None stands on a lamp any more: nothing says `skills/impulses` since the mind picks
when a skill runs, so `pai-act` asks with an empty list and this half goes with it. In a test it
takes the asked ones with words that are a `moment` or the lamp's `own` (the hello, its line for
company), words them in one model call from their skill, kind and facts (numbers and states only)
and the world view, and says them through the voice (`voice/say`, `skill: mind`, exact). It answers
`{taken, said}` as soon as the voice has taken the first clause, inside `deadline_ms` less 150 ms;
the rest follows once written, unless a person's line or a newer moment has begun (one moment at a
time). The ask to the voice carries the choice's own deadline, so the voice never starts words it
was asked too late, and words it took past the mind's deadline are stopped (`cancel`): the choice
then runs the skill, and the lamp never says a hello twice. Each says carries `start_before_us`
3 s on, so words for a moment that has passed are never said. Only impulses that pass the contract's
check and are still in date are taken, and the model is told never to recite the facts' numbers. An `owed` impulse is never taken:
its words (a reminder's) stay with its skill and never travel on the bus, so the choice runs the
skill plain. Past the deadline, or with the voice refusing, nothing is said and nothing taken: the
choice runs the skill itself, and the lamp never says one thing twice. The decision goes out with
`cause: moment` and the first taken impulse as `cause_id`.

`voice/say` takes the mind only once the voice names `pai-mind.service` (as `pai`) among its callers:
one line in pai-voice, asked of the Vision lead. What a person is doing (`world/doing`, contract 0.5)
is not read yet: the choice holds an impulse while the person is busy, and it never reaches the
model.

## Acts

At most two model rounds a line: one that may ask acts (at most four), one that only words them.

| Function | Ask | Actor | In the decision |
|---|---|---|---|
| `move` (any of the contract's `BodyMoveRequest::NAMED`, the names every body plays, v1's recorded moves such as `happy_wiggle` among them) | `body/move` | `pai-body` | `body` · `move` · the move |
| `run_skill` (a name; arguments numbers, yes or no and short names only) | `skills/run` | `pai-skills` | `skills` · `run` · the skill |
| `set_pose` (`normal`, `lower` or `sit`: the Pose skill's function and heights, held to `skills/pose/skill.toml` by a test; the gate holds it as a move) | `skills/run`, `{skill: "pose", args: {pose}}` (contract 0.15) | `pai-skills` | `skills` · `run` · `pose` |
| each of the lamp's own settings in `pai-actions`' catalog (its crate as a library: volume and light; one it doesn't offer now is refused by it). Only the lamp's own reach the model ("The twelve rules" below) | `actions/call` (`{op: call, name, args}`) | `pai-actions` | `actions` · its name · a single short value |
| `remember` (the person's words) | `memory/remember` | `pai-memory` | not listed: words, and memory is no actor |
| `start_agent_task` (the work, in the person's words) | `tasks/status`, `tasks/prepare` | `pai-tasks` | `tasks` · `prepare` · `accepted` or its code |
| `confirm_agent_task` (offered only while a yes could count; "Long work" below) | `tasks/status`, the `tasks/run` goal | `pai-tasks` | `tasks` · `run` · `accepted` or a code |

For the task acts (verbs `prepare`, `run` and `cancel`) the setting is the answer's code, at most
32 bytes: a short code a server wrote is kept, any other text is `refused`. The decision's setting
is one string, so the target is not in it ([the contract](../../docs/brain-v3-contract.md),
"An ask, a claim, an outcome"; it once asked for `{target, answer}`, #11791 ask 2). The `cancel`
act is the mind's own, on a plain no: it drops the offer and asks nothing of pai-tasks, so its
setting is `accepted` (the offer was dropped).

The contract's new asks (`body/move`, `skills/run`) carry `{id, cause, claim}`: the act's id
(`<decision>-a<n>`), the line's id, and a claim at the person's priority for 10 s on the host's
monotonic clock. The asks that exist today (`actions/call`, `memory/remember`) keep their shapes.
An actor that refuses, isn't there or doesn't answer within 1.5 s is told to the model as a short
code (`not_there`, `no_answer`, `not_allowed`, its own `why`); a function outside the list, a move
not on it or a skill argument that is free text is refused before any ask.

An act its actor took is told as done only when its `robot/outcome` says `did` (`src/outcomes.rs`,
checklist test 35). A round's acts wait for their outcomes together, at most `OUTCOME_WAIT`
(1.5 s); each result then carries `state`: `done`, `failed`/`dropped`/`cut` (with `ok: false` and
the actor's `why`), or `started` when none has come yet.

The line after a cut-in is told of it (`src/repair.rs`, checklist test 161): the voice's
`robot/outcome` ending the mind's own words `cut` by the person (a say, `by: person`, or pai-world's
`reply`) marks that decision, and the next line within `CUT_HEARD` (20 s) gets `CUT_NOTE`, once.

A cut that no words came of (`mind/hear` with empty `words` and a `cut`, contract 0.110) is the
model's too (`Held::for_no_words`): told what was heard and what was not, it goes on with the rest,
asks whether they said something, or stays quiet. It gets no functions, and a failure says nothing.

## The twelve rules

The mind's side of [the twelve rules that stay in code](../../docs/brain-v3-rules-in-code.md)
(`src/rules.rs`). They are checked in code before every ask, never in the prompt, so no model can
talk the mind round them:

- **A stop ends the acts too** (R1, R4, R5): once the answer is cut (the voice stopped reading
  it) or a newer line has come, no act the model asked is asked any more. The model is told
  `cut` or `superseded`.
- **The gate's hold** (`gate/hold`, as the world view's `hold[]` carries it): each act is asked of
  `GateHold::holds` as a person's, on its output (a move, the light), read afresh before each act.
  Every act in answer to a line is the person's, and no scope, `all` included, holds one (contract
  0.9, 0.10): a person's turn is never held in part. The body and the voice keep their own reflexes
  to a hand whatever the mind asks.
- **Only the lamp's own settings** (R11, R12): of `pai-actions`' catalog, the model gets only the
  volume, the light and the six timer and reminder functions. They go through `pai-actions`,
  which keeps the night's limits. Anything else in `pai-actions`' catalog (a send, a forget, a
  rename, an install) is neither given nor asked: an act in a person's name waits for that
  person's own yes at its tool, and reaches the mind only by a change to `rules.rs`. A task for an
  agent is the one such act the mind has, and not through `pai-actions`.
- **A task for an agent waits for its person's yes** (R12; [the mind's
  checklist](../../docs/brain-v3-mind-checklist.md), rows 33, 135 and 155): the one act in a
  person's name the mind has, checked in code in `src/tasks.rs` ("Long work" below).

The rest are out of its reach by how it is built: it plays no sound (R2, R3), opens no camera or
microphone (R6 to R8), and asks the body only for named moves, which the body bounds (R10).

## Long work: `tasks/prepare`, then `tasks/run` on a yes

The mind hands work to the lamp's agent as the voice does today, with the voice's two functions
and wire (`crates/voice/src/agent_tasks.rs`), only when it is given a place for it
(`Mind::with_tasks`; `pai-mind` always is). R12's yes is checked in code (`src/tasks.rs`):

- **Letting go.** Work the mind lets go (replaced, declined, never said, lapsed) is dropped here
  and never asked of pai-tasks again: pai-mind is no caller of `tasks/cancel` (contract 0.6), so
  the prepared work lapses there after its 120 s (`CONFIRM_MS`). The voice cancels it at once.
  Until then it stays prepared in pai-tasks (not spent), so many re-asks reach its `MAX_TASKS`
  (16) sooner than the voice's would.
- `start_agent_task {task}` **offers** the work. Any offer before it is let go, whatever the new
  prepare answers. Then `tasks/status` for the store's guard and `tasks/prepare` with the work
  and the target. Nothing starts; told the answer, the model reads the work back and asks in its
  second round. The new offer waits for a yes only if the line's answer ended whole and said
  something after the prepare: a read-back cut, superseded or never said (words before the call
  are no read-back) is let go, as the voice's `may_confirm` takes only a heard line; so is one a
  plain no or another start revoked while its answer ran. The offer
  holds its line, the person's slot (`who`) and what pai-tasks prepared.
- While an offer waits and a yes on this line could start it (the checks below, with 8 s left for
  the model's answer), the line's model is told so with the voice's `pending_note` text (its
  plain case, word for word), and only then is `confirm_agent_task {}` among its functions.
- A **plain no** (the voice's `plain_no`: "No.", "No thanks.", "Don't start it.") on a line that
  could have said yes drops the offer before the model is asked and tells the model the voice's
  `DECLINED_NOTE`, as the voice's `declined` does. The decision has `tasks` · `cancel` ·
  `accepted`.
- `confirm_agent_task {}` **starts** it: the status again, then the `tasks/run` goal, a `confirm`
  of what was prepared, refused before it is sent when the status names no session. It is taken
  only on a later line than the offer's, within 120 s, and a lapsed offer is let go. **Who:** as the voice's `may_confirm` and the contract's consent (0.6), there is
  no check of who said the yes; the person's slot is carried for the record. Refusing when the
  offer and the yes come from two placed people waits for a test with real people.
- The confirm **takes the offer out** before the run, so a line overlapping it can't let go or start
  the work being started. Only a refusal that proves nothing ran (`NOTHING_RAN` in `src/tasks.rs`:
  refused before sending, by the bus or pai-tasks' route, or by pai-tasks before its commit,
  such as `stale_confirmation`, `bad_guard`, `no_status`) puts it back for the next yes. Every
  other answer (`uncertain`, `storage`, `busy`, `timed_out`, `unavailable`, ...) may follow a
  commit, so the offer is forgotten. A start or a plain no while the run is
  in flight revokes the offer (a counter, bumped under the offer's lock even when the slot is
  empty), so a nothing-ran refusal then lets it go instead of putting it back. Any plain no
  revokes, whoever says it: the safe direction: a revoked offer only has to be asked for again. A
  no said while the run is in flight revokes it but records no `tasks` · `cancel` · `accepted` and
  gives the model no `DECLINED_NOTE` (the offer is out of the slot then): consent holds, only the
  record is missing. A started offer is
  gone, so a second yes starts nothing.
- A confirm the mind refuses itself asks nothing of pai-tasks: the model is told why (`no_offer`,
  `same_line`, `lapsed`) and words it in its second round, as the voice's model is
  told "Not started: …", and the decision has `tasks` · `run` · that code. Words the model wrote
  before its call, in its first round, can't be taken back: a read-back that promised more than
  pai-tasks then took (a refused prepare) is corrected only by the second round's words.

**Call ids** (contract 0.6, "An ask's bus call id is its ask id"): the prepare goes under its ask
id, and the `tasks/run` goal under its own; the status read before each goes under
`<ask id>-s` or `-c`. The status and prepare requests' `uncertain`, `busy` and `timeout`
are asked again as the voice's `ask_until_sure` asks: after 100 ms, while more than that is left of
3.5 s for the whole call, each try given what is left, with the same body (so the same guard
request id, which gives back what was done if it was) under a new bus call id
(`<ask id>-a1`, `-a2`, ...), since the bus keeps each call id's reply and would give the same
`uncertain` back: a retried prepare's call id is so not its ask id, a deviation the prepare's
having no outcome makes harmless. **The `tasks/run` goal is tried once,** under the ask id itself,
so its outcome carries the ask id: a try under another call id would be an ask the decision never
named, so pai-world's kept `self.last` would hold an outcome for an id nobody asked under. On a
lamp the requests take answers from `pai-tasks.service` alone (`new_private_from`), since
`prepare` carries the person's words; the `tasks/run` goal (ids and a digest, no words) has no such
client in `pai_bus::action`.

Each ask is `{id, cause, claim}`, as the other acts': the act's id (`<decision>-a<n>`, carrying
the process's start tag, so a restarted mind never reuses one; with a step's suffix at most 57
bytes, within an id's 64), the line's id, and a claim at the person's priority for 10 s. The
prepare and confirm bodies carry the `cause` and the `claim` (pai-tasks takes them as optional
fields), and pai-tasks puts the confirm's cause in the `tasks/run` goal's outcome. Guard request
ids are
`mind-<step>-<nonce>`, 31 bytes at most, within pai-tasks' 64.

**The target** is `PAI_TASKS_TARGET`, else `office`, as the voice reads it. The voice's further
pick (the lamp's own target when pai-tasks has one, #5978, and a person naming who does the work)
is not made here.

**Copies of the voice's constants**, since pai-mind doesn't depend on pai-voice: `CONFIRM_WITHIN`
(120 s, also pai-tasks' `CONFIRM_MS`), `TARGET_ENVIRONMENT` and `DEFAULT_TARGET`, the
`pending_note` and `DECLINED_NOTE` texts, `plain_no` with its `NO_WORDS` and `NO_BESIDE`,
`ASK_AGAIN` and `AGAIN_AFTER`, `nonce()`, and `TASK_LIMIT`, the voice's `agent_tasks::DEADLINE`
(3.5 s). The voice's corrected-ask and new-ask notes and its other task functions are not here.

pai-tasks ends every `tasks/run` goal with one `robot/outcome` (`who: "tasks"`, `what: "run"`,
`ask` the goal's call id, `cause` the confirm's): refused is `dropped` with its code, then `did`, `cut` or
`failed` as the task ends (`crates/tasks/src/runtime/bus_tasks.rs`). An owner's `uncertain` or
`storage` on a confirm is `failed`, `uncertain`, as `actions/done` tells it; so is a confirm the
owner committed whose goal could not then be taken. pai-world's bridge does not cover these: it
reads `actions/done`, which only pai-tasks' socket requests publish.

## The model

The fast model the voice's second route asks, from the same settings file (`--second-config`, the
voice's `second.json`): DeepSeek through the relay, thinking off, at temperature 0.3, when the
settings name the relay; otherwise the configured `llm_*` chat. A small streamed chat client of
its own (reqwest, rustls with ring): no dependency on pai-voice. Plain `http` only to a loopback
literal, for the scripted model on the same machine. Without `--second-config` it runs, and every
line fails at once, saying so. The settings and the key are read as the voice reads its private
files: not a link, owned by this user or root, written by their owner alone, and small; a file that
doesn't parse is named by where, never with its contents. An answer's body is read to its end after
`[DONE]`, so its connection is kept for the next line, and as a talk begins (the world view
shows someone just come, a conversation open or a line being said) a connection idle 20 s is opened again ahead of the line, as
the voice warms its chat.

## Running it

    pai-mind --bus-root /run/pai-bus [--listen 127.0.0.1:18454] [--second-config FILE [--key-file FILE]] [--clock-file FILE --boot-id ID]

`--clock-file` with `--boot-id` (both or neither) runs it on another clock, as the virtual lamp's
scripted desk does (`pai-sim scene-clock DIR`: `DIR/scene-clock` and `pai-sim-scene`), as
`pai-posture`, `pai-attention` and `pai-world` take them: the bus takes the scene's messages as this
boot's, the decision is stamped on that clock, and the mind's own times (a line's `start_us`, an
impulse's date) are its. What an actor judges stays on the host's clock, as the actors run on it: a
claim's `until_us` and `clock_id` (the kernel's boot id), and `voice/say`'s `start_before_us`. `pai-sim run --brain` passes them when the run's scene
clock was made ahead (#11949, Brain Loop's).

`deploy/product/pai-mind.service` is its unit. It runs the mind as `pai`, with the voice's settings and
key, and the person's own model keys, as its credentials (`--second-config %d/second --key-file %d/key
--own-keys %d`). `pai-sim run DIR` starts it when the binary is beside pai-sim, with
`DIR/mind/second.json` as its settings when that file is there.

## Not yet

- Memory takes `memory/recall` from `pai-mind.service` (#11841, recall only). What memory recalled
  ahead of a line is asked by that line's own id (`{"ahead": LINE}`, never the newest line's), and
  is left out of the model's call for now (`bus_door::AHEAD_IN_THE_CALL`): it goes in once memory
  confirms at hand-over that the line is its person's. The words recall is taken as before.
- On a lamp, `actions/call` and `memory/remember` take today's callers alone (the voice, control,
  skills, cloud), so the mind's settings and remembering are refused (`not_allowed`) until those
  servers name `pai-mind.service`; `body/move` and `skills/run` are served once their pieces land.
- The `tasks/run` goal's reply is taken from any sender: `pai_bus::action` has no
  `Client::new_private_from` yet (a follow-up in pai-bus). Its goal carries no words, and a
  forged acceptance can't start work twice: pai-tasks answers a second confirm of the same
  prepared work `stale_confirmation`.
- pai-tasks takes `pai-mind.service` for `tasks/status`, `tasks/prepare` and `tasks/run`, as the
  contract lists them, but not for `tasks/cancel`, so the mind never cancels: work it lets go
  lapses in pai-tasks after its 120 s (`CONFIRM_MS`).
- `mind/thread` and `mind/moment` come later.
