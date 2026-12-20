# pai-mind

Brain v3's mind, first version ([brain-v3.md](../../docs/brain-v3.md), piece 6;
[the contract](../../docs/brain-v3-contract.md), `mind/hear` and `mind/decision`).
The page for readers is [docs/mind.md](../../docs/mind.md): what it reads, asks, answers, its rules
and its times.

One handler, `Mind::hear`, serves two doors:

- **The voice's hand-over** ([second-voice.md](../../docs/second-voice.md), "Local agent as the
  mind"): a loopback chat-completions endpoint, `POST /v1/chat/completions` on `--listen`
  (default `127.0.0.1:18454`). The voice sends the final line as one user message with model
  `lamp-mind`, streaming on, and speaks the answer as it streams back. Point the voice at it with
  `PAI_SECOND_CHAT=agent` and `PAI_SECOND_AGENT_URL=http://127.0.0.1:18454/v1`. It takes a line from
  the voice alone: on Linux a caller inside any other systemd service (an agent's task, an app) gets
  a 403, found as the kernel says (its socket in `/proc/net/tcp`, the process holding it, its
  cgroup), because the mind acts at the person's priority. A caller in no service (a login
  session) is refused too where systemd runs the host, as on a lamp; it is taken only where no
  systemd runs (the simulator's container, off Linux) or with `--login-callers` (the simulator's and a test's).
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

`mind/moment` (public, `pai-policy.service` as `pai`; `pai_msgs::MindMomentRequest`): the choice lets
the impulses with words through at an opening (`{impulses, opening, deadline_ms}`) and asks the mind
to say them. The mind reads the standing impulses (`skills/impulses` and `mood/impulses`, kept),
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

`voice/say` takes the mind only once the voice names `pai-mind.service` (as root) among its callers:
one line in pai-voice, asked of the Vision lead. What a person is doing (`world/doing`, contract 0.5)
is not read yet: the choice holds an impulse while the person is busy, and it never reaches the
model.

## Acts

At most two model rounds a line: one that may ask acts (at most four), one that only words them.

| Function | Ask | Actor | In the decision |
|---|---|---|---|
| `move` (the contract's `BodyMoveRequest::NAMED`: `nod`, `headshake`, `look_left`, `look_right`, `look_up`, `look_down`, `look_at_face`) | `body/move` | `pai-body` | `body` · `move` · the move |
| `run_skill` (a name; arguments numbers, yes or no and short names only) | `skills/run` | `pai-skills` | `skills` · `run` · the skill |
| each of the lamp's own settings in `pai-actions`' catalog (its crate as a library: volume and light; one it doesn't offer now is refused by it). Only the lamp's own reach the model ("The twelve rules" below) | `actions/call` (`{op: call, name, args}`) | `pai-actions` | `actions` · its name · a single short value |
| `remember` (the person's words) | `memory/remember` | `pai-memory` | not listed: words, and memory is no actor |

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
  which keeps the night's limits. Anything else there (a send, a task for an agent, a forget, a
  rename, an install) is neither given nor asked: an act in a person's name waits for that
  person's own yes at its tool, and reaches the mind only by a change to `rules.rs`.

The rest are out of its reach by how it is built: it plays no sound (R2, R3), opens no camera or
microphone (R6 to R8), and asks the body only for named moves, which the body bounds (R10).

## The model

The fast model the voice's second route asks, from the same settings file (`--second-config`, the
voice's `second.json`): DeepSeek through the relay, thinking off, at temperature 0.3, when the
settings name the relay; otherwise the configured `llm_*` chat. A small streamed chat client of
its own (reqwest, rustls with ring): no dependency on pai-voice. Plain `http` only to a loopback
literal, for the scripted model on the same machine. Without `--second-config` it runs, and every
line fails at once, saying so. The settings and the key are read as the voice reads its private
files: not a link, owned by this user or root, written by their owner alone, and small; a file that
doesn't parse is named by where, never with its contents. An answer's body is read to its end after
`[DONE]`, so its connection is kept for the next line, and as a talk begins (the world view's `open`
turns to `arrived`, `to_me` or `paused`) a connection idle 20 s is opened again ahead of the line, as
the voice warms its chat.

## Running it

    pai-mind --bus-root /run/pai-bus [--listen 127.0.0.1:18454] [--second-config FILE] [--clock-file FILE --boot-id ID]

`--clock-file` with `--boot-id` (both or neither) runs it on another clock, as the virtual lamp's
scripted desk does (`pai-sim scene-clock DIR`: `DIR/scene-clock` and `pai-sim-scene`), as
`pai-posture`, `pai-attention` and `pai-world` take them: the bus takes the scene's messages as this
boot's, the decision is stamped on that clock, and the mind's own times (a line's `start_us`, an
impulse's date) are its. What an actor judges stays on the host's clock, as the actors run on it: a
claim's `until_us` and `clock_id` (the kernel's boot id), and `voice/say`'s `start_before_us`. `pai-sim run --brain` passes them when the run's scene
clock was made ahead (#11949, Brain Loop's).

`pai-mind.service` here is its unit. It stays beside the crate, not in `deploy/product`, until the
mind joins the product build. `pai-sim run DIR` starts it when the binary is beside pai-sim, with
`DIR/mind/second.json` as its settings when that file is there.

## Not yet

- Memory takes `memory/recall` from `pai-mind.service` (#11841, recall only). What memory recalled
  ahead of a line is asked by that line's own id (`{"ahead": LINE}`, never the newest line's), and
  is left out of the model's call for now (`bus_door::AHEAD_IN_THE_CALL`): it goes in once memory
  confirms at hand-over that the line is its person's. The words recall is taken as before.
- On a lamp, `actions/call` and `memory/remember` take today's callers alone (the voice, control,
  skills, cloud), so the mind's settings and remembering are refused (`not_allowed`) until those
  servers name `pai-mind.service`; `body/move` and `skills/run` are served once their pieces land.
- Agents (`tasks/run`) are not in the list yet: handing work to an agent needs the person's yes
  first (rule R12), and the tasks' prepare-then-confirm flow.
- `mind/thread` and `mind/moment` come later.
