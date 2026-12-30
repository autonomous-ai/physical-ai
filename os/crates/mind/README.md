# pai-mind

Brain v3's mind, first version ([brain-v3.md](../../docs/brain-v3.md), piece 6;
[the contract](../../docs/brain-v3-contract.md), a talk's pieces on `act/ask` and `mind/decision`).
The page for readers is [docs/mind.md](../../docs/mind.md): what it reads, asks, answers, its rules
and its times.

One handler, `Mind::hear`, has two ways in:

- **Every line settled as said to the lamp** (`src/aloud.rs`, contract 0.153): `call/verdict` says
  so, and `hearing/line` has the words. The answer goes out as a talk, in pieces through `pai-act`
  (`act/ask`), as the model writes it, until it is told that nobody will hear more.
- **A loopback chat-completions endpoint** for the eval (`pai-mind-eval`),
  `POST /v1/chat/completions` on `--listen` (default `127.0.0.1:18454`): one user message with model
  `lamp-mind`, streaming on. It takes a line from
  the voice's unit alone: on Linux a caller inside any other systemd service (an agent's task, an app) gets
  a 403, found as the kernel says (its socket in `/proc/net/tcp`, the process holding it, its
  cgroup), because the mind acts at the person's priority. A caller in no service (a login
  session) is refused too where systemd runs the host, as on a lamp; it is taken only where no
  systemd runs (the simulator's container, off Linux) or with `--login-callers` (a test's).

Every id the mind makes (a decision `d-…`, an act `d-…-a<n>`, a chat line `h-…`, a recall's call
id) carries a tag of the process's start (contract 0.2), so after a restart no actor answers a new
act from the replies it kept. The decision goes out as `pai_msgs::MindDecision`, checked first.

For each line it reads the kept `world/state` and the lamp's local time and date (`time.rs`, as
today's voice tells its second route), asks `memory/recall` (at most 400 ms, answered without it
after that), and asks the fast model with a small list of acts. On the chat door it sends
the model's text on as it comes, piece by piece, so the voice cuts its own first words and its
first sound waits for a few words, not a clause; a talk has the same pieces. It asks each act
of the actor that owns it, asks the model again, told what they came to and with its functions, until
it calls nothing more, and publishes `mind/decision` (`{id, cause: "line", cause_id, acts: [{actor, verb, setting}],
said, quiet}`: names and closed settings, no words; `quiet` only when nothing was said, as the
contract has it). The decision is said as the first words go, because pai-world gives a reply to the
decision said before it began; if the mind acts after those words, it is said again, whole, under
the same id. A line that says nothing is decided at its end. A newer line stops an
older answer at its next piece; the voice hanging up cuts it, and no act is asked after that. On the
chat door, an answer that ends whole ends with `[DONE]` (one that only acted, with no words, too); a
cut one doesn't, and a line with nothing said and nothing done gets a 502, so the voice knows. Each
line's journal line says how it ended, when its first words went and when it ended, and a model's
failure by its short code: never the words.

## Moments

`mind/moment` (private, `pai-act.service` as `pai`, and off Linux or in the virtual lamp's container (`LAMPOS_CONTAINER=1`) the mind's own user; `pai_msgs::MindMomentRequest`): `pai-act` asks for a `talk` of the
thinking's in its turn (`{talk, opening, deadline_ms}`): what to say, never the words. The mind words it in one model call
with the world view and what memory recalls for it, and says it through the voice (`voice/say`, `skill: mind`, exact). It
answers `{taken, said}` as soon as the voice has taken the first clause, inside `deadline_ms`; the rest follows once
written, unless a person's line or a newer moment has begun (one moment at a time). The ask to the voice carries the same
deadline, so the voice never starts words it was asked too late, and words it took past it are stopped (`cancel`). Past the
deadline, or with the voice refusing, nothing is said and nothing taken. A talk is said once by its id. While somebody is on
a call (`world/doing`, contract 0.5) the lamp's own words wait, and what a person is doing never reaches the model.

## Acts

At most two model rounds a line: one that may ask acts (at most four), one that only words them.

| Function | Ask | Actor | In the decision |
|---|---|---|---|
| `look` (a place of the one list's; the body's own whole-arm look there, one of `BodyMoveRequest::NAMED`). Any other move is an act of the library, by `act` | `act/ask`, `body` | `pai-act`, which asks `pai-body` | `body` · `move` · the move |
| `run_skill` (a name; arguments numbers, yes or no and short names only) | `act/ask`, `skill` | `pai-act`, which asks `pai-skills` | `skills` · `run` · the skill |
| `set_pose` (`normal`, `lower` or `sit`: the Pose skill's function and heights, held to `skills/pose/skill.toml` by a test; the gate holds it as a move) | `act/ask`, `skill`, `pose` with `args: {pose}` (contract 0.15) | `pai-act`, which asks `pai-skills` | `skills` · `run` · `pose` |
| each of the lamp's own settings (each owner's catalog, its crate as a library: volume, light, timers; one it doesn't offer now is refused by it). Only the lamp's own reach the model ("The twelve rules" below) | `act/ask`, `call`, its name and `args` | `pai-act`, which asks `pai-actions` | `actions` · its name · a single short value |
| `remember` (the person's words) | `memory/remember` | `pai-memory` | not listed: words, and memory is no actor |
| `start_agent_task` (the work, in the person's words) | `act/ask`, a `task` with the work | `pai-act`, which asks `pai-tasks` | `tasks` · `run` · `accepted` or its code |

For the task acts (verbs `run`, `stop` and `sign_in`) the setting is the answer's code, at most
32 bytes: a short code a server wrote is kept, any other text is `refused`. The decision's setting
is one string, so the target is not in it ([the contract](../../docs/brain-v3-contract.md),
"An ask, a claim, an outcome"; it once asked for `{target, answer}`, #11791 ask 2).

Every act is an `act/request` on `act/ask`: its id (`<decision>-a<n>`), and the line's id as `cause`
and `asked_by`, so `pai-act` gives it a person's turn and claim. One that `waits` its turn is taken,
and its end on `act/progress` says when it is done. An act refused, or whose actor isn't there or doesn't
answer within 1.5 s, is told to the model as a short
code (`not_there`, `no_answer`, `not_allowed`, its own `why`); a function outside the list, a move
not on it or a skill argument that is free text is refused before any ask.

An act its actor took is told as done only when its end on `act/progress` is `done` (`src/outcomes.rs`,
checklist test 35). A round's acts wait for their outcomes together, at most `OUTCOME_WAIT`
(1.5 s); each result then carries `state`: `done`, `failed`/`dropped`/`cut` (with `ok: false` and
the actor's `why`), or `started` when none has come yet.

The line after a cut-in is told of it (`src/repair.rs`, checklist test 161): the voice's
`act/progress` ending the mind's own words `cut` by the person (a say, `by: person`, or pai-world's
`reply`) marks that decision, and the next line gets `CUT_NOTE`, once.

A cut that no words came of (a last `hearing/line` with none, contract 0.110) is the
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
- **Only the lamp's own settings** (R11, R12): the model gets only the
  volume, the light and the six timer and reminder functions. They go through `pai-act` to
  their owners; `pai-voice` keeps the night's limits. Anything else (a send, a forget, a
  rename, an install) is neither given nor asked: an act in a person's name waits for that
  person's own yes at its tool, and reaches the mind only by a change to `rules.rs`. A task for an
  agent is the one such act the mind has, and it goes to `pai-tasks`.
- **A task for an agent waits for its person's yes** (R12; [the mind's
  checklist](../../docs/brain-v3-mind-checklist.md), rows 33, 135 and 155): the one act in a
  person's name the mind has, checked in code in `src/tasks.rs` ("Long work" below).

The rest are out of its reach by how it is built: it plays no sound (R2, R3), opens no camera or
microphone (R6 to R8), and asks the body only for named moves, which the body bounds (R10).

## Long work: started on the asking

The mind asks `pai-tasks` for work and for a skill by the same one message, `tasks/request` (contract
0.217), only when it is given a place for it (`Mind::with_tasks`; `pai-mind` always is).
`start_agent_task {task, on?}` starts it for the line that asks: the asking is the yes (contract 0.269).
A program's note is never offered it, and one that calls it anyway starts nothing. It is offered only while an
agent can take the work (`Senses::places_taking`): the lamp's own default engine ready (`tasks/engines`), or a
computer online with an agent there (`tasks/targets`), and with a remote default set, not the lamp's own engine, as
work naming no place goes there; `web_search`, `stop_agent_task` and `sign_in_computer` stay
offered either way (#13122). It stands after the functions always offered, so those before it are the same byte for
byte whether it is offered or not (#13151).

Its description draws the line with `web_search` by meaning: a subject the person wants researched or
looked into for them, or something found out and written up, is the agent's, even when the web could
answer part of it now; `web_search` answers a question now, and a fact of how things stand now stays a
look-up however it is asked. Only `start_agent_task` says it: `web_search` is offered without it too
(#13102: on the test lamp all three such jobs went to `web_search` before).

Its description draws the line with `web_search` by meaning: a subject the person wants researched or
looked into for them, or something found out and written up, is the agent's, even when the web could
answer part of it now; `web_search` answers a question now, and a fact of how things stand now stays a
look-up however it is asked. Only `start_agent_task` says it: `web_search` is offered without it too
(#13102: on the test lamp all three such jobs went to `web_search` before).

**The ask** has the act's id (`<decision>-a<n>`, carrying the process's start tag, so a restarted
mind never reuses one) and the line it answers as its cause. The id is the work's number, so asking
again under it never starts it twice. `src/outcomes.rs` waits for what comes of it: `tasks/progress`
names the ask (begun, and where, unless it waits its turn), or its end says why it didn't begin. If `pai-tasks` began again after
the ask and has no such work, it is asked again. If neither is known in time, the model is told just
that, and is told of the work once it is on `tasks/progress`.

pai-tasks ends every ask with one end on `act/progress` (`who: "tasks"`, `what: "run"`, `ask` its id,
`cause` its line): refused is `dropped` with its code, then `did`, `cut` or `failed` as the task ends
(`crates/tasks/src/runtime/bus_tasks.rs`).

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
boot's, the decision is stamped on that clock, and the mind's own times (a line's
`start_us`) are its. What an actor judges stays on the host's clock, as the actors run on it: a
claim's `until_us` and `clock_id` (the kernel's boot id), and `voice/say`'s `start_before_us`. `pai-sim run --brain` passes them when the run's scene
clock was made ahead (#11949, Brain Loop's).

`deploy/product/pai-mind.service` is its unit. It runs the mind as `pai`, with the voice's settings and
key, and the person's own model keys, as its credentials (`--second-config %d/second --key-file %d/key
--own-keys %d --judge talk`). `pai-sim run DIR` starts it when the binary is beside pai-sim, with
`DIR/mind/second.json` as its settings when that file is there.

## Not yet

- Memory takes `memory/recall` from `pai-mind.service` (#11841, recall only). What memory recalled
  ahead of a line is asked by that line's own id (`{"ahead": LINE}`, never the newest line's), and
  is left out of the model's call for now (`bus_door::AHEAD_IN_THE_CALL`): it goes in once memory
  confirms at hand-over that the line is its person's. The words recall is taken as before.
- `mind/thread` and `mind/moment` come later.
