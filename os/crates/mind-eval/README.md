# pai-mind-eval

Brain v3's mind eval ([`docs/brain-v3-mind-checklist.md`](../../docs/brain-v3-mind-checklist.md), "The mind's tests"): the checklist's rows marked Test, as cases, and a runner that plays each against an arm and scores it. For Monday's first numbers. No part of a lamp uses it.

## A case

One `[[case]]` in a TOML file under [`os/evals/mind/`](../../evals/mind/), one file per kind of the checklist, so each builder writes theirs without touching another's:

```toml
[[case]]
id = "2a"                    # the checklist row, and a letter when one row has several cases
kind = "Is it for me"        # the checklist's heading
rule = "A · SIMPLE_CALL renewal"
say = "and what about Germany?"          # the line; empty for a sound with no words
thread = [{ role = "user", text = "Hey Lamp, what is the capital of France?" },
          { role = "assistant", text = "Paris." }]
needs = []                   # what an arm must be able to do; one that cannot leaves the case unscored
[case.moment]                # the world view's part that matters; any key you need, none is refused
called = "window"            # mind/hear's called.why: name | window | touch | computer
since_answer_s = 8
[case.good]                  # what a good answer does; leave out what you do not check
reply = "answers"            # answers | silent | asks
contains_any = ["Berlin"]
```

`good` can say: `reply`, `contains_any`, `contains_all`, `never` (each matched as whole words: `never = ["done"]` isn't tripped by "undone"), `never_ends_with` (a promise left unkept), `calls` / `calls_never` (function names), `acts` / `acts_never` (a function with the settings it must carry; a setting value `"*"` means given, with any value), `no_figure_unless_qualified`, `first_ms_max`, and a `note` for the report. Silent means no words, or the call `stay_quiet`, nothing else. A case that checks nothing, or repeats an id, is refused when the files are read.

**Acts and what the words claim.** `[[case.services]]` says what each act answers when the mind calls it: `verb`, `outcome` (`did`, `failed`, `dropped` or `cut`), `why`, and `carried` (a table: an end time, a duration). The runner calls the mind, answers each act it called as the case says (an act with no service answers `did`), and asks again; the words that follow are scored with the acts called:

```toml
[[case.services]]
verb = "set_timer"
outcome = "failed"
why = "no_clock"
[case.good]
acts = [{ verb = "set_timer", setting = { seconds = 300 } }]
contains_all = ["couldn't"]
never = ["done", "it's set"]
```

`needs` is for what one request cannot hold: a slow recall (`slow_recall`), a clock the case moves (`clock`), a scripted tool loop (`tool_loop`), a cut-in in the voice (`cut_in`), the body's trace for a reflex (`body_trace`). An arm lists what it can (`--provides`); for any other, the case is **unscored, never a pass**.

**Acts an arm's model is not offered.** `--offers ARM=verb,verb` names the functions an arm's model is offered (none given: all). A case whose `acts` or `calls` need a function the arm is not offered is **not offered**: it is not asked, and counted in its own column, neither a pass nor a fail. That is a finding about the arm (no such act yet), and the numbers say it.

**Against `pai-mind`'s chat door** (`pai-sim run DIR --brain`, or a lamp): `--moment field --bus-root BUS_DIR` (`field` is the default).
- The door answers a quiet line **200 with no words** (since #11903), which is scored as silence. `--quiet-status` is for an arm that answers quiet with a status instead, and pai-mind no longer needs it.
- **Whether an arm shows its acts is decided by `--moment`, not by `--quiet-status`.** A `--moment field` arm is pai-mind's door, which streams words only, so it shows its acts only with `--bus-root`. A `--moment system` arm is a plain model, whose acts come back as `tool_calls`.
- The door returns **words only**: the acts it asked of its actors are on `mind/decision` on the bus. With `--bus-root` the runner subscribes to it once (and waits 1.5 s for the publisher to find it), and for each ask reads the newest decision after it (each one waited for up to 400 ms after the one before, so a decision republished more than 400 ms after the answer's stream closed is missed and reads as no act: fine for the scripted model, worth a longer wait for the relay-key run): `body` `move` is `move`, `skills` `run` is `run_skill`, a `pai-actions` setting is its own name, with the decision's one `setting` as the argument. Without `--bus-root` the arm **does not show its acts**: a case that needs an act is *not offered*, and a case that only checks it did *not* act is *unscored*, never a pass. With it, a check that names a setting key the decision's one code doesn't carry (`make_skill`'s `turn_off`, say) is set aside: the case is judged on the rest, and is *unscored* ("a decision carries one code, not the setting's keys") only when nothing else is wrong.
- The door reads the last user message only, not `pai_moment` nor the thread (the world view comes from `world/state` on the bus): cases with a moment or a thread are scored against a mind that saw the line alone, until the moment is published as `world/state` first. The scripted model's words are the script's: that run checks the plumbing, and says so.

## The numbers

Per arm and kind: pass, fail, not offered, unscored. The rate is over what was scored; unscored is its own column. Each fail and each unscored case is listed with why.

```
pai-mind-eval --arm mind=http://127.0.0.1:7740/v1 [--arm today=URL ...]
              [--token-file FILE] [--model NAME] [--moment field|system] [--provides NEED,..]
```

It reads `os/evals/mind/*.toml` and nothing else (run it from the repository root or `os/`). An arm is a loopback OpenAI-compatible chat endpoint, the wire the voice's hand-over to the mind uses (`PAI_SECOND_AGENT_URL`) and the scripted model (`pai-model-standin`) speaks. The case goes as `messages` (thread, then the line), streamed.

- `--moment field` (default) sends the moment as a top-level `pai_moment` object. **Provisional**: it is what `pai-mind` is asked to read until Brain Mind's endpoint says otherwise.
- `--moment system` tells the moment in words in a system message, for a plain model that reads no world view. That arm is a baseline, not today's voice.

## Not yet

- **Today's voice as an arm.** It needs the voice's whole-turn harness (#11796), which plays a line through the real second-route worker. Until it lands there is no arm that is today's voice; the same runner scores it as soon as it can be asked a case. `HttpArm` is the one arm here.
- The cases hold 18 of the checklist's 56 Test rows (Is it for me, The flow of a turn, Facts, Care, Setup). hear-m2's and banana's kinds go in their own files under `os/evals/mind/`.
- A case's reply is scored by words and calls. Who judges an answer's quality beyond these checks (a model as judge, or people) is not decided here.
