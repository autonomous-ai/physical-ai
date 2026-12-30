# `pai-schedule`: keeps track of what is due and announces it

## What it owns

It keeps timers, reminders and scheduled skills. On `schedule/due` it names the next thing to say, the next skill to run and every due job the lamp is to do itself.

- **The store:** a private database on the lamp. A change is saved before anyone sees it, so a power cut loses nothing that was confirmed.
- **Time:** repeats, days, time zones, and what happens when the clock was wrong or the lamp was off.
- **What is late:** however late a timer or reminder is, it stays due until it has been said ([0.352](../contract/0.352.md)), also when the lamp was off as it fell due. `pai-mind` tells the model how long ago that was. One that repeats is said once, for the newest time it missed, and goes on with the next.
- **A [page’s own time](../skill-format.md#a-pages-own-time)** comes from the enabled skills list. When due, `pai-tasks` starts it without a model choosing. If the lamp was off, the schedule skips that start. It keeps the name and time for `pai-mind` to tell someone when the room has company, even if the next run has already happened.
- **The tools for them:** setting, listing, moving, putting off and cancelling, with the words the model reads and what it is told after each. A change comes from `pai-act` and ends with one end on `act/progress`; the list is answered at once.
- **One change, once:** each change names the store, its revision and a request id, so the same ask sent twice is done once.

## What it never does

- It doesn't say a reminder aloud: `pai-mind` asks for it and `pai-speak` speaks. This program makes no sound.
- It doesn't understand "in ten minutes": `pai-mind` turns the words into a number or a time.
- It doesn't choose a good moment for the lamp's own ideas: `pai-thought` does.

<!-- facts: made by os/tools/program-pages/pages.py, not by hand -->

## What it reads

| Topic | Kind | Written by |
|---|---|---|
| `skills/changed` | kept | `pai-skills` |

## What it writes

| Topic | Kind | Read by |
|---|---|---|
| `act/holds/schedule` | – | `pai-act` |
| `act/progress` | event | `pai-act`, `pai-bridge`, `pai-cloud`, `pai-control`, `pai-mind`, `pai-skills`, `pai-tasks`, `pai-thought`, `pai-world` |
| `diagnostics` | – | `pai-health`, `pai-selftest` |
| `schedule/due` | – | `pai-act`, `pai-mind`, `pai-skills`, `pai-tasks`, `pai-world` |
| `schedule/next` | – | `pai-world` |

## Services and actions

| It answers | Asked by |
|---|---|
| `schedule/call` | `pai-act`, `pai-cloud`, `pai-control`, `pai-mind`, `pai-schedule`, `pai-skills`, `pai-tasks` |

| It asks | Answered by |
|---|---|
| `act/ask` | `pai-act` |
| `schedule/call` | `pai-schedule` |
| `skills/brief` | `pai-skills` |

## Its code and tests

- Start in [`os/crates/schedule/src/main.rs`](../../../os/crates/schedule/src/main.rs).
- **On a lamp:** `os/deploy/product/pai-schedule.service`
- **Tests:** beside the code and in `os/crates/schedule/tests`
- From `os/` run `cargo test --locked -p pai-schedule --lib`.
<<<<<<< 026086191264640b1637fcd89d5a27cf31ce0e60
- **Scenes that check a topic it writes:** `act-two-marks`, `door-phone`, `door-said`, `due-no-model`, `held-at-the-last`, `light-at-its-lowest`, `power-gone`, `reminder`, `reminder-asked`, `rings-on-the-phone`, `skill-light-out`, `sleeps-and-rings`, `story-due`, `story-talked-into`, `task-long-talk`, `thought-acts-first`, `thought-gave-way`, `thought-no-room`, `thought-pale`, `yours-later`
=======
- **Scenes that check a topic it writes:** `act-two-marks`, `asked-at-a-pause`, `due-no-model`, `held-at-the-last`, `light-at-its-lowest`, `need-as-it-rings`, `power-gone`, `reminder`, `reminder-asked`, `rings-on-the-phone`, `skill-light-out`, `sleeps-and-rings`, `story-due`, `story-talked-into`, `task-long-talk`, `thought-acts-first`, `thought-gave-way`, `thought-no-room`, `thought-pale`, `yours-later`
>>>>>>> 9ef9003c08738f5086754c81b8923a2b701be7bd

<!-- /facts -->

## Rules to go

The ruling is in [design-rules.md](../design-rules.md). The audit of 24 Dec 2026 read 59 fixed rules here and marked 14 to go. The ones people notice most:

| Rule | What replaces it |
|---|---|
| What was just said can be snoozed for 10 min (`SAID_SNOOZABLE_MS`) | The model sees what was said and when, and can set any of it again |
| Flags for "late" and "waiting for an answer" (`LATE_AFTER_MS`, `SAID_LATE_MS`, `NOTICE_GRACE_MS`) | The age alone |

**Look at these too**, which came with the tools from `pai-actions` and which no audit has read:

- `SNOOZE_DEFAULT_SECONDS`, 300: how long a snooze is when the person gives no time.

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
- `os/crates/schedule/src/engine.rs`: the decisions. What is due and how late, and who may see or change a reminder. Its constants are at the top.
- `os/crates/schedule/src/time.rs`: repeats, days and zones.
- `os/crates/schedule/src/runtime.rs`: the socket, the bus, and who may call.
- The long page: [schedule.md](../schedule.md).
