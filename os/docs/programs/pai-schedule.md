# `pai-schedule`: what is due

## What it owns

It keeps every timer and reminder, and says on `schedule/due` when one is due.

- **The store:** a private database on the lamp. A change is saved before anyone sees it, so a power cut loses nothing that was confirmed.
- **Time:** repeats, days, time zones, and what happens when the clock was wrong or the lamp was off.
- **What is too late:** an old timer or reminder is dropped, not said.
- **One change, once:** each change names the store, its revision and a request id, so the same ask sent twice is done once.

## What it never does

- It doesn't say a reminder aloud: `pai-skills` runs it and `pai-voice` speaks. This program makes no sound.
- It doesn't offer reminder tools to the model: `pai-actions` does, and calls this program.
- It doesn't understand "in ten minutes": `pai-mind` turns the words into a number or a time.
- It doesn't choose a good moment for the lamp's own ideas: `pai-thought` does.

<!-- facts: made by os/tools/program-pages/pages.py, not by hand -->

## What it reads

No topic.

## What it writes

| Topic | Kind | Read by |
|---|---|---|
| `schedule/due` | – | `pai-expression`, `pai-skills`, `pai-thought`, `pai-voice`, `pai-world` |

## Asks

| It answers | Asked by |
|---|---|
| `schedule/call` | `pai-actions` |

| It asks | Answered by |
|---|---|
| `schedule/call` | – |

## Its code and tests

- **Code:** `os/crates/schedule`
- **On a lamp:** `os/deploy/product/pai-schedule.service`
- **Tests:** beside the code and in `os/crates/schedule/tests`
- **Run them,** from `os/`: `cargo test --locked -p pai-schedule`
- **Scenes that check a topic it writes:** `reminder`

<!-- /facts -->

## Rules to go

None marked yet: the audit's rows for this program are not in the rules register yet.

**Look at these first** (my reading of the code, not a ruling; [design-rules.md](../design-rules.md) has the ruling):

- `TIMER_TOO_LATE_MS`, 10 min: a timer later than this is dropped, and never said.
- `REMINDER_TOO_LATE_MS`, 2 h: the same for a reminder, or one due on an earlier day.
- `MIN_EVERY_MINUTES`, 15: the shortest repeat a person may ask for.
- `NOTICE_GRACE_MS`, 2 h: a reminder said late counts as noticed after this, even if nobody answered.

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

- `os/crates/schedule/src/protocol.rs`: every request and answer. Short, and it shows the whole job.
- `os/crates/schedule/src/engine.rs`: the decisions. What is due, late or dropped, and who may see or change a reminder. Its constants are at the top.
- `os/crates/schedule/src/time.rs`: repeats, days and zones.
- `os/crates/schedule/src/runtime.rs`: the socket, the bus, and who may call.
- The long page: [schedule.md](../schedule.md).
