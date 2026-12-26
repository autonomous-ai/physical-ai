# The agent's whole text as it is sent

By Mirror replay, 27 Dec, 04:45, on `first/build-7-u4`.

Read at `b9e752f06ef0788eb937664f0a199bfe480c1cce`. This is a reconstruction from the code. I did not run the models or change anything. File references below are relative to `os/crates/<program>/src/` unless otherwise indicated.

**The largest loss happens at the handover.** The talk and the thinking each know a great deal about why the work should be done. The agent receives the work description, and for a skill its instructions. Almost everything about the occasion disappears.

### What actually reaches the agent

There are three layers of text.

| Layer | What it contains | Where |
|---|---|---|
| Working instructions | For Hermes and OpenClaw, an `AGENTS.md` explains the lamp, available skills, permission checks, web searches where enabled, and how to write the final answer. It appends the installed `ROBOT.md`, another 356 words. Other engines have their own guidance. | `tasks/runtime.rs:4577–4608`, `tasks/hermes_config.rs:1248–1337`, `tasks/openclaw_config.rs:724–731` |
| Session opening | The kept OpenClaw session is told to treat each task as new unless explicitly connected, use the language of each task, and initially answer only `ready`. Hermes direct creates a separate session identifier for each new run. | `tasks/one_session.rs:174,927–929,3241`, `agent-gateway/hermes.rs:607–633` |
| Individual request | A task identifier, a language instruction, then the work description. A page skill inserts its entire `SKILL.md` and folder before that description. | `tasks/one_session.rs:532–546`, `tasks/direct.rs:1703–1715,2729–2736`, `tasks/skill_page.rs:56–64` |

For the ordinary local direct route, the following is the complete individual request format. The gateway sends that message as `input` to Hermes or `message` to OpenClaw. The engines may additionally supply their own instructions and history.

**A. A person asks for the books on bees**

Assuming the talk chooses `start_agent_task` and preserves the supplied words exactly, the agent receives this.

```text
New task lamp-<32 hexadecimal characters>:
Reply in the language of the words below, whatever language earlier tasks used. Never mention this rule or which language you reply in, unless the task itself asks about language or a translation.
Look up three good books on bees and tell me the shortest
```

The talk is instructed to give the whole task in the person's words. The code takes the model's `task` argument. It does not copy the original speech or check that the two agree.

`mind/tasks.rs:303–320`; `mind/lib.rs:4008–4016,4057–4058`; `tasks/engine.rs:1237–1239,2911–2919,3340–3346`; `agent-gateway/hermes.rs:624–630`; `agent-gateway/openclaw.rs:824–831`.

**B. The thinking chooses a skill**

For an enabled page skill that fits the moment, the complete request is as follows. Brackets containing variable names here stand for actual runtime values.

```text
New task lamp-<32 hexadecimal characters>:
Reply in the language of the words below, whatever language earlier tasks used. Never mention this rule or which language you reply in, unless the task itself asks about language or a translation.
[IMPORTANT: The user has invoked the "<skill>" skill, indicating they want you to follow its instructions. The full skill content is loaded below.]

<entire SKILL.md, including its front matter>

[Skill directory: <absolute folder>]

The user has provided the following instruction alongside the skill invocation: <skill description>
```

The person supplied neither of those asserted instructions. The description comes from the skill list. The thinking's reason for choosing it is absent.

The thinking also has a separate named-task route that supplies `action.what` instead. A non-page skill chosen by the picker goes through `pai-act`, with its reason and optional step, and does not receive this agent request.

`skills/main.rs:3131–3168`; `thought/fits.rs:40–58`; `thought/stream.rs:1062–1101,2991–3019,3874–3889`; `tasks/runtime.rs:1453–1467`; `skills/opened.rs:102–128`.

**C. A skill runs at its set time**

The same page wrapper and language instruction are sent. Only the final instruction changes.

| How it was scheduled | Final text after the wrapper | Evidence |
|---|---|---|
| Somebody asked the lamp to do it later | The `task` argument originally supplied by the talk, preserved when scheduled. | `mind/tasks.rs:511–545`, `schedule/engine.rs:169–177`, `tasks/runtime/scheduled.rs:110–146` |
| The installed page has its own schedule | `Run the scheduled skill <skill>.` | `schedule/engine/installed.rs:14–20` |
| An installed code skill has its own schedule | It goes to `pai-act` as a scheduled skill. No page-agent request is made on this path. | `schedule/engine.rs:1549–1554`, `tasks/runtime/scheduled.rs:148–154,196–205` |

### What comes back

| Stage | What the talk gets |
|---|---|
| Immediately | `asked`, `taken`, `started`, refusal, or waiting for another answer. The talk has distinct wording for these states. `mind/lib.rs:4059–4092`, `mind/tasks.rs:23–47`. |
| When the agent finishes | Its last answer, its state, whether truncated, and a count of tools. The direct adapter keeps up to 16,384 bytes of answer. `tasks/direct.rs:3737–3763`, `tasks/engine.rs:26–28`. |
| On the ordinary next question | `tasks/progress` carries the goal and result, each shortened to 300 characters. The world keeps them. The talk sees a numbered list with age, ownership, status and permitted words. `tasks/engine.rs:4405–4435,4464–4469`, `msgs/tasks.rs:338,420–437`, `world/view.rs:1297–1319`, `mind/begun.rs:844–872`. |
| When the result is owed aloud | The talk gets `stands`, `by`, `asked`, `text` and sometimes `why`. For a long answer it tries to fetch the whole saved result. It is asked for one or two short natural sentences and to offer the rest. `mind/owed.rs:71–75,389–409,1100–1103,1494–1529`. |
| When somebody asks for the rest | `read_work(number)` checks ownership and returns the saved goal, result and, if known, `its_end_is_missing`. `mind/work.rs:32–55,71–122`, `tasks/engine.rs:4317–4332`. |

### Findings, most important first

| # | What is missing, contradictory or repeated | Evidence | Smallest change | What could get worse |
|---|---|---|---|---|
| 1 | **An autonomous skill is presented as a person's explicit request.** Both “The user has invoked” and “The user has provided” are invented for the picker. The agent's own standing instructions permit a skill only when the person's task asks for it. | `thought/stream.rs:1089–1101`; `tasks/skill_page.rs:56–64`; `tasks/hermes_config.rs:1282–1287` | Carry the actual origin through launch. Say who chose it and under what standing authority. | Existing skills may have relied on the invented assertion to proceed. |
| 2 | **The thinking can start work whose answer nobody is assigned to say.** Its picker sends no cause. The engine consequently removes `untold`. The thinking checks whether it began. The ordinary announcement path requires `untold`. A skill returning its useful result solely as text can finish silently. | `thought/stream.rs:1096–1100,2169–2195`; `tasks/engine.rs:4379–4390`; `mind/owed.rs:1480–1485` | Give each invocation an explicit destination for its result, including silent completion. | Announcing every autonomous result would make the lamp intrusive. |
| 3 | **“Keep this between us” does not accompany delegated work.** The talk has a secret flag. The request has no corresponding restriction. The words may contain the private matter without carrying its handling requirements. | `mind/acts.rs:755–757`; `mind/remembered.rs:187–203`; `mind/lib.rs:3480–3481`; `msgs/tasks.rs:540–562` | Carry a confidentiality restriction and enforce it at delegation and delivery. Keep the underlying secret out of unrelated requests. | Some work may have to wait for a private recipient or an appropriate engine. |
| 4 | **The agent can receive a paraphrase that loses the decisive condition.** The books request depends on comparing the three and identifying the shortest. The original spoken line is never independently supplied. | `mind/tasks.rs:307–318,793–806`; `mind/lib.rs:4008–4016`; `tasks/engine.rs:2911–2919` | Preserve the relevant original request alongside the resolved task when they differ. | Longer requests and a need to distinguish quoted speech from instructions. |
| 5 | **An answer to a previous offer loses the offer.** The talk sees recent exchanges. The agent receives no previous question or accepted proposal unless the talk rewrites it into the task. Its kept-session opening explicitly treats work as new. | `mind/begun.rs:888–907`; `mind/lately.rs:350–371`; `tasks/one_session.rs:174,545–546` | Include the one exchange that established or changed the work, with speaker and direction. | A mistaken link could revive an earlier request that was abandoned. |
| 6 | **Standing wishes disappear at the point where the work is done.** Both minds have active wishes and their conditions. The agent receives none automatically. A preference such as “only books available in large print” can disappear from the research. | `mind/remembered.rs:74–104,132–137`; `thought/day.rs:120–128`; `thought/stream.rs:2735–2743`; `tasks/engine.rs:3340–3346` | Include only applicable, permitted instructions with their scope and expiry. | Irrelevant or stale wishes could distort the result. |
| 7 | **The voice says one language, the agent is instructed to use another.** The robot file says “Always speak English, whatever language you hear.” Every handover says “Reply in the language of the words below.” A page may be English while its requester speaks another language. | `os/deploy/robots/lamp/ROBOT.md:1`; `tasks/hermes_config.rs:1331–1337`; `tasks/one_session.rs:540–546`; `mind/moment.rs:349–359,1115–1127` | Resolve the intended output language once and pass it explicitly to both writers. | Translation requests must keep their distinct source and target languages. |
| 8 | **The agent loses why this skill fits now.** The picker knows the person just hung up, their hands are free, and the last suggestion was declined. It produces a reason. The page gets only its general description. | `os/deploy/robots/lamp/thought/fits.md:4–12`; `thought/stream.rs:2857–2908,2991–3006,1089–1101` | Carry a short factual reason and the time of the observation. Recheck whether it still holds before a visible act. | A stale observation could make a well-timed intervention worse. |
| 9 | **Who asked is known but absent from the text.** The service retains a person identifier and cause. The agent receives an opaque task label. It cannot reliably distinguish “my calendar” from another person's or know whose earlier work to continue. | `mind/lib.rs:3833–3841,3860–3862`; `tasks/runtime/bus_tasks.rs:722–730`; `tasks/engine.rs:520–527,1237–1239,3340–3346` | Pass an authorized requester scope and whether identity is known. Resolve personal resources within that scope. | Giving the agent real identities unnecessarily would expose more personal information. |
| 10 | **A scheduled skill loses its occasion.** The scheduler knows the occurrence, delivery and schedule. The agent sees a generic imperative or the old request. Neither the due time nor the local date and time is added. “Tomorrow” may now mean a different day. | `mind/tasks.rs:535–544`; `schedule/engine.rs:1549–1554`; `schedule/engine/installed.rs:14–20`; `tasks/runtime/scheduled.rs:110–146` | Supply the requested date, intended occurrence, current local time and zone. Resolve relative dates against the original request. | Some recurring instructions intentionally refer to the day of execution. |
| 11 | **A skill result is described as a physical deed even if the agent only looked something up.** The talk gets “you yourself, with your own body and light” solely from the presence of a skill name. The start reply also claims the body and light are occupied. | `mind/owed.rs:379–401`; `mind/lib.rs:4074–4078`; `mind/tasks.rs:42–47`; `tasks/runtime.rs:1461–1466` | Report the executor and the observed effects separately. Claim movement or light only when recorded. | Without effect reporting, the talk will sometimes have less to say. |
| 12 | **The agent is promised a complete reading that the program cannot guarantee.** Guidance says the lamp reads all of the final answer. The direct adapter cuts at 16,384 bytes. The public progress text cuts again at 300 characters. A failed full read falls back to that beginning. | `tasks/hermes_config.rs:1293–1306`; `tasks/direct.rs:3737–3763`; `msgs/tasks.rs:420–437`; `mind/owed.rs:1515–1528` | State the actual retained limit. Require the conclusion first and preserve a separate complete result when needed. | A strict answer budget can lose useful research detail. |
| 13 | **The agent lacks the spoken summary contract.** Guidance asks for all requested details, permits one item per line, and promises the lamp will select what matters. The talk has only one or two sentences. For the books, the shortest title could be buried after three descriptions. | `tasks/hermes_config.rs:1295–1306`; `mind/owed.rs:71–75`; `mind/work.rs:35–37` | Ask for a first sentence answering the decisive question, followed by supporting details. | Some open-ended work has no single useful conclusion. |
| 14 | **The agent has two identities in its own guidance.** It is “Hermes” working on the lamp's behalf, then “You are Lamp” in a live conversation with a camera and body. The latter also gives a 5–15 word factual-answer convention. | `tasks/hermes_config.rs:1264–1268,1293–1306,1331–1337`; `os/deploy/robots/lamp/ROBOT.md:1` | Give the agent a capability description and its actual role. Leave conversational character and delivery style to the talk. | Removing the robot text wholesale would also remove useful capability limitations. |
| 15 | **Nothing says who is present when work begins.** The thinking sees the room, activity and conversation. The agent gets neither audience nor interruption constraints. The talk checks audience later, after the agent may already have made a visible change. | `thought/stream.rs:2729–2748`; `tasks/skill_page.rs:56–64`; `mind/owed.rs:526–559,981–1002` | Pass only relevant constraints such as shared room, active call, or no visible interruption. Recheck before acting. | Room information grows stale and can expose bystanders. |
| 16 | **No reliable account of work already running or just finished reaches the agent.** The talk checks for another job. The thinking sees running skills and recent starts. The engine rejects an identical autonomous request only while it is running. The handover supplies none of these relationships. | `mind/lib.rs:4049–4056`; `thought/fits.rs:80–100`; `thought/stream.rs:2220–2253`; `tasks/engine.rs:2920–2926,4527–4533` | Attach a relevant previous task number, outcome and whether this is a continuation, retry or fresh request. | A wrong association can suppress a genuine repeat. |
| 17 | **The language instruction is repeated, while the task's relationship to previous work is missing.** The kept opening and every individual handover both insist on the reply language and silence about that rule. | `tasks/one_session.rs:174,540–546,3907,3987` | Keep one language field on each task. Use the opening for stable session rules. | Engines that start without that opening still need the individual instruction. |
| 18 | **The skill description is repeated as somebody's instruction.** The page contains its own name and description. The picker copies that description into `words`, and the wrapper presents it again after the complete page. | `skills/lib.rs:4061–4074`; `skills/main.rs:3134–3159`; `thought/stream.rs:1096`; `tasks/skill_page.rs:58–63` | For a picker invocation, replace the second description with the actual occasion and intended result. | Very long pages may benefit from a short restatement of their purpose. |
| 19 | **The size check measures a different text from the one handed over.** The engine validates the original work against 3,000 bytes. The skill page and language header are added later. The kept Harness reply checks 3,000 bytes again. A valid short task with a long page can fail on that route. | `tasks/engine.rs:26,3356–3360`; `tasks/runtime.rs:1461–1465`; `tasks/one_session.rs:3907,3987`; `tasks/harness.rs:2326–2335` | Validate the assembled request against the selected transport before accepting the job. Report which part exceeded its limit. | Previously accepted skills may need shorter pages or a transport with a larger allowance. |
| 20 | **The same name “skill” hides two different final-answer agreements.** A scripted skill's agent task can be told its last answer is spoken word for word, with a dash suppressing speech. A page skill goes through the ordinary spoken-work route and gets summarized. Applying the first agreement to the second loses the result. | `tasks/skill_task.rs:992–994`; `tasks/runtime.rs:1458–1466`; `tasks/direct.rs:2729–2736`; `mind/owed.rs:71–75,1100–1103` | Make the delivery agreement explicit for every invocation, including verbatim, summarized, already spoken and silent. | Existing scripts using the dash convention need compatibility until they adopt the explicit agreement. |
