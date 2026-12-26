# `pai-schedule`: what is due

## What it owns

It keeps timers, reminders and scheduled skills. On `schedule/due` it names the next thing to say and the next skill to run separately.

- **The store:** a private database on the lamp. A change is saved before anyone sees it, so a power cut loses nothing that was confirmed.
- **Time:** repeats, days, time zones, and what happens when the clock was wrong or the lamp was off.
- **What is too late:** an old timer or reminder is dropped, not said.
- **A [page’s own time](../skill-format.md#a-pages-own-time)** comes from the enabled skills list. When due, `pai-tasks` starts it without a model choosing. If the lamp was off, the schedule skips that start. It keeps the name and time for `pai-mind` to tell someone when the room has company, even if the next run has already happened.
- **The tools for them:** setting, listing, moving, putting off and cancelling, with the words the model reads and what it is told after each. A change comes from `pai-act` and ends with one `robot/outcome`; the list is answered at once.
- **One change, once:** each change names the store, its revision and a request id, so the same ask sent twice is done once.

## What it never does

- It doesn't say a reminder aloud: `pai-mind` asks for it and `pai-voice` speaks. This program makes no sound.
- It doesn't understand "in ten minutes": `pai-mind` turns the words into a number or a time.
- It doesn't choose a good moment for the lamp's own ideas: `pai-thought` does.

<!-- facts: made by os/tools/program-pages/pages.py, not by hand -->

## What it reads

| Topic | Kind | Written by |
|---|---|---|
| `gate/hold` (the design's; not seen in the code) | kept | `pai-gate` |
| `skills/changed` | kept | `pai-skills` |

## What it writes

| Topic | Kind | Read by |
|---|---|---|
| `act/progress` | event | `pai-skills`, `pai-world` |
| `robot/outcome` | event | `pai-act`, `pai-cloud`, `pai-control`, `pai-mind`, `pai-seen`, `pai-setup`, `pai-skills`, `pai-thought`, `pai-world` |
| `schedule/due` | – | `pai-mind`, `pai-tasks`, `pai-voice`, `pai-world`; by the design, not seen in the code: `pai-skills` |
| `schedule/next` | – | `pai-world` |

## Asks

| It answers | Asked by |
|---|---|
| `schedule/call` | `pai-act`, `pai-cloud`, `pai-control`, `pai-mind`, `pai-skills`, `pai-tasks`, `pai-voice` |

| It asks | Answered by |
|---|---|
| `schedule/call` | – |
| `skills/brief` | `pai-skills` |

## Its code and tests

- **Code:** `os/crates/schedule`
- **On a lamp:** `os/deploy/product/pai-schedule.service`
- **Tests:** beside the code and in `os/crates/schedule/tests`
- **Run them,** from `os/`: `cargo test --locked -p pai-schedule`
- **Scenes that check a topic it writes:** `act-nod-called`, `act-sounds-stop`, `act-sounds-talk`, `act-turns`, `act-two-marks`, `answer-noise`, `company-answered`, `company-unanswered`, `first-joke`, `first-rest`, `first-two-talking`, `go-on-after-wait`, `idle-shift`, `mind-both-know`, `model-gone`, `power-gone`, `reminder`, `reminder-asked`, `seam-asked-stop`, `seam-looks-line`, `seam-offer-yes`, `seam-record`, `seam-stand-fold`, `setting-not-kept`, `settings`, `skill-look`, `skill-start-stop`, `sleeps-and-rings`, `slide-job`, `slide-sleeps`, `story-due`, `task`, `task-stop`, `thought-feeling-acts`, `thought-knock`, `thought-learned`, `thought-look-stays`, `thought-looks-alone`, `thought-nonstop`, `thought-saw`, `thought-skill-asked`, `thought-skill-twice`, `thought-tools`, `thought-welcome`, `told-to-sleep`

<!-- /facts -->

## Rules to go

The ruling is in [design-rules.md](../design-rules.md). The audit of 24 Dec 2026 read 59 fixed rules here and marked 14 to go. The ones people notice most:

| Rule | What replaces it |
|---|---|
| A timer over 10 min late is never rung (`TIMER_TOO_LATE_MS`), a reminder over 2 h late never said (`REMINDER_TOO_LATE_MS`) | The model is told how late it is, and decides |
| A reminder due on an earlier day is dropped: due 23:58, asked at 00:01, never said (`earlier_day`) | Nothing. It goes |
| What was just said can be snoozed for 2 min (`SAID_SNOOZABLE_MS`) | The model sees what was said and when, and can set any of it again |
| Nothing repeats more often than every 15 min (`MIN_EVERY_MINUTES`) | The model can question a short repeat. The engine needs only a minute |
| Flags for "late" and "waiting for an answer" (`LATE_AFTER_MS`, `SAID_LATE_MS`, `NOTICE_GRACE_MS`) | The age alone |

**Look at these too**, which came with the tools from `pai-actions` and which no audit has read:

- `SNOOZE_DEFAULT_SECONDS`, 300: how long a snooze is when the person gives no time.
- `SAME_SET_WITHIN_MS`, 2 min: the same timer asked for again this soon is taken as one timer, not two.

## Run it alone

    os/tools/program-pages/alone.sh pai-schedule

It builds the program and runs it beside `pai-sim`, the virtual lamp, with the developer kit, until Ctrl-C. It needs Rust. In another terminal, listen:

    ~/.lampsim/schedule/alone/pai-bus --root ~/.lampsim/schedule/bus tap schedule/due

In a third, ask for its status by its socket:

    printf '{"op":"status"}\n' | nc -U ~/.lampsim/schedule/schedule/call.sock

Put the `store_id` and `revision` it answers into this, and a reminder is due 10 s later:

    printf '{"op":"set","guard":{"store_id":"STORE_ID","revision":REVISION,"request_id":"hand-1"},"text":"Drink water.","when":{"kind":"after","seconds":10}}\n' | nc -U ~/.lampsim/schedule/schedule/call.sock

The best acceptance scene is a reminder, from due to said:

    python3 os/tools/brain-v3-acceptance/run-scene.py reminder

## Start reading here

- `os/crates/schedule/src/tools.rs`: the tools, and what the model is told after each. `door.rs` is how another part asks for one.
- `os/crates/schedule/src/protocol.rs`: every request and answer. Short, and it shows the whole job.
- `os/crates/schedule/src/engine.rs`: the decisions. What is due, late or dropped, and who may see or change a reminder. Its constants are at the top.
- `os/crates/schedule/src/time.rs`: repeats, days and zones.
- `os/crates/schedule/src/runtime.rs`: the socket, the bus, and who may call.
- The long page: [schedule.md](../schedule.md).
