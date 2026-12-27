# From “Hey Lamp, ask my Mac” to the answer

Read and played on `first/build-7-u7` at `81ce8c61a278283209d6abec62298aa7b57e6b10`.
The job is “find my green notes”. The stand-in Mac answers “The green notes are in the June folder.”

## Who decides

1. `pai-sim hear` supplies the finished transcript on `voice/heard`. The real `pai-call` opens the line by name on `call/verdict`. This starts after speech recognition. The person asking for work is the yes for that work. There is no second confirmation for starting it.
2. `pai-tasks` learns which computers are on the Harness account and which engines are available from `machines` and `machines engines`. This is separate from the developer pairing code on port 7731 and from tools registered by apps. The talk in `pai-mind` asks `tasks/targets`. A late reply leaves the offer empty. `msgs/src/computers.rs:37–153` turns aliases into distinct names and agent choices. **The talk model chooses** the optional `on` of `start_agent_task`. It can ask which machine. The names in its menu do not tell it who is awake. A separate `status` call for `computer` can show that. See `mind/src/bus_door.rs:1660`, `mind/src/tasks.rs:173–210`, `mind/src/lib.rs:4343`.
3. `pai-mind` hands `tasks/request` straight to `pai-tasks`, with request ID, originating line, words, and destination. The shared start checks treat talk with a cause as a person's request. The talk made the admission decision already. `tasks/src/runtime/bus_tasks.rs:686–748` passes it to the owner of the store. `tasks/src/engine.rs:1844–1872,2914–2937` resolves a named computer to an alias and engine. `robot` chooses the lamp, as does a skill. Omission chooses the saved remote default, else the lamp if it has a target, else `office`. An explicitly missing computer is refused. Reusing an identical request ID is idempotent.
4. What can be heard depends on what has come back. A queued or launching job can already have status `started` **with** `waits_for: turn`. That does not say the Mac took it. `mind/src/outcomes.rs:166–211` distinguishes this from acceptance. After 3.5 seconds without confirmation the talk gets `taken` if the service has a receipt, otherwise `asked`. Both carry `begun: null`. Acceptance gives it `started` and the destination. The model phrases the reply. There is no immediate fixed spoken acknowledgement. See `mind/src/tasks.rs:817–890`, `mind/src/lib.rs:4387–4416`, `tasks/src/engine.rs:4420–4444`.
5. A known sleeping Mac yields `computer_offline`, with zero launches. A missing Mac yields `no_such_computer`, also with zero launches. The latter does not distinguish signed out, no pairing and a stale name. Machine status older than 15 minutes is unknown. Unknown status can still lead to a launch attempt. A failed `new` after spawning the client can be uncertain. In that case another attempt could duplicate the work. See `tasks/src/readiness.rs:32,109,181`, `tasks/src/harness.rs:1755–1797`.
6. For “stop that job” the model calls `stop_agent_task`. `pai-mind` → `act/ask` → `pai-act` → `tasks/tasks_now`, `tasks/get_task`, guarded `tasks/stop` → `pai-tasks` → Harness `close` on that machine and agent. Several candidates require a choice. A timeout can leave the stop unconfirmed. Only a confirmed stop warrants saying it stopped. See `mind/src/tasks.rs:970`, `act/src/tasks.rs:70–156`, `tasks/src/engine.rs:3467,4791,4855`.
7. Harness `watch` and `ps` track work. `show` gives the answer. `pai-tasks` reports the end on `act/progress` and keeps the job, destination, note and pending word on `tasks/progress`. `pai-mind` waits for the right listener and turn, gives the result to the talk, and speaks through the virtual voice. `tasks/work_told` identifies the store, task and word. The word then clears. On a normal completion the now-told session can close. See `tasks/src/engine.rs:4414,4980` and `mind/src/owed.rs:397–424,1579–1681`. All source paths above are relative to `os/crates`.

## Replay on macOS

Use a short private home path for the simulator's Unix sockets. Build the acceptance programs and the real task service together from the pinned checkout.

```sh
cd os
cargo build --locked --features pai-bus/sim-paths,pai-sim/sim-paths,pai-tasks/sim-paths \
  -p pai-sim -p pai-body -p pai-control -p pai-skills -p lamp-bridge -p pai-schedule \
  -p pai-expression -p pai-controls -p pai-world -p pai-posture -p pai-gate -p pai-light \
  -p pai-attention -p pai-mind -p pai-memory -p pai-setup -p pai-bus -p pai-update \
  -p pai-thought -p pai-act -p pai-tasks
python3 -IB tools/brain-counts/paired-computer/plays.py "${CARGO_TARGET_DIR:-target}/debug"
```

Each run uses a private temporary home, a local scripted talk model, silent virtual speech and a scripted computer. The runner starts the virtual lamp without `--tasks` because that option substitutes an always-online office machine. It puts real `pai-tasks` on the same host clock and bus as the talk. No real agent, account, microphone or files on a remote computer are used. Each run prints its folder and retains the synthetic evidence there. The programs it starts are stopped on exit.

The checker follows the admitted line to its request, machine ID, progress, action end, spoken lines and receipt. First speech is measured from the finished `voice/heard` event to `voice/saying`. It checks the completed `voice/line` against the expected answer. A completed utterance alone cannot pass. These are scripted routing and delivery checks. They do not score live model choices, acoustic quality or actual desktop effects.

## What broke

- **Which computer was meant.** Keep “ask my Mac” in the person's line, offer Desk first and Mac second, and leave `on` out of the scripted call. The recorded `tasks/request` has no destination and Harness receives `new --machine` for Desk. The stand-in refused this unexpected target. Our test installation had no runnable lamp target or saved remote default, so `Engine::goes_to` chose the first office alias. With a lamp target it would choose the lamp instead. By this point the engine has the work text and an optional destination. It lacks a distinct fact saying “the person required a particular computer, and that computer hasn't been resolved”. A missing field also means “use the default”. This control forces the omission. Its frequency with a live model remains unknown.
- **Which machine actually did it.** With `on: Mac`, `tasks/progress` keeps `on: Mac`. The final result item built in `mind/src/owed.rs:389–409` says `by: your agent` and leaves out the actual computer. The recent exchange mentions Mac. The request and acknowledgement could fall out of the recent exchange. The result needs its own record of where it came from.
- **Whether the person heard the answer.** The answer reached the model intact. Give it only “Okay.” to say instead of the folder. The finished line was “Okay.”, `tasks/work_told` succeeded 387 ms later and `untold` disappeared. In `mind/src/owed.rs:751–772,1672–1678`, successful delivery of the utterance is enough for this path. There is no fact here that its content answered the question. Losing the answer is detectable even with fully successful transport.
- **Time to first speech.** Delaying the Mac's acceptance by five seconds delayed first speech to 5.21 s. The task service already had the request about 3 ms after publication. The talk waits for the agent before consulting that receipt at timeout. An early “asked” needs the receipt while confirmation is pending, distinct from “begun”.

## First recordings, checked again with the completed assertions

| Case | First speech | What was observed |
| --- | ---: | --- |
| named | 1.96 s | One launch on Mac, the June folder named once, one receipt |
| second | 1.94 s | Desk listed first. Only Mac was addressed. The stand-in reported that the library page opened |
| unpaired | 1.81 s | No Mac on the account. No launch. The reply says no Mac is connected |
| asleep | 1.77 s | Mac present but offline. No launch. The reply says nothing started |
| refused | 1.93 s | `new` returned an error. No agent was created. The lamp reported uncertainty, with no second launch |
| stop | 1.95 s | One close on the right remote agent, stopped with no result spoken |
| delayed | 5.21 s | Pending while the Mac was silent, then one “Draft saved. Nothing sent.” |

Two extra controls should **exit 1** on this build. The first withholds `on`, the second replaces the result with “Okay.” Run them by appending `omit empty` to the Python command. A pass on the seven ordinary scripts does not cover either failure.

For the named case, in milliseconds after the transcript, the request left at 350, the Mac accepted at 544, speech started at 1961, the spoken answer finished at 8033, the receipt arrived at 8833 and the session closed at 8930.
