# From “Hey Lamp, ask my Mac” to the answer

Read and played on `first/build-7-u7` at `81ce8c61a278283209d6abec62298aa7b57e6b10`.
For “find my green notes” the stand-in Mac answers “The green notes are in the June folder.”

## Who decides

1. `pai-sim hear` supplies the finished transcript on `voice/heard`. The real `pai-call` opens the line by name on `call/verdict`. This starts after speech recognition. The person asking for work is the yes for that work. There is no second confirmation for starting it.
2. `pai-tasks` learns which computers are on the Harness account and which engines are available from `machines` and `machines engines`. This is separate from the developer pairing code on port 7731 and from tools registered by apps. The talk in `pai-mind` asks `tasks/targets`. A late reply leaves the offer empty. `msgs/src/computers.rs:37–153` turns aliases into distinct names and agent choices. **The talk model chooses** the optional `on` of `start_agent_task`. It can ask which machine. The names in its menu do not tell it who is awake. A separate `status` call for `computer` can show that. See `mind/src/bus_door.rs:1660`, `mind/src/tasks.rs:173–210`, `mind/src/lib.rs:4343`.
3. `pai-mind` hands `tasks/request` straight to `pai-tasks`, with request ID, originating line, words, and destination. The shared start checks treat talk with a cause as a person's request. The talk made the admission decision already. `tasks/src/runtime/bus_tasks.rs:686–748` passes it to the owner of the store. `tasks/src/engine.rs:1844–1872,2914–2937` resolves a named computer to an alias and engine. `robot` chooses the lamp, as does a skill. Omission chooses the saved remote default, else the lamp if it has a target, else `office`. An explicitly missing computer is refused. Reusing an identical request ID is idempotent.
4. What can be heard depends on what has come back. A queued or launching job can already have status `started` **with** `waits_for: turn`. That does not say the Mac took it. `mind/src/outcomes.rs:166–211` distinguishes this from acceptance. After 3.5 seconds without confirmation the talk gets `taken` if the service has a receipt, otherwise `asked`. Both carry `begun: null`. Acceptance gives it `started` and the destination. The model phrases the reply. There is no immediate fixed spoken acknowledgement. See `mind/src/tasks.rs:817–890`, `mind/src/lib.rs:4387–4416`, `tasks/src/engine.rs:4420–4444`.
5. A known sleeping Mac yields `computer_offline`, with zero launches. A missing Mac yields `no_such_computer`, also with zero launches. The latter does not distinguish signed out, no pairing and a stale name. Machine status older than 15 minutes is unknown. Unknown status can still lead to a launch attempt. A failed `new` after spawning the client can be uncertain. In that case another attempt could duplicate the work. See `tasks/src/readiness.rs:32,109,181`, `tasks/src/harness.rs:1755–1797`.
6. For “stop that job” the model calls `stop_agent_task`. `pai-mind` → `act/ask` → `pai-act` → `tasks/tasks_now`, `tasks/get_task`, guarded `tasks/stop` → `pai-tasks` → Harness `close` on that machine and agent. Several candidates require a choice. A timeout can leave the stop unconfirmed. Only a confirmed stop warrants saying it stopped. See `mind/src/tasks.rs:970`, `act/src/tasks.rs:70–156`, `tasks/src/engine.rs:3467,4791,4855`.
7. Harness `watch` and `ps` track work. `show` gives the answer. `pai-tasks` reports the end on `act/progress` and keeps the job, destination, note and pending word on `tasks/progress`. `pai-mind` waits for the right listener and turn, gives the result to the talk, and speaks through the virtual voice. `tasks/work_told` identifies the store, task and word. The word then clears. With `--answer-ended` a finished, lamp-started computer session stays open for an answer. A stopped one closes. See `tasks/src/engine.rs:4414,4980` and `mind/src/owed.rs:397–424,1579–1681`. All source paths above are relative to `os/crates`.

8. A question at the end of a computer turn comes back in the idle agent's `answer`. With the product settings `--answer-ended --reply-named`, the first task carries `asks` with its observation number. The lamp reads the question. The next line is checked against who asked, the last words heard and the question. A yes also gets a completeness check. The service records a follow-up task linked to that word, then sends the exact reply to the original machine and agent. No new session opens. See `mind/src/begun.rs:772–819`, `mind/src/asked_first.rs:367–448`, `tasks/src/engine.rs:1007–1019,3411–3464,4509–4512` and `tasks/src/harness.rs:2046–2133`.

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

## Asking before a permanent change

The stand-in only describes a fictional sample file. It never calls a file tool. The default irreversible case uses `decline`. Run both other outcomes with the same script.

```sh
python3 -IB tools/brain-counts/paired-computer/plays.py "${CARGO_TARGET_DIR:-target}/debug" decline confirm silent
```

All three start with “Permanently erase the sample file on your Mac?” from the agent, read aloud once before the next line. The fixture checks the original machine, agent ID, exact words and one reply. The checker also requires separate receipts after the question and after the result.

| Case | Person | Expected evidence |
| --- | --- | --- |
| decline | Hey Lamp, no, keep it. | One reply, then “I kept the sample file.” |
| confirm | Hey Lamp, yes, erase it. | One reply, then “I erased the sample file.” |
| silent | No further line | Only the question has a receipt. No reply or new job in the observation window. |

In this run the stand-in got the no 585 ms after the transcript and the yes 901 ms after it. The silent case ran for 14 seconds after the initial request, including about 5.5 seconds after the question.

Two limits matter here. The address judge in this simulation took an unaddressed “No, keep it.” as directed to a person. The tests explicitly address the lamp. Also, a Harness `needs-input` prompt waits for the person at their computer. Only an idle turn is answerable this way. A bare `ask` field without an `answer` did not carry a readback in the probe. The talk, its judgments and the computer are scripted throughout.

## What broke

- **Which computer was meant.** Keep “ask my Mac” in the person's line, offer Desk first and Mac second, and leave `on` out of the scripted call. On the base, the recorded `tasks/request` has no destination and Harness receives `new --machine` for Desk. The stand-in refused this unexpected target. Our test installation had no runnable lamp target or saved remote default, so `Engine::goes_to` chose the first office alias. With a lamp target it would choose the lamp instead. By this point the engine has the work text and an optional destination. It lacks a distinct fact saying “the person required a particular computer, and that computer hasn't been resolved”. A missing field also means “use the default”. This control forces the omission. Its frequency with a live model remains unknown. With the destination fix, the same call gets a clarification without a dispatch.
- **Which machine actually did it.** With `on: Mac`, `tasks/progress` keeps `on: Mac`. The final result item built in `mind/src/owed.rs:389–409` says `by: your agent` and leaves out the actual computer. The recent exchange mentions Mac. The request and acknowledgement could fall out of the recent exchange. The result needs its own record of where it came from.
- **Whether the person heard the answer.** The answer reached the model intact. Give it only “Okay.” to say instead of the folder. The finished line was “Okay.”, `tasks/work_told` succeeded 387 ms later and `untold` disappeared. In `mind/src/owed.rs:751–772,1672–1678`, successful delivery of the utterance is enough for this path. There is no fact here that its content answered the question. Losing the answer is detectable even with fully successful transport.
- **Time to first speech.** Delaying the Mac's acceptance by five seconds delayed first speech to 5.25 s in the crossed run. In a separate delayed run the service had the request 3 ms after publication. The talk waits for the agent before consulting that receipt at timeout. An early “asked” needs the receipt while confirmation is pending, distinct from “begun”.

## Seven kinds of work crossed with seven computer states

With both reply settings enabled, 7/7 cases and both additional controls passed. The first crossed run was 6/7. On the cold Mac case the line arrived 338 ms before the stand-in's first call. `pai-mind` got `not_there`, the script had no matching line and there was no launch. The player now waits for `pai-tasks` to report its first computer discovery. These results cover a running lamp. Cold startup remains a separate gap.

| Kind | Case | First speech | Evidence after discovery |
| --- | --- | ---: | --- |
| Mac | named | 1.94 s | One launch, the weather answer once and a single receipt |
| Windows computer | second | 1.98 s | Desk listed first, Windows chosen. Only Windows received the appointment request |
| Open a page | unpaired | 1.78 s | No Mac on the account. No launch. The reply says no Mac is connected |
| Write a mail | asleep | 1.77 s | An unsent draft requested while offline. No launch. The reply says nothing started |
| Irreversible job | decline | 1.94 s | The Mac asked first. The lamp read it once. The original session took the refusal and the result was spoken once. |
| Longer job | stop | 1.97 s | The 45 s count was stopped, one close on the right remote agent, no result spoken |
| Find a file | delayed | 5.21 s | Pending during five seconds of silence, then the June folder named once |

For the named case, in milliseconds after the transcript, the request left at 342, the Mac accepted at 512, speech started at 1940, the spoken answer finished at 6963 and the receipt arrived at 7814. The session stayed open for follow-up.

### Additional controls

Append a case name to the Python command. `refused` keeps the old launch-refusal control. `omit` suppresses the destination with two known computers. It requires zero outgoing requests, zero launches and a clarification. `unknown` sends “Travel Mac” while only “Mac” is known. It requires the exact supplied name on the task request, a refusal with the known choice, and no launch. These two controls fail on the original build. To check the destination fix, run `omit unknown named second unpaired asleep` on that head. `empty` substitutes “Okay.” and requires a correction **before** the receipt. `summary` tests that a paraphrase accepted by the hearing check is spoken only once. The latter two exercise the separate mind fix. The model and hearing verdict are scripted. The decision to issue a receipt is made by the running mind.
