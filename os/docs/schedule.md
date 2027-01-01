# Schedule for timers, reminders and skills

> **"The voice" on this page is the old `pai-voice`, which is gone since 30 December 2026, and `pai-actions` went before it.** `pai-mind` reads
> `schedule/due` and words what is said, `pai-speak` says it. For how it is today begin with [the short page](programs/pai-schedule.md); how the old voice asked for it is in
> [schedule-software-v2.md](schedule-software-v2.md).

## Calling Schedule

When enabled, Schedule answers both `call.sock` and the private bus service
`schedule/call` (`pai_msgs/ScheduleCall`), with the same JSON for timers and reminders. Scheduled skills use the private service only. The reply body keeps
the socket's exact answer, including refusals and uncertain outcomes. Both
paths share one store queue, the same guards and the same size bounds.
Off Linux (the simulator on a developer's machine) the bus service also
takes the developer's own processes, as `pai-mind`'s `mind/hear` does, since
no kernel names a caller there: `pai-sim scene`'s `remind` sets its reminder
that way. On a lamp it takes the units named in the next section only.
On a bus retry keep the same `call_id` and the original guarded request.
A queued change must start before both the call and store deadlines.
Only the receipt on `schedule/call/done` is public. Every asker takes answers
only from `pai-schedule.service` (#10152), and no part dials the socket.

## Running a skill at a time someone asks for

“Read my calendar every weekday at half past eight” and “remind me to read my calendar” ask for different things.
For the first, the talker sends `set_skill` on the private `schedule/call` service.
It names an installed skill, the work in the person's words, the line that asked, the person if known and a time.
For the second, the lamp says a reminder. A reminder's text never authorizes work.

Use `start_skill.when` only for the time the work should begin. “Find a train for nine tomorrow”
starts the search now. “At eight tomorrow, find a train for nine” starts the search at eight.
In both cases the departure time stays in the task.

`schedule/due` carries separate notices for speech and work. A skill can start while the lamp waits for a chance to say a reminder.
Only `pai-tasks` can ask for `get_skill` with the store, id and delivery. It gets the instruction only while that occurrence is pending.
The private reply includes `work.because`, a sentence saying whether a person
or the skill scheduled this run. When the clock is trusted it gives the due
occurrence's weekday, date, time and zone, even if work begins late. It
contains no name or copy of the instruction. Older replies omit it.
It sends `ack_skill` after saving the task. If the answer is lost, the same occurrence keeps its task id on retry.
The normal task result goes to the talker. No part says the instruction as a reminder.

When the start is refused, `pai-tasks` sends the reason code in `skill_blocked` and tries the next pending skill.
The talker reads `skill_news` for the person present and sends `skill_told` once they hear it.
The refusal and its receipt belong to that occurrence. Both survive a restart. Neither completes the work.
Once the agent can take the job, the usual acknowledgement advances the schedule and clears that news.

Before the work is due, `schedule/next` gives the talker its name, time, repeat flag and id so the person can ask about it or cancel it.
The full instruction stays in the private store.

A weekday repeat uses Monday through Friday in the time zone where it was set.
A repeat set in conversation that fell due while the lamp was off comes up once on return and advances to the next future time after acknowledgement.
The list shows the skill by name. Cancellation removes a future run and forgetting the person removes their schedules.
The store is written as schema 1 or 2, whatever it holds. An older build that a lamp goes back to doesn't know a skill's
or a page's time, nor a repeat from Monday to Friday or on a list of days. It keeps each of those as it is, unsounded,
and sounds the ordinary timers and reminders; with the next update the kept ones are there again
(`the_build_before_sounds_the_ordinary_alarms_and_keeps_the_new_kinds`).

### A time that belongs to a skill

The [skill’s own time](skill-format.md#a-pages-own-time) comes from the enabled list.
`pai-schedule` listens to `skills/changed` and reads `skills/brief` on a separate thread.
Only a complete answer can remove a time. A saved skill waits for confirmation on restart.
A reload that keeps the same name and time keeps the same occurrence and delivery id.
If the store fills up, existing reminders keep their places. Health warns, and both the diagnostic and
`status` give the number of enabled skill times that did not fit in `unscheduled_skills`.
Read `{"op":"unscheduled_skills"}` with `schedule/call` or its local socket for the names. The bridge routes it like `list_set`.
The reply lists up to eight names in `skills`. If it has a `next_after`, send that value as `after` to get the next page.
When `confirmed` is false, the current list or clock is unavailable. An empty reply then tells you nothing about capacity.
When space opens up, the scheduler reads the enabled times again and sets the next future run for each page that now fits.

A different time replaces the old one. Disabling or removing the skill withdraws its own time.
A time the person set separately stays theirs to cancel. The task owner opens the page at launch,
so the skill owner still checks whether the skill is on and permitted.

Only `pai-tasks` collects the delivery. An agent page goes into the task store. For a skill with
steps, the private `get_skill` reply includes `work.at_its_time: true`. The task owner asks
`act/ask` for that skill with `args.at_its_time: true` and acknowledges it when the action
owner accepts the turn. A refusal leaves it due. The task owner remembers accepted
deliveries in memory while it retries lost receipts. A restart between acceptance and
receipt can repeat a local step.

When the lamp was off at a skill’s own time, the scheduler advances to the next future occurrence.
It keeps the latest missed delivery for that skill. The talker reads its name and time privately,
waits until somebody is there and says what was missed. Acknowledging that news leaves later runs alone.
A start that had already been offered before shutdown keeps its existing delivery for recovery.

Builds of 24 to 26 December wrote schema 3, 4 and 5 for these. They are still read, and written back as 1 or 2.

### What the lamp does itself at a time

"At seven, look up what's on at eight" is the lamp's own job then, and not something to be read out
([0.382](contract/0.382.md)). Only `pai-mind` can keep one (`set_yours` on `schedule/call`: `text`, `when`, `person`).
`schedule/due` offers all that are due as `yours`, beside `oldest`, and they aren't in `pending`: what is only to be
said never waits for it. `get` then has `person`, `asked_ago_ms`, `due_ago_ms` and `missed` (it fell due while this part was off) too, and its item `you_do_it`. The talk acknowledges
it (`ack`) once it is done and told. It is listed, cancelled, snoozed, forgotten and too late as a reminder is.
`move_reminder` doesn't move one, as only the talk can set it: it is told to set it anew and cancel the old one.
It needs no newer schema: an older build can't read the item, keeps it and never says it, and rings all others.

## Who asks, and how

`pai-schedule` does the timer and reminder tools itself (`schedule/src/tools.rs`; contract 0.173).
Until 25 December 2026 `pai-actions` did.

| Asked | Way | Answered |
|---|---|---|
| A change: `set_timer`, `set_reminder`, `repeat_reminder`, `cancel_reminder`, `snooze_reminder`, `move_reminder`, `change_timer`, `skip_reminder` | `act/ask`; `pai-act` asks `schedule/call` | the tool's own result, and one end on `act/progress` from `pai-schedule` (`who: "schedule"`) |
| A developer's program's own line of a change (`set`, `cancel`, `snooze`, …), through `pai-bridge` | `act/ask` as `schedule_change`, the line whole | the same, with the schedule's own reply |
| A developer's program, through `pai-bridge`: a change | `act/ask`, as an app asks, for nobody by name | the same |
| A developer's program, written for the kit's `schedule/call`: any line but a read | `act/ask`, `call` `schedule_change`, the line whole in `args`; `pai-bridge` puts it there | the reply the line has on `schedule/call`, whole as the act's `result`, and one end on `act/progress` named `schedule_change` |
| The list: `list_reminders` | `schedule/call` | in the same turn; it is no act, so it has no outcome |
| A person's whole forget: `{"op":"schedule_forget","person":"p-…"}` | `schedule/call` | how many went, and one outcome |

- A successful named change ends with `did`. The private result and the end on `act/progress`
  report the same `effect`. A confirmed change gives `changed`. A duplicate timer gives
  `already`. A request with no single match or no occurrence to change gives `nothing`.
  A replacement that might leave the old timer or reminder running too gives `partly`.
  Its private result includes `old_kept: true`.
- A refusal ends with `dropped` and a code such as `not_found`, `conflict`, `bad_day` or `bad_arguments`.
  An unavailable service or an uncertain result ends with `failed`. Neither carries an effect.
- Only the private result has `thing`, `was` and `now` in words. For example, the tea timer
  might go from “5 min, 4 min left” to “8 min, 8 min left”. A replacement names the old id
  in `was` and the current one in `thing`. A new timer starts from “none” and a cancelled one
  ends with “cancelled”. Each side includes the set and due times when the clock is known.
  Read the list again for any detail omitted to fit the result limit.
- A list keeps its returned order and gives a timer's duration in `seconds`. When a timer
  changes, the replacement keeps `first_set_unix_ms` in the store, on the lamp's existing
  `schedule/next` item and in the list. Its own `set_unix_ms` dates the change. The human
  `set_day` and `set_clock` still describe the first setting. The optional time is absent
  for older items and when the change happened without a trusted clock.

- **On `schedule/call`** a tool is `{"op":"call","name","args"}`, with `caller`, `id` and `cause` beside
  it if known. The Software V3 callers on the lamp are `pai-act`, `pai-mind`, `pai-tasks`,
  `pai-cloud`, `pai-skills` and `pai-control`, all as `pai`. The root caller
  `pai-voice` belongs to Software V2.
- **An agent's work** (contract 0.207) asks through its door, `pai-control`: a change by `act/ask`, the list here. Its
  claim names it (`claim.source`, `agent:7`). What it sets keeps that in the id of its ask (`agent:7.` and the rest),
  which the store already keeps with each item, so an older build reads the same store. It changes only those: any other
  is `not_yours`, also one the person it works for set. In the list its own have `yours: true`.
- **The voice, the app and a skill's step** ask through `pai_schedule::door`, which picks the way. It
  asks once: when no answer comes, the change may have been made, and it says so.
- **`schedule_change`** is for such programs alone: `pai-act` takes it from `pai-bridge` and nobody else, it is
  never a model's, and it comes without a `caller`
  beside it, as the line inside says whose it is. It takes up to 8192 bytes, as a line here does. A read inside it
  (`status`, `list`, `list_set`, `get`, `unscheduled_skills`, `list_reminders`) is refused with `bad_request`.
- **`caller`** (`pai_msgs::ScheduleCaller`, `{"asker":{"person","owner"},"setter","everyone"}`).
  The app and the voice in a private room set `everyone` to see and change every
  item. A new timer or reminder keeps its `setter` even in a private room.
  With private mode off, a voice request can list and change only the
  asker's items and the room's. An item with no setter belongs to the room.
  A request without a caller sees and changes only the room's items
  ([0.189](contract/0.189.md)).
- **Who set it.** When the setter is known, `list_reminders` gives `set_by` in words relative
  to the person asking. The private room still shares everything. The talker's private `schedule/call`
  reads (`get` on a pending item and `list` with `pending_only`) carry the setter's `person` as
  `schedule/next` already does. The talker uses it locally to describe the people at the lamp.
  The id also scopes `schedule/due` on the lamp. It stays out of model prompts, tool results,
  ordinary socket replies, skills and SDK clients.
- **How long it takes:** setting a timer took 20 ms asked of `pai-schedule` itself and 22 ms through
  `pai-act`, nearly all of it the store's write to disk; the list took 1.7 ms (medians of 100 each;
  the worst 43, 47 and 4 ms). That was an unoptimised build on a busy Mac; a lamp's disk is not in it.
- **A hold on sound** holds the lamp's own timer in `pai-act`, never a person's. A skill's step was
  weighed with its run.

## Evaluation request observation

`cargo build -p pai-schedule --example recovery_timer` builds a separate
Linux-only evaluation tool. Product units do not install or invoke it.
Its observation mode's four arguments are the stored intent's store ID, expected revision,
request key and duration in seconds. IDs and keys are 32 lowercase hex
characters; numbers are canonical unsigned decimal. The caller must read
these from its own durable intent, recorded before the sole guarded Set.

The tool uses the existing bounded client on the fixed Schedule socket. It
sends only Status and unfiltered ListSet requests. It checks one store and
revision across every page and the final status, strictly advancing item
IDs, a complete cursor sequence and an item count matching both statuses.
It examines at most 128 items in at most 128 pages of up to eight items;
the reply byte cap can make a page smaller. All socket calls share five
seconds, with at most one second per call. The caller must apply an outer
eight-second process bound as well; filesystem or process stalls are not
an observed absence. No retry or mutation request is sent by observation mode.
Schedule retains its normal read-side clock maintenance and offered-item
bookkeeping; any resulting revision change makes this observation incomplete.

The JSON output has numeric fields only: `version`, `state`, `code`,
`revision`, `id`, `delivery` and `due_unix_ms`. Exit 0 means an observation:

- State 1: exactly one active item has the saved key. It is a room-owned,
  unsnoozed, non-repeating timer on delivery 1, with its original due time
  equal to creation time plus the recorded duration. The item identity and
  snapshot revision are returned. This is a candidate for a later check,
  not permission to cancel without another guarded read.
- State 2: the complete snapshot has no active item with that key and its
  revision exceeds the saved Set guard. The original guarded Set cannot
  newly commit at that obsolete revision. Exact replay of a previously
  completed request returns its existing receipt rather than creating one.

State 0 and exit 3 mean incomplete: code 1 input, 2 transport, 3 snapshot,
4 candidate metadata, 5 equal-revision uncertainty, or 6 non-Linux host.
Any other exit or missing output is also incomplete. A repeated key, later
delivery, changed duration, person-owned item, missing readback metadata or
inconsistent snapshot yields no candidate. A revision equal to the saved
guard never establishes absence, even if the current list is empty.

Before consuming either successful state, the future worker must hold the
recovery lock and establish that the single creator ended or is fenced by
the closed generation. It must never resend Set during recovery. Before
cancelling a candidate it must re-read the same store, request key, ID,
delivery and due time, and use that read's revision guard. A concurrent
change keeps recovery incomplete. Observation alone does not provide saved
intent, generation closure or cancellation. The separate creation mode below
records intent, and restoration mode reconciles it. Kit integration remains
unimplemented.
Existing kit/runner pins are unchanged. No device timing or full recovery
claim follows from this component.

Host tests use the real Schedule engine and private SQLite stores for
normal matching, later mutation receipts, paging through all 128 items,
natural acknowledgement, snooze, room/person ownership, duplicate keys and
the revision boundary. Altered replies exercise missing fields, cursor
errors and changed snapshots. Every request made by the observer is checked
to be one of its two read operations; synthetic labels never enter output.

## Evaluation fixture preparation

`recovery_timer prepare-shared GENERATION` prepares a fresh generation before
any creation job is dispatched. This Linux/root-only mode inherits the held
recovery lock on standard input, using the same identity and close-on-exec
checks as `restore-shared`. The caller keeps its descriptor through staging.
It creates `/var/lib/ee9784-ab/receipts` exclusively beneath the existing
root-owned stage parent, syncs the parent, commits an empty schema-2 ledger,
and writes/syncs the exact mode-0600 generation file last. No Schedule socket
is opened. The caller must bound the complete process, including sync, to
40 seconds and treat every nonzero exit or timeout as incomplete staging.

An existing directory, even a partly prepared one, is retained and refused;
preparation never clears or replaces history. A failed preparation admits no
creation job. Creation now requires an existing intents directory and stored
snapshot before any Schedule call. Restoration can close a prepared empty
generation with no Schedule calls; missing history still stays incomplete.
Preparation's exit-zero numeric receipt has state **3**, with version 1 and
all other fields zero. State 3 means prepared, not restored or ready for audio.
Errors retain the state-0/code/exit-3 schema. Artifact rebuilding, shell staging,
manager dispatch and the exact device drill remain integration work.

## Evaluation fixture creation

The separate `recovery_timer create GENERATION KEY` mode records and creates
one scene-D room timer. It is Linux/root-only and requires the existing
private `/var/lib/ee9784-ab/receipts` stage, its exact generation file and
durable ledger from preparation.
It takes the same `/run/ee9784-ab-putback.lock` as recovery, then checks the
generation and absence of `closed` while holding that lock through completion.
An occupied lock returns incomplete immediately. Generation mismatch, a
closed stage, symlink components or unsuitable ownership/modes make no
Schedule call. This is a cooperating-root contract, not protection against
another root process deliberately replacing the lock or stage.

The timer's duration is fixed at 450 seconds and its label matches the sealed
scene-D source. The helper sets no person. Generation and operation key are
32 lowercase hex characters chosen by the stage owner and dispatcher; there
is no caller-supplied timer text, duration or socket in this mode. The source
comparison in #10421 must still be repeated on the selected sealed source.

The ledger lives under `receipts/intents`, using Schedule's existing private
SQLite `Store` as an opaque snapshot store. This is separate from the live
Schedule database. Its schema holds generation, store ID, exact revision,
operation key, duration and numeric outcome, never the label. Schema 2 adds
cancelling/done outcomes to pending/owned; schema 1 pending/owned snapshots
are read and written as schema 2 at the next commit.
There are at most 64 records and 65536 snapshot bytes. Malformed records,
another generation/store, a regressed revision, any non-owned operation, a
repeated key or a full ledger stop creation. Records are retained; archival
belongs to explicit staging.

Creation reads Status, commits and syncs the pending guard through `Store`,
and only then sends one guarded Set. It verifies the committed reply and the
observation reader's exact candidate before committing the owned receipt.
No Set is retried. Every failed commit ends the invocation, including a
commit that may already be durable. Lost replies or failed readback retain
the pending record. A repeated key is refused even after an owned commit.

Creation has one 15-second IPC budget, at most five seconds per exchange.
Its manager-owned service must retain the existing 60-second RuntimeMaxSec,
five-second TimeoutStopSec and control-group termination boundary; filesystem
sync is outside the IPC budget. The dispatcher must retain the same key for
that one operation and never launch a second operation after an uncertain
reply. The helper itself does not launch the manager service.

Output uses the observation schema: state 1 is verified and durably recorded
ownership; exit 3/state 0 is incomplete. Additional codes are 7 ledger/path
storage, 8 generation/closure, and 9 busy recovery lock. Code 6 also covers a
non-root creation invocation. No label or raw error is printed.

The existing kit still dispatches its previous worker. These modes are not
installed, launched or reconciled by it. The next integration must invoke
restoration below and verify its result before removing the stage. Do not
treat the creation component alone as a complete restoration path. Host controls
include SQLite intent visibility before Set, lost replies, commit errors
before/after durability, a replaced store, repeated keys, path modes/links,
and a killed child whose pending intent survives and whose lock is released.
That child uses a synthetic Set boundary, not a device or a real systemd unit.

## Evaluation fixture restoration

`recovery_timer restore GENERATION` is a separate Linux/root-only invocation.
It takes the same nonblocking exclusive recovery flock as creation, checks the
private stage and generation, and syncs an empty `closed` marker and its parent
directory. Existing root-owned regular single-link markers with mode 0600 or
0644 are accepted. The generation stays closed on every later error. Only then
does it open the existing private intents directory and ledger; missing history
is incomplete, not an empty successful run. No Set is sent during restoration.

Each pending, owned or cancelling record is observed using its retained store,
key, original guard and duration. A complete absence at a later revision is
recorded as done. Equal-revision absence stays incomplete. An owned/cancelling
candidate must match its saved ID, delivery and due time; a changed delivery or
other candidate metadata stays incomplete. A cancelling record also requires
the snapshot revision to be at least its retained cancellation guard.

Before Cancel, the helper gets the item again at the exact observed revision,
checks its identity, and syncs a cancelling record with the exact guard and a
fresh 128-bit operation key. It sends one guarded Cancel, checks the committed
reply, then observes absence at a later revision before saving done. The done
record retains the known numeric item identity (or zeroes for a pending intent
that was observed absent) and the revision that established completion. Final
Status must match the store and reach every recorded completion revision.

Any failed exchange, uncertain commit or changed snapshot ends the invocation.
A later invocation re-observes each unfinished record. A lost Cancel reply can
therefore become done after absence is verified; an active unchanged candidate
can receive a newly recorded guard after a fresh read. Already-done records
are retained and make no further Cancel call. Items with other keys are not
selected. Completion means the retained generation was reconciled; it does not
claim an empty Schedule store or alter later user work.

All restore exchanges share 30 seconds, with at most two seconds per call.
The caller must also apply an outer 40-second process bound, including
filesystem work, and treat timeout or missing output as incomplete. State 2
and exit 0 mean every retained record is durably done; state 0/exit 3 uses the
same numeric error codes as creation. A busy lock returns immediately. The
watchdog may retain its existing flock through the shared mode below;
independently acquiring the same lock twice does not work.

### Restoration under the caller's lock

`recovery_timer restore-shared GENERATION` uses standard input as the lock
descriptor, not as a stream of data. A watchdog that already holds the
recovery flock on descriptor 9 can invoke it as follows, while retaining
descriptor 9 throughout the command and its result check:

```sh
/usr/bin/timeout --signal=KILL 40s /absolute/staged/recovery-timer \
  restore-shared "$generation" <&9
```

The helper duplicates standard input with the safe close-on-exec descriptor
API. It checks
that descriptor as an owned regular single-link file, opens the fixed lock
path through verified parents without following links or creating a missing
file, and requires the same device/inode. It then takes/reasserts the exclusive
nonblocking flock on the duplicated descriptor. This shares the caller's
open file description, so the caller's existing lock remains held on normal
return, any error or helper death. It does not unlock that description. A
different file, missing/replaced lock path, pipe, null device or separate
open description blocked by another holder is incomplete before closure or
Schedule access. An unlocked matching description becomes exclusively locked
and stays so until the caller explicitly unlocks it or all its copies close.

The caller must supply its intended lock descriptor and keep the lock file
in place; the same cooperating-root contract as creation applies. It must
also retain its process bound and inspect both exit status and numeric
output. Standard `restore` continues to acquire and release its own flock.
Both forms run the same generation closure and ledger transaction. The kit
does not yet invoke either form. Host controls exercise normal/error return,
a different/replaced/missing path, an independently opened competing
descriptor, and a subprocess killed after inheriting standard input: an
independent lock remains busy until the parent closes its final descriptor.

Host controls cover closure, lock serialization, exact cancellation, unrelated
items, lost Set/Cancel replies, partial completion, equal/advanced revision
absence, changed delivery, concurrent mutation after Get, commit uncertainty,
missing history and retained revision bounds. Manager dispatch, complete lamp
state/readiness restoration, artifact staging, device timing and the exact
runner-death drill remain separate work. The 40-second caller bound is a
required integration limit, not a measured device result.

## What exists and what we take

`pai-schedule` owns a private, durable list of timers and reminders. It resolves
times, retains due occurrences, and serves guarded local requests. The executable
does nothing unless started with `--enable`. It does its seven tools itself; Voice declares and
routes them only with `PAI_SCHEDULE_TOOLS=on` (the product's unit sets it). `pai-mind` has a due one said
([below](#how-a-due-one-is-said)).

The product references were reviewed on 2026-10-14. Apple's
[HomePod guide](https://support.apple.com/en-nz/guide/homepod/apd82db5cb0d/homepod)
and Google's [timer guide](https://support.google.com/googlehome/answer/7028899?hl=en)
establish familiar named duration timers and remaining-time questions. Google's
[voice Tasks guide](https://support.google.com/googlehome/answer/16722329)
provides examples of tomorrow and weekly reminders. Amazon's
[reminder guide](https://digprjsurvey.amazon.com/csad/help/node/GVMW5E8YCNR6AC6E)
explicitly describes snoozing and retrieving missed reminders. We take those
plain user requests, separate cancellation from postponement, and keep missed
work visible. These guides do not establish how those assistants handle power
loss, DST ambiguity, or exactly-once audible delivery. Their pause/resume,
household sharing, and follow-up features are not implemented here.

The V1 review covers `system/schedule/spec.go`, its time and timezone tests, and
[GO-3.19](v1-verdicts.md). We retain strictly future initial calendar selection
and calendar recurrence. We do not copy V1's one-minute polling, five-minute
interval floor, device jitter, 30-minute catch-up cutoff, or global timezone
re-anchoring. The current service retains each missed recurrence until an
explicit receipt advances it. V1's distinction between handing off work and
someone hearing it remains essential.

[Jiff](https://docs.rs/jiff/0.2.38/jiff/) supplies civil calendars and bundled
IANA rules; its
[disambiguation API](https://docs.rs/jiff/0.2.38/jiff/tz/enum.Disambiguation.html)
supplies the explicit gap/fold policies below. `rusqlite` uses bundled SQLite;
transactions use `synchronous=FULL`, DELETE journals, and an additional
directory sync. SQLite's [atomic commit](https://www.sqlite.org/atomiccommit.html)
and [synchronization documentation](https://www.sqlite.org/pragma.html#pragma_synchronous)
explain the storage assumptions. A successful sync still depends on the
filesystem, operating system, and storage honoring it.

Implementation: [time.rs](../crates/schedule/src/time.rs),
[engine.rs](../crates/schedule/src/engine.rs),
[store.rs](../crates/schedule/src/store.rs),
[protocol.rs](../crates/schedule/src/protocol.rs),
[runtime.rs](../crates/schedule/src/runtime.rs), and
[the message contract](../crates/msgs/src/schedule.rs).

## Starting the owner

The disabled command returns an `enabled:false` JSON line and exits without
opening a store, socket, bus publisher, or worker:

```sh
pai-schedule serve
```

An enabled Linux example is below, with example paths for a service user. The
product's unit (`deploy/product/pai-schedule.service`) runs it as `pai`
with `--enable --dir /var/lib/pai-schedule/store --socket
/run/pai-schedule/call.sock --zone ${PAI_ZONE} --bus-root /run/pai-bus
--kernel-clock`, both folders made 0700 by systemd (`StateDirectory`,
`RuntimeDirectory`). All paths supplied here are absolute.

```sh
pai-schedule serve --enable \
  --dir /home/lamp/.local/state/pai/schedule \
  --socket /home/lamp/.local/state/pai/schedule-socket/call.sock \
  --bus-root /run/user/1000/pai-bus \
  --zone Asia/Ho_Chi_Minh
```

`--zone` takes an IANA name or `system` (#820): the zone the lamp's setup
last pointed `/etc/localtime` at, read through `pai-local-time` as the other
parts read it, and named again at each request, so a re-setup to another zone
is followed without a restart (one line says the change). A later system zone
that names none keeps the last that did.

A zone this build's bundled time zone rules don't know (a newer tzdb's name in
`zone.env`) never stops the part (#1680). A named one falls back to the
system's zone when it names one it knows, followed as with `--zone system`.
Setup links `/etc/localtime` to the same name it writes to `zone.env`, so the
system's zone is usually unknown too, and the fallback is then the fixed
offset `zone.env` also holds, `PAI_UTC_OFFSET_MINUTES` (read from the unit's
environment): `Etc/GMT+3` for -180, so "remind me at 7" rings at 07:00 at the
lamp. It is the offset when setup ran, so it can be an hour off across summer
time, never more. With no offset stored, or one that is not whole hours (no
`Etc/GMT` zone has it), the fallback is `Etc/UTC`, and a new reminder at a
clock time with no zone of its own ("at 7 tomorrow", daily, weekly) is
refused with `bad_time` and a reason, while one in minutes from now, or at a
time in a named zone, is set. One journal line says which, and health warns
("Schedule doesn't know the lamp's zone; a new reminder is set in the fallback
zone's time") with `zone_asked` and `zone`. A reminder already set rings at
the time it was set for, in its own zone. A stored reminder whose own zone
this build doesn't know, or whose offset newer zone rules gave, is kept unread
(below). Tests:
`an_unknown_zone_falls_back_to_the_systems_and_reminders_still_ring`,
`an_unknown_zone_falls_back_to_the_stored_utc_offset`,
`with_no_known_zone_or_offset_a_clock_time_is_refused_and_minutes_still_work`
(`crates/schedule/tests/it/engine.rs`), `an_unknown_zone_is_a_health_warning_not_a_stop`
(`tests/it/runtime.rs`).

`--dir`, `--socket`, and `--zone` are required when enabled. `--bus-root` defaults
to `/run/pai-bus` if omitted; supplying it explicitly
makes the intended bus clear. The store and socket each need an existing parent;
the service can create their final private directory. The socket path is at
most 103 bytes. The store directory must be owned by the effective service user
and exactly mode `0700`; its regular files must be mode `0600`, singly linked,
and owned by that user. The socket parent must be private and owned by the same
user; the socket is mode `0600`. A live socket or another directory owner is
refused. This is a local service, with no HTTP endpoint or network listener.

On Linux, the default boot identity comes from
`/proc/sys/kernel/random/boot_id`. Wall time is considered trusted when
`/run/systemd/timesync/synchronized` is a file, or when the operator explicitly
passes `--trust-clock`. With `--kernel-clock` it is also trusted when the
kernel says a time client has set it (`adjtimex`, as `timedatectl`'s
`NTPSynchronized` and `pai-health --clock kernel`): the real board keeps its
clock with chrony and has no timesyncd marker (lamp-75c9, 2026-10-16), so
without it a lamp needs `--trust-clock`, which also trusts a clock never set
(#830, [offline.md](offline.md)). This is evidence compatible with the existing Health
boundary, not proof of NTP authenticity or clock accuracy. Removing that marker
withdraws automatic trust on the next sample. The service never sets the clock.

**On a scene's clock** (`--clock-file FILE --clock-boot-id ID`, the virtual
lamp's `pai-sim scene-clock`; the contract's "On a scene's clock"): the
schedule's topics, `schedule/due` and `diagnostics`, are stamped on the scene's
clock and boot (`pai_schedule::scene`), since every reader of `schedule/due`
runs on that clock there and passes over a value stamped hours from it. Before
this, a reminder that fell due in a scene raised no owed impulse (World on
#11876). The store, the due times and `schedule/call` stay on the host's
clock, as every ask does; a scene that sets a reminder plays at real time, so
the two keep step. The two go together, and a lamp is given neither.

Other development hosts require `--boot-id`. A host-only example, using fresh
test directories, is:

```sh
pai-schedule serve --enable \
  --dir /tmp/lamp-schedule-host-state \
  --socket /tmp/lamp-schedule-host-socket/call.sock \
  --bus-root /tmp/lamp-schedule-host-bus \
  --zone Asia/Ho_Chi_Minh \
  --boot-id schedule-host-20261014 --trust-clock --run-for-ms 10000
```

An explicit boot identity must stay the same across process restarts on one
boot and change after a real reboot. It is 1–128 ASCII letters, digits, `_`,
`-`, or `.`. `--trust-clock` is the operator's assertion that wall time is usable;
it does not synchronize it. `--run-for-ms` accepts 1–86,400,000. Duplicate and
unknown options are refused. SIGINT and SIGTERM request shutdown; they do not
delete timers.

## What is committed

`<dir>/schedule.sqlite3` contains one `state` table with a singleton BLOB, under
SQLite `user_version=1`. That BLOB is the engine's JSON `schema:1`: persistent
`store_id`, revision, next item ID, active items, and the most recent mutation's
request and receipt. The store ID is 32 lowercase hexadecimal characters.
Reminder text and the most recent request are private plaintext in this store;
they are not encrypted. File permissions do not defend against another hostile
process with the same UID.

The product's reset plan lists this store (`/var/lib/pai-schedule/store`)
and Voice's delivery folder (`/var/lib/pai/voice/schedule-delivery`)
(`crates/setup/fixtures/reset-plan-product.json`, embedded by install), so a
factory reset wipes them. The store contains personal reminder text, each
person's own: every item keeps who set it, and a voice line hears only its
own and the room's, the ones set by no one ("Whose reminders a line hears"
below).

A new database is prepared as `.schedule.sqlite3.init`, synced, and published
without replacing an existing database. An interrupted, unpublished empty
initialization can be recovered. An existing zero-byte database, corrupt
database, unexpected SQLite schema or `user_version` 0, invalid engine snapshot, unsafe file, or
WAL/SHM sidecar is refused rather than replaced with a blank schedule. A valid
newly initialized schema with no snapshot receives its first engine state.
Checked rollback journals can be recovered by SQLite. Do not remove a database
or its journal to make a startup failure disappear; preserve them for recovery.

The JSON snapshot is read one release forward, following the Tasks boundary in
#1512. Unknown additive fields in the state, items, pending metadata, receipt
envelope, deadlines, elapsed-clock descriptors, and known daily/weekly repeat
variants are ignored. Existing identities, revisions, item and delivery IDs,
text, bounds and deadline consistency are still checked. Opening a current
snapshot does not rewrite it; ignored fields remain on disk until an ordinary
mutation writes this build's known fields. Current files and exact readable
mutation receipts continue to work unchanged.

The cached last receipt is the exception to active-state refusal. Its stored
request uses the strict live `Request`, `Guard` and `When` types. An unknown
operation/tag, extra request field, unreadable receipt, or response that does
not match this build's expected committed effect drops that cache in memory,
with one journal line saying the last mutation receipt was dropped. No request
fields are stripped to manufacture an exact match. Items and the committed
revision are retained: retrying the original mutation with its old revision
receives `conflict`, not another write. Read status and list/get to inspect the
committed work before making a new guarded request. The next mutation replaces
the discarded cache on disk; reopening before then can report its drop again.
An invalid active item still refuses the store even if its receipt is also bad.

Unknown enum/tag values in active persisted work are never guessed or mapped
to a default. A reminder or timer this build can't read at `schema` 1 (an
unknown repeat kind or weekday, a value of another type, a field twice, a
zone its time zone rules don't know, or a newer tzdb's rules for a zone they
do, whose stored offset is not the one they give) is **unread** (#1680): passed over with
one journal line naming only its id, never sounded, snoozed or acknowledged
here, kept in the store byte for byte and written back in id order at the next
save, so the build that wrote it finds it again. It counts toward the 128-item
bound, and health warns ("Schedule kept stored reminders from a newer build
that this build can't read; they will not sound") with `unread`. The part
starts and serves. An item that reads but doesn't hold together (an incoherent
`local`, id 0, empty text) still refuses the store. A new stored value
must be one an older build can't read, so that it keeps the item and sounds the others; the values are
pinned by `every_value_a_stored_reminder_can_hold_is_known_here` (`src/engine/stored.rs`). Tests:
`a_reminder_this_build_cannot_read_is_kept_as_it_is_and_the_part_serves`,
`a_reminder_by_newer_rules_for_a_known_zone_is_kept_unread` and two beside
it (`tests/forward.rs`),
`a_stored_reminder_this_build_cannot_read_is_kept_and_the_part_serves`
(`tests/it/runtime.rs`). Live
requests, clocks, public time descriptors and delivery-ledger inputs retain
their strict deserializers. The tolerant deadline readers are private to this
engine's stored items; they do not change a shared digest or wire shape.

A numeric JSON `schema` newer than `1` is recognized before decoding its items.
The owner closes SQLite, renames the complete database without replacing any
existing file to `schedule.sqlite3.newer-<schema>-<unix seconds>` (as
pai-tasks names its own, so a reader can tell the newest), and syncs the
directory before creating the replacement database. It holds the directory
lock throughout. It then commits an empty schema-1 state and writes one journal
line naming the newer schema and retained file. The empty state **keeps the
retained store's identity** and goes on from its revision (one past it) and its
next id, read from the newer snapshot's top level (`store_id`, `revision`,
`next_id`) where they are of this build's shape. Where the identity
can't be read, the empty state gets a fresh one. A crash after the rename and before the empty state is
committed leaves an empty store with the retained one beside it: the next
start finds the store empty, reads the newest retained one (read-only), and
carries its identity in the same way, with one journal line (the reviewer on
#1616). The new store accepts normal work; none of the retained schedule is
delivered, merged or silently deleted. A later restart uses the new store.
Keep the retained database for an appropriate newer build; this build does
not restore it. **Never put it back by hand once the lamp has taken new
work:** its revision and ids would go back. Put it back only before any new
work, or not at all.

**Who is told about the retained reminders.** The journal says it once at
start, and a crash between the rename and that line leaves none. So health
says it too, from the file itself: while a `schedule.sqlite3.newer-*` file is
in Schedule's folder, its `schedule` diagnostic is a warning, "Schedule set
aside a store from a newer build; its reminders will not sound", with
`set_aside` naming the newest one (by its trailing seconds), as pai-tasks'
health does for its own (#1554). The folder is listed each time the diagnostic is
published: once a second (`REPORT_EVERY`), and again at each change of
revision or readiness, and a folder that can't be listed says nothing rather
than stopping the part. Removing the file, once someone has looked, ends the
warning. Test: `a_store_set_aside_is_said_in_health_until_it_is_gone`
(`crates/schedule/tests/it/runtime.rs`).

An existing archive name is never clobbered. Rename, sync or replacement failure
refuses startup and poisons the owner; any already-renamed database remains
retained. A backend without durable set-aside support refuses a newer snapshot.
Invalid JSON, nonnumeric/old unsupported schema values and snapshots beyond the
existing 1 MiB bound are still refused. A SQLite `user_version` above 1 (a newer
build's container) is set aside the same way, whole, as
`schedule.sqlite3.newer-db<version>-<unix seconds>`, never deleted, with one
journal line, and the part starts with an empty store (#1680). The version is
read from the file's header before any SQLite connection, so a newer build's
WAL database, or one with `-wal`/`-shm` beside it, is set aside with its
sidecars (named after it) rather than refused by the journal-mode and sidecar
checks. The sidecars are renamed first; a start after a crash between their
renames and the database's keeps the database under their stamp, so they stay
paired. It does so only when the database's mtime is no later than their
ctime and none of its own sidecars would land on a name already there; a stale
leftover from an older crash, or a complete earlier set-aside at the same
version, gets a new stamp. Health names it
as `set_aside`, as above. `user_version` 0 with tables, or a schema it doesn't
expect at 1, is still refused (corruption, not a newer build). Tests:
`a_newer_database_version_is_set_aside_whole_and_a_new_store_begins`,
`a_newer_wal_database_is_set_aside_with_its_sidecars`,
`a_set_aside_cut_before_the_database_rename_joins_its_sidecars_again`,
`a_stale_leftover_sidecar_is_not_taken_as_the_newer_databases`,
`each_set_aside_at_the_same_version_keeps_its_own_stamp`
(`tests/it/storage.rs`), `a_newer_schedule_database_is_set_aside_and_the_part_serves`
(`tests/it/runtime.rs`). A future writer
doesn't raise the JSON schema for one new kind of item: an older build would set
every alarm of the lamp aside. The item itself must be unreadable to an older
build: a new enum value, another shape, or, for an optional field whose omission
would change what is done or when, a place inside such a value. The number rises
only where the store as a whole can no longer be read.

There is one storage owner, protected by a lifetime advisory lock. Each change
is prepared on a copy, committed with `synchronous=FULL`, and followed by a
directory sync before a successful response or new due notice is exposed.
`fullfsync` is requested where supported. Database pages are capped at 16 MiB;
the snapshot is 1–1,048,576 bytes. The active list is capped at 128, including
scheduled, pending, and waiting-for-clock items. A full store refuses another
item; it does not evict an old or overdue one. Cancellation or completed
one-off delivery frees capacity. IDs are increasing and are not reused.

A failed write or sync can occur after the transaction reached disk. The owner
stops accepting work after such a failure. Restart and inspect the committed
state before deciding whether to retry; neither a transport timeout nor a sync
error proves that the mutation did not happen. Files changed or replaced while
owned stop further storage work. Setting a newer snapshot aside is not a
migration of its reminders. There is no automatic migration, remote
backup, factory-reset action, or expiry-based deletion in this component.

## Time rules

The owner supplies `unix_ms`, `boot_ms`, `boot_id`, and `wall_trusted` to the pure
calendar engine. The model supplies a duration or a civil-time request. It must
not calculate an epoch timestamp from a conversation's opening time.

| Request | Meaning |
|---|---|
| `{"kind":"after","seconds":480}` | Eight elapsed minutes, from the current owner sample. Durations are 1–31,536,000 whole seconds. |
| `{"kind":"at","time":"09:00"}` | The next strictly future 09:00 in the configured zone. Omitted `day` and `day:"next"` mean the same thing. |
| `{"kind":"at","time":"09:00","day":"today"}` | Today at 09:00; past or exactly current time is refused. |
| `{"kind":"at","time":"09:00","day":"tomorrow"}` | The next local calendar date, not now plus 24 hours. |
| `{"kind":"at","time":"09:00","day":"2028-02-29","zone":"Asia/Ho_Chi_Minh"}` | An exact valid calendar date and explicit IANA zone. |
| `{"kind":"daily","time":"09:00"}` | Every local date at 09:00, initially strictly after now. |
| `{"kind":"days","days":["monday","friday"],"time":"09:00"}` | Every Monday and Friday at 09:00 local time. Use one to seven different lowercase day names. |
| `{"kind":"weekly","weekday":"monday","time":"09:00"}` | Every Monday at 09:00, initially strictly after now. Weekdays are full lowercase English names. |
| `{"kind":"every","hours":1}` | Every hour, the first an hour from now, up to the whole minute. `minutes` or `hours`, never both, a minute to 24 hours in all. |
| `{"kind":"every","minutes":90,"from":"08:00","to":"18:00"}` | Every 90 minutes inside a daily window: its start (08:00), then each step up to its end, that one too (from 08:00 to 18:00 every two hours is also at 18:00); after it, its next start. `from` and `to` are both given or neither, any `HH:MM`; a window across midnight (`22:00` to `02:00`) runs into the next day, and equal ones are the whole day, the same as none. |

Times are exact ASCII `HH:MM` on a 24-hour clock. `9:00`, `09:0`, AM/PM strings,
seconds, unknown fields, and invented relative-day words are refused. Dates are
exact `YYYY-MM-DD`. A zone is a name in the bundled IANA database, such as
`Asia/Ho_Chi_Minh`, `America/New_York`, or `UTC`; a numeric offset is not a zone.
Omitting the zone selects the configured zone for that new request, with
`--zone system` the system's at that moment. Changing the service's default
later, or the system's zone under `--zone system`, does not move existing
reminders: each keeps the zone it was set in.

A time of day needs trusted wall time to be set. A timer or a snooze, so many
seconds from now, doesn't: after a power cut with no network the lamp counts all
the same. It then says beside the answer that it doesn't know the time of day
(`wall_trusted: false`), and the model says how long, not when. Once the time is
known, such a timer gets its real wall deadline, and its real set time, in one
write. On the same boot, an elapsed timer uses its stored boot deadline even if
wall time moves or becomes untrusted. Linux uses `CLOCK_BOOTTIME`, so suspend counts toward elapsed
timers. Development hosts use `CLOCK_MONOTONIC`; suspend behavior on those hosts
is not a Linux qualification. Bus stamps separately use shared
`CLOCK_MONOTONIC` microseconds and the host boot identity, matching other lamp
topics. Do not compare a BOOTTIME deadline directly with a bus stamp.

After reboot, an elapsed timer falls back to its persisted Unix deadline. With
untrusted wall time it waits, rather than guessing how much time passed.
That fallback was calculated when the timer was created; for one set with a
trusted clock, a later correction during the original boot does not rewrite it.
One set or put off without the time keeps with it that its clock time is a guess
(`guessed`, `snooze_guessed`), over a restart of `pai-schedule` too. If the power
goes again before the time is known, how long it was off nobody can say: once the
time is known it is due by the guess, maybe early, `late` with `late_by_ms: null`,
and the model is told that how late it is isn't known. The same-boot elapsed
deadline stays correct, but the post-reboot estimate can inherit that earlier
wall-clock error. Qualifying clock trust and reboot recovery is part of the
lamp handoff.
Calendar reminders require trusted wall time even on the original boot. A
pending occurrence stays pending across clock corrections and trust loss; it
does not become future work again. A changed boot identity or backward boot
clock within a running owner is refused and requires a restart.

Jiff 0.2.38 with bundled timezone data is used directly; the calendar module
does not consult `/etc/localtime`, the environment, or a runtime clock. One-off
nonexistent local times are refused. Ambiguous one-off times default to
rejection; `fold:"earlier"` or `fold:"later"` chooses an instant explicitly.
For example, New York's `2026-11-01 01:30` needs that choice. An already-past
gap or wholly past fold can be passed when finding the next day's occurrence;
an upcoming ambiguity is not silently resolved.

Daily and weekly reminders deliberately use Jiff's `Compatible` policy:
shift forward through a gap and choose the earlier instant in a fold. The
requested date and `HH:MM` remain in `repeat`, so a shifted 02:30 occurrence
does not turn the entire series into 03:30. Advancement is from the previous
requested civil occurrence, not from delivery time. A whole-day zone jump can
map two distinct civil dates to the same instant, as in Apia in 2011; both
occurrences are retained, with different delivery tokens. Advancement is
receipt-driven, so equal instants do not create a timer loop.

An `every` reminder steps in civil time, under the same `Compatible` policy.
Its `repeat` keeps this occurrence's civil date and `HH:MM`, its step in
minutes, and its window, so the next one is that civil time plus the step, or,
past the window's end, the window's next start. A step that lands in a gap,
or on the same or an earlier instant than the one before (a spring-forward
hour), is stepped over: an `every` is never said twice or out of order. After
time off, only the newest missed one is due, marked late, as for daily ones.
"Stop reminding me" cancels the whole series, as `cancel_reminder` does today.

**By voice** (lamp-9adf, 2 Nov 19:13: "stop reminding me to drink water"
was taken for the wellbeing nudges and turned them off, and "cancel my
drink water reminder" got words and no call): `cancel_reminder`'s
description names those phrases and says a reminder the person set is never
`wellbeing_nudges`. It takes `text` when no id is known: it reads
the line's own list (`list_set`, every page up to eight) and cancels the one
item whose text holds the words by its id, the same guarded `Cancel`. Two or
more that match are named back (`"cancelled": false`, `matches`) for the
model to ask which; none is said as none. Tests:
`cancel_by_text_cancels_the_one_match_and_names_several`.

**Stored as schema 2, only while one is kept.** `every` is a new stored value,
so this build reads schema 1 and 2 and writes 2 only while the store holds an
`every`; otherwise it still writes 1, which a build from before reads as it
always did. A build from before that meets a schema 2 store sets it aside, as
any newer store (`set_aside`, above).

Supported Unix milliseconds are 0 through **253,402,207,200,999**, inclusive:
1970-01-01T00:00:00Z through 9999-12-30T22:00:00.999Z. Jiff reserves its maximum
legal zone offset near year 9999. This runtime bound is narrower than the
message schema's end-of-year-9999 bound. Arithmetic, boot deadlines, and signed
remaining-time conversion are checked for overflow.

Persisted deadlines are checked against the bundled rules on reopen. A future
software update that changes a rule affecting a stored occurrence can therefore
fail validation. There is no implicit timezone-database migration or silent
re-anchoring; that upgrade case needs explicit recovery design and testing.

## Due, late, snoozed, and completed

At due time the owner commits a pending occurrence. It remains there until
cancelled, snoozed, or acknowledged. With Voice absent, disabled, interrupted,
or busy, nothing consumes it. The oldest pending occurrence is selected by
effective due instant, then item ID.

There is at most one pending cursor per active series. The pending count is
therefore not the total number of missed recurrence dates. One acknowledgement
advances one civil occurrence, and the next scan may make the following date
pending. No historical queue is allocated and no intervening date is skipped.
First can say the original date and let the person cancel the series, rather
than presenting this count as all the reminders missed during an outage.

A previously scheduled item found already overdue on reopening is marked late,
even if only one millisecond overdue. Ordinary polling lateness is reported in
`late_by_ms`; the `late` flag is set once it exceeds 1,000 ms. Where the current
clock cannot establish lateness, it is unknown rather than zero. First's spoken
wording should use the returned late flag and current receipt, for example
“This reminder is late: take the laundry out,” rather than inventing how long
the lamp was offline.

Snooze applies only to the current pending `(id, delivery)`. It increments the
delivery token, clears pending, and adds a new elapsed deadline. The original
recurrence anchor remains unchanged. Acknowledging the snoozed occurrence
advances from that original anchor, to its next occurrence still ahead.

**A one-time reminder just said may still be snoozed or cancelled** (C68:
lamp-06c1 at 11450, 11 Nov 01:30, "Call the plumber." was said, "snooze it"
came 9 s later, and with the reminder already gone from the set list only
`list_reminders` ran; the lamp said "Snoozing it for five minutes. Nothing
is due right now, so there's nothing to snooze.", and the cancel after it
found it "already gone"). A one-time item stays changeable for as long as
the minds remember the announcement (`pai_msgs::OWN_KEEPS`, ten minutes).
At exactly ten minutes its id is no longer offered for snooze or cancel.
Until then the record keeps the original item (`Said::again`, optional
stored metadata, so no `schema` bump), and survives a restart. `Snooze` of
that id and its said delivery sets it again, as it was, then snoozes it: the
delivery goes up by one and it is due `seconds` from now. `Cancel` of that id
ends it for good, `cancelled` with its said delivery. Either takes the kept
item, so it is snoozed or cancelled once. Whose it is reads as for any item
(`Said::visible`): another person's line, or the room's for a person's own,
gets `not_found`. After the window, or for a repeat (never in the said
record), nothing changes: `not_found`. A ListSet's `said` entry in its
window has `can_snooze_or_cancel`, its `delivery` and `until_unix_ms`. Tests:
`a_one_time_reminder_just_said_*` (`crates/schedule/tests/it/engine.rs`).

**After time off, a repeat is said once** (#811, the first builder's decision
of 2026-10-16 13:21: a person who was away does not hear "late" N times).
A pending repeat whose later occurrences have also passed is shown as its
newest missed one: `due_unix_ms` and `late_by_ms` are that occurrence's, and
it is marked late, and it is ordered among the pending by that occurrence.
Its acknowledgement advances to the next occurrence still
ahead, so the ones missed in between are stepped over, not delivered. The
stored deadline is not rewritten by a scan (its receipt names it); only an
acknowledgement moves it. With an untrusted wall clock nothing is stepped.

**However late one is, it stays due until it was said** (contract 0.352). Until
then a timer more than 10 min late, a reminder more than 2 h late and one from
an earlier day were dropped with only a journal line: due at 23:58 with the
power back at 00:01, nobody ever heard of it. The limits came from a one-minute
timer that rang 18.4 hours late, as a lamp woke, as if it were over just now
(#5258, #5219). What was wrong there was how it was told: `pai-mind` tells the
model how long ago it was due (`was_due`, `owed.rs`: "5 h 30 min ago, at 12:00"), and asks `pai-schedule` for
that as it is told, not as it fell due: of one that comes every hour, another is
meant after a night asleep. Said without the model, in the words made ahead ("Your
timer is done."), a late one still sounds like one that is over now.

`dropped_late` in the store is what older builds dropped. None is added; it is
read, so that a person's `forget` reaches it.

Tests (`crates/schedule/tests/it/engine.rs`):
`however_late_one_is_it_stays_due_until_it_was_said`,
`a_repeat_missed_for_days_is_due_once_and_goes_on`,
`those_an_older_build_dropped_are_read_and_forgotten`,
`a_timer_is_counted_without_the_time_of_day_and_gets_its_real_one`,
`a_guessed_time_is_known_for_one_after_a_restart_and_of_a_snooze` and
`a_guess_from_another_boot_is_never_told_as_how_late_it_is`. A hundred
wishes from the right call to the ring: `tests/it/hundred.rs`.

Acknowledging a one-off removes it from the items and keeps it in the said
record (below). Acknowledging a repeat advances to its
next occurrence still ahead and increments its delivery token. Cancellation removes
the whole item, including its recurrence. There is no separate “delete just
one recurrence,” edit, pause, resume, monthly, yearly, or interval operation.

### Reminders already said (29e7, 2 Nov)

On lamp-29e7 on 1 Nov four one-time reminders, 13 to 38 hours late after
the microphones had been closed, were said back to back in 34 s as they
opened, in the middle of a conversation; each acknowledgement removed its
item, and six minutes later "what reminders did I set earlier?" listed
nothing and the lamp said "I don't see either still set". So:

- **The said record.** The store keeps the one-time reminders and timers
  already said (`State::said`): the text, kind, due instant and its local
  time, when it was said, how late (null when the clock could not tell),
  and the setter's person id, as the item had it. At most `SAID_KEPT` (20)
  are kept, and none said longer ago than `SAID_KEPT_MS` (7 days); past 20,
  the oldest no longer waiting goes first. It is optional stored metadata,
  so no `schema` bump: a store from before it loads with none, an entry this
  build can't read is dropped (not the store), and an older build drops the
  record on its next save. Factory reset wipes it with the store
  (`/var/lib/pai-schedule/store` in the reset plan).
- **A late one waits to be noticed.** One said later than `SAID_LATE_MS`
  (10 min) after it was due, or late by an unknown amount, is kept as
  `waiting_for_answer` until someone answers a line after it, or
  `NOTICE_GRACE_MS` (2 h) passes. "Answers" is any line with words said to the
  lamp after the reminder came up: the mind sends `{"op":"noticed"}`
  (`Request::Noticed`, unguarded: noticing twice is noticing once) once
  nothing is due any more, and each one waiting is marked noticed. With none waiting it
  writes nothing. An older Schedule refuses it, and kept none to notice. One
  said on time is kept as said on time and waits for nothing; a repeat is not
  kept (it goes on to its next occurrence).
- **Whose it is.** A line hears only its own said ones, exactly as it hears
  its items (`Asker::may_see`): a person's own; a no-person one, the room's,
  on every line. A person's `forget`
  also drops their said ones.
- **Where it is read.** `list_set`'s first page (`after_id` 0, not
  `pending_only`) has `said`: the record as the line may hear it, newest
  first, each with `due_local`, `due_day`, `said_local`, `said_day` (as
  `set_day` is told), `late_by_ms`, `on_time` and `waiting_for_answer`, as
  many as fit the reply. `list` and `get` are
  unchanged. The app's `schedule.list` asks plain `list`
  so **the app's owner view does not show the said
  record**: its contract is unchanged.

Tests (`crates/schedule/tests/it/engine.rs`):
`four_late_reminders_said_are_kept_as_said_and_wait_for_an_answer`,
`a_line_after_a_late_one_notices_it_and_the_grace_ends_the_wait`,
`one_said_on_time_is_kept_as_said_on_time_and_waits_for_nothing`,
`a_line_hears_its_own_and_the_rooms_said_ones_and_a_forget_takes_theirs`,
`the_said_record_keeps_the_last_twenty_and_none_past_a_week` and
`a_store_without_a_said_record_or_with_one_entry_unread_loads`.

## Private socket requests

Open a Unix stream connection, send one UTF-8 JSON object followed by a newline,
read one JSON line, and close. There is no authentication token; access comes
from the private socket's filesystem permissions. Unknown operations or fields
are rejected. Read operations need no guard:

```json
{"op":"status"}
{"op":"get","id":1}
{"op":"list","after_id":0,"limit":8,"pending_only":false}
{"op":"list_set","after_id":0,"limit":8,"pending_only":false}
```

`list_set` is `list` whose items also say when each was set (`set_local`,
`set_day`, and `set_unix_ms`, with the reply's `now_unix_ms` on the same
clock; see the model tools below) and whether it was set by no one, the
room's (`set_by_room`, never who set it; a move keeps the room's the room's,
#8840), and whose first page has the said record
(`said`, above). `{"op":"noticed"}` marks the reminders said late as noticed
(above).

Each line above represents a separate connection. `status` returns the current
store identity/revision, item and pending counts, waiting-for-clock count,
default zone, wall trust, capacity, and `last_receipt`. The latter is either
`null` or `{"request_id":"...","op":"set","response":{...}}`; its response
is the original committed result, and may carry an older revision than current
status. It does not include the original reminder text.

`get` returns an `item` with its `id`, current `delivery`, text, `kind`
(`timer` for a duration from now, set as `after`; `reminder` for a clock time,
daily or weekly; taken from the stored deadline, so a snoozed timer stays a
timer and no store format changed, #1595), creating `request_id`, state (`scheduled`, `pending`, or `waiting_for_clock`), effective
and original due instants, canonical local time, recurrence, snoozed flag,
remaining milliseconds, and lateness. `list` returns the same item views and
`next_after_id`. Use that cursor until it is null. A page contains at most eight
items and may contain fewer to fit the 8,192-byte reply budget. A list is not a
cross-request snapshot: concurrent changes can change revisions between pages.
Remaining time is clamped to zero once due, and is null when the required clock
comparison is unavailable.

For a manual probe, an existing `nc` client that supports Unix sockets can send
one status line. This is an operator convenience, not a runtime dependency:

```sh
printf '%s\n' '{"op":"status"}' | \
  nc -w 2 -U /home/lamp/.local/state/pai/schedule-socket/call.sock
```

Every mutation needs a `Guard` containing the current `store_id`, its current
`revision`, and a caller-generated `request_id`. The ID is 1–64 ASCII letters,
digits, `_`, `-`, `.`, or `:`. The Actions/Voice adapter supplies this guard; the
model never sees or invents it. The following are independent shape examples,
not a sequence to replay with the illustrated revision:

```json
{"op":"set","guard":{"store_id":"0123456789abcdef0123456789abcdef","revision":7,"request_id":"request-42"},"text":"Check the pasta","when":{"kind":"after","seconds":480}}
{"op":"set","guard":{"store_id":"0123456789abcdef0123456789abcdef","revision":7,"request_id":"request-43"},"text":"Water the plant","when":{"kind":"at","time":"09:00","day":"tomorrow"}}
{"op":"skip","guard":{"store_id":"0123456789abcdef0123456789abcdef","revision":7,"request_id":"skip-44"},"id":7,"day":"tomorrow","through":"friday"}
{"op":"cancel","guard":{"store_id":"0123456789abcdef0123456789abcdef","revision":7,"request_id":"request-44"},"id":1}
{"op":"snooze","guard":{"store_id":"0123456789abcdef0123456789abcdef","revision":7,"request_id":"request-45"},"id":1,"delivery":2,"seconds":600}
{"op":"ack","guard":{"store_id":"0123456789abcdef0123456789abcdef","revision":7,"request_id":"playout-46"},"id":1,"delivery":2}
```

Successful mutations return `ok:true`, `store_id`, and the committed revision,
plus the item/delivery and operation result. Creation, skip and snooze also return
the resolved `due_unix_ms` and canonical `local` value. Text must contain
1–300 UTF-8 bytes, contain no control characters, and not be whitespace only.
The byte bound is checked before surrounding whitespace is trimmed. Unicode is
preserved and oversized text is not truncated. Confirm the resolved local time
and recurrence to the person only after a successful durable response.

The most recent mutation's exact request and response survive a lost socket
reply, process restart, and automatic due scans. Repeating that same request
with the same guard and arguments returns its original receipt without another
mutation. This is one retained receipt, not an unlimited request-ID history.
After another mutation replaces it, an old compare-and-set revision conflicts.
An automatic due scan can also advance the revision between a status read and
a new mutation. Read status and the relevant items before choosing further
work; do not turn an uncertain request into a second command by silently
retrying it with a new guard. Use `status.last_receipt.request_id` and the
creating `request_id` in list/get to inspect what is known. A lost older receipt
is not reconstructed from a new request ID.

Refusals have `ok:false`, an `error` code, and a static `message`. Important
codes include `bad_request`, `bad_guard`, `conflict`, `bad_text`, `bad_time`,
`not_found`, `stale_delivery`, `full`, `clock`, and `storage`. The transport adds
`busy`, `unavailable`, `timeout`, `uncertain`, `incomplete`, and `too_long`.
`uncertain` means no receipt arrived in time and the operation may have committed.
A full connection queue can close a connection without a JSON refusal. A closed
connection is not evidence that a started mutation was undone.

## Bounds and responsiveness

| Boundary | Implemented limit |
|---|---|
| Request and response JSON | 8,192 bytes each, excluding the newline |
| Text | 300 UTF-8 bytes, no control characters |
| Active items | 128, with no eviction |
| List page | At most 8 items and within the response byte bound |
| Socket clients | 4 workers plus 4 queued connections |
| Storage-owner request queue | 16 entries |
| Complete request read | 300 ms from connection acceptance, including queued time |
| Owner response wait | 1,100 ms from connection acceptance |
| Entire client read/write budget | 1,200 ms from connection acceptance |
| Idle owner due scan | 50 ms tick; requests also run a due scan |
| Observer considers owner stale | After 1,500 ms without an updated owner report |

Queued work that has expired before the owner starts it is refused. Once a
storage call starts, a socket deadline cannot cancel its transaction or bound
`fsync`. Client readers and the main bus observer run separately from the one
storage worker. A silent or trickling client cannot hold that owner while it
reads a request. An actual disk stall can hold due detection and every queued
request; the observer withdraws `ready` and the actionable notice when its last
owner report becomes stale, provided the observer and bus can still progress.
Shutdown likewise cannot force a blocked filesystem call to return.

A requested stop is not a storage failure (#869). The storage worker watches
the same stop flag as the service's loop, so it may end within the loop's pass
that the stop arrives in. The loop looks at the worker first and the flag
after: a worker found ended while no stop had been asked for is a failure
(`Schedule store worker stopped`), and the last report before it says it is
not progressing. A worker that ended after a stop has stopped as asked, and no
such report is published. Either way its own result is read when it is joined,
so an error of its own is still returned. Tests:
`a_stop_asked_for_while_the_store_worker_ends_within_a_pass_is_a_clean_stop`
(fails with that message without the fix) and
`a_store_worker_that_fails_with_no_stop_asked_for_is_still_a_failure`
(`crates/schedule/src/runtime.rs`).

The interactive targets, not measured lamp guarantees, are: a complete valid
request to durable response within **250 ms** on healthy storage; due detection
within **50 ms plus storage and queue time**; and the main observer beginning
publication within **5 ms after a committed owner report** becomes visible.
The main loop sleeps 5 ms, but its socket and bus operations and host scheduling
also cost time. No platform-independent deadline is claimed for disk sync,
end-to-end audio, or a person hearing the reminder.

## Bus and diagnostics

`schedule/due` is `pai_msgs/ScheduleDue` version 1, **Latest**, with a 1-second
period and a 3-second lifespan. The owner also publishes on revision and
readiness changes. The period is `runtime::REPORT_EVERY`, given as
`Config::report_every`; tests give 50 ms, so a test that reads the report
does not wait a second for it (#1806). Its fields are `stamp`, `store_id`, `revision`, `enabled`,
`ready`, counts of pending speech and items waiting for the clock, and optional delivery details.
`oldest` names the first timer or reminder and `skill` the first agent job. Each carries
`id`, `delivery`, `due_unix_ms`, `late`, and optional `late_by_ms`. The optional `missed_skill` flag asks the talker to read a missed start privately. On the lamp,
`oldest.words` carries the kind, label and optional setter for speech, and `oldest.rang` says that it
sounded during a call and its words are held ([0.511](contract/0.511.md)). The last 16 completed deliveries
appear in `told`, oldest first, with the same details and their acknowledgement times
([0.430](contract/0.430.md)). These fields stay out of skills and SDK clients. The private store
remains authoritative for all deliveries. The talk reads its own pending jobs in `yours`.

The voice owns a delivery from its deadline until it is acknowledged. The
thinking still receives `signals.due` for turn-taking. Its model sees upcoming
countdowns and acknowledged announcements. The age of an announcement runs
from `said_unix_ms`. A pending item appears in neither list.

The consumer must validate the message shape, current host boot, shared
monotonic age, bus publisher identity, and ordering. A restarted publisher's
sequence belongs to its new bus identity. A renewed heartbeat does not create
another delivery. `ready` means the Schedule owner is progressing; it says
nothing about Voice's privacy state or ability to speak. Disabled or unready
metadata offers neither notice. If publishing fails, the committed
pending work remains available through the socket and future publications.

`diagnostics` reports item/pending/waiting counts, requests, wall trust, storage
readiness, publication failures, and refused clients. It does not log reminder
text or model arguments. Failure diagnostics are not an acknowledgement. There
is no bus acknowledgement topic. The talk sends a guarded private `ack` for
speech or `rung` for a [sound alone](#during-a-phone-call).

## Skipping a reminder

“Skip my water reminder tomorrow” keeps today's reminder and the same series
after tomorrow. A skip changes one series in place. It keeps its id, words,
owner, time zone, clock and repeat. Only a permanent cancellation ends it.

Use `day: "next"` for one occurrence. Use `today`, `tomorrow`, a lowercase
weekday or a date in `YYYY-MM-DD` for a whole day in the reminder's zone.
An optional `time` in `HH:MM` picks one occurrence that day. A range starts
on `day` and includes the last day in `through`. “Back on Friday” therefore
ends the break on Thursday. `this_week` runs from today through Sunday.

When the lamp confirms a pause, it names the last day off. The tool gives
`last_silent_day` as a weekday and local date from the break just saved.
For “I'm back on Friday” that day is Thursday. For “through Friday” it is
Friday. A pause can start after the next ring, so the next due time alone
cannot answer this. Skipping one occurrence gives its date and time instead.

Restoring a day brings back the series at its existing times. Days can be
put back in any order, even across a restart. The original series keeps
its id and the other skipped days stay quiet.

The reply, `get` and the list show `skipped` while the series carries exceptions.
Each entry has `from` and `through` as local dates and an optional `time`.
For example, `[{"from":"2026-12-29","through":"2026-12-30"}]` means the
reminder stays quiet Tuesday and Wednesday. The next due time always refers
to an occurrence that will run. If the current delivery is skipped, its old
acknowledgement can no longer advance the series.

The talk's upcoming list also shows `left_out` alongside the visible series,
even when the next due time stays the same. If the lamp cannot work out
the dates of one stored series, it keeps that entry unread. Other alarms
and reminders continue to run.

A skip covers a snoozed occurrence if its new time falls in the break.
Skipping a different day leaves the snooze alone. The repeat keeps its
original clock in either case.

If today's reminder has already sounded, asking to skip today changes
nothing. The service returns `skipped: false` with the next due time and the
same revision. The tool reports `status: "unchanged"`. The same applies to
any valid period with no remaining occurrence.

“Do remind me today after all” calls `skip_reminder` with the series id
or its unique text, `day: "today"` and `restore: true`. This puts back the
remaining times on that day and keeps the days on either side quiet.
Omit `time` and `through` when restoring a day. If nothing remains to put
back, the tool reports `unchanged`.

A caller needs the same access as for a cancellation. A timer, a one-time
reminder or a skill schedule refuses a skip with `not_series`. An invalid
range gives `bad_time`. Up to 24 entries fit beside a reminder in a bounded list.
A further entry returns `skips_full` and leaves all existing dates in place.
A move would replace the series, so it leaves a series with skips alone.
The schedule drops spent exceptions as it acknowledges deliveries. The
ordinary deadline stays in the store alongside the skipped dates. An older
build rings on the ordinary schedule, including skipped days. An older
build that saves the store drops the skips.

## Model tools

`pai-schedule` supplies the talk model with nine tools. Their definitions are in [`schedule/src/tools.rs`](../crates/schedule/src/tools.rs):

| Tool | Required arguments | Optional arguments | Schedule operation |
|---|---|---|---|
| `set_timer` | `text` | `seconds`: the length they said. Without it nothing is set, the code is `no_length`, and the words say to ask them for how long: a length the call had to have was made up | `Set` with `After` |
| `set_reminder` | `text` | `time`, as they said it (without it nothing is set and the code is `no_time`, as with a timer's length), `day`, `zone`, `fold` | `Set` with `At`. One for when something happens ("when I'm back") is the talk's `remind_when`: it never comes here, memory keeps it (contract 0.433) |
| `repeat_reminder` | `text`, `time`, `every` | `weekday` (required for weekly), `zone` | `Set` with `Daily` or `Weekly` |
| `list_reminders` | none (empty object allowed) | `pending_only` (default false), `after_id` (default 0) | `ListSet` with the line's `asker`, at most eight source items per page, only the line's own, and the room's (set by no one) |
| `skip_reminder` | `day` and either `id` or `text` | `through`, `time` or `restore` | Skip part of one repeating reminder. If several reminders match, ask which one. |
| `cancel_reminder` | `id`, or `text` | none | `Cancel` of the selected whole item/series, only the line's own or the room's; by `text`, the one item whose text holds the words (case and edge spaces aside), resolved from the line's own list, else the matches named and nothing cancelled |
| `snooze_reminder` | `id`, `seconds` | none | `Get` then `Snooze` of the exact pending delivery, or of a one-time item announced less than ten minutes ago (its said delivery, from `ListSet`'s `said`), only the line's own or the room's |
| `move_reminder` (#8840) | `time`, `day`, and `id` or `text` | | The one reminder named, resolved from the line's own list as a cancel by `text` is: `Set` again with its words at `time`, keeping how it repeats (daily stays `Daily`, weekly keeps its weekday, once stays `At`), its zone, and for a one-time one the `day` said, or its own date where a caller leaves the day out; a repeating one takes no day; with the original setter, including no setter for a room reminder; then `Cancel` of the old one. Never neither: a failed `Set` changes nothing. A failed `Cancel` leaves both, told as not moved with `old_kept`, `old_id` and the new `id`. A `Set` whose reply is lost (`uncertain`) is told as uncertain with no `old_id`, so both may then be set, as when pai-schedule stops between the two. Several or none matching: named, nothing moves. A timer, or an `every` series, is not moved by clock: told so, nothing changes. A new id, not the old one: there is no edit op in pai-schedule, so a store an older build reads is the same |
| `change_timer` | `id`, and `more_seconds` or `left_seconds` | | A timer that still runs rings so much later (below 0: sooner), or so long from now: `Get` for what is left of it, `Set` again with its words and original setter, then `Cancel` of the old one, as a move does it (never neither; `old_kept`). Less than nothing left, a reminder, or an id they don't have: told so, nothing changes. Before it there was no call for "Two more minutes", and the talk said yes and did nothing (Bench M2's count: 9 of 24 changes right, 21 with it) |

The text for a reminder, timer or scheduled skill must fit in 300 UTF-8
bytes. A `bad_text` refusal says whether the text is too long, blank or
contains control characters. It leaves the schedule unchanged and omits
the private text. A skill requested for later never starts immediately on
refusal. The limit applies only to scheduled work.

Seconds are whole
integers from 1 through 31,536,000. `time` is exact `HH:MM`; `day` is `today`,
`tomorrow`, `next`, or `YYYY-MM-DD` in 1970–9999. An omitted day means the next
strictly future occurrence; for `move_reminder` it means the date the reminder
has now. Zone is a valid IANA name; an omitted zone uses
Schedule's configured zone. Fold is `earlier`, `later`, or `reject`. `every`
is `daily` or `weekly`; weekday uses its full lowercase English name. IDs
must come from a current list, never a guess. Omit optional values rather
than passing null; unknown or null fields are refused before IPC.

**A move by voice (#8840).** On lamp-52e6 on 27 Nov the lamp couldn't
move a daily 4 PM reminder to 4:30; asked again, it set the new one and
said it couldn't cancel the old one. Why its cancel failed is not known:
its journal had rotated out (52e6's journald keeps about 20 MB, about
2 h). `move_reminder` does both halves in pai-schedule, in
that order, so a move never depends on the model chaining a cancel and a
set. Tests: `move_by_text_keeps_the_repeat_and_changes_only_the_time`,
`a_one_time_reminder_moved_with_no_day_stays_on_its_date`,
`a_weekly_reminder_moved_by_id_keeps_its_weekday_and_zone`,
`a_room_reminder_moved_by_a_person_stays_the_rooms`,
`a_move_whose_cancel_fails_says_both_are_set`.

**`pending_only` means due, not set (#1595).** An item is pending only once
its time has come and it is not yet said (`engine.rs`, `tick`), so a list
asked `pending_only` leaves out every timer and reminder still to come. On
lamp-4ace on 18 October at 19:40, "cancel my timer" 15 s after a two-minute
timer was set got "I don't have any timers or reminders set right now", and
the timer rang (likely a `pending_only` list; the call's arguments are not
journalled). So the schema now says what it means ("true lists only items
that are due now and not yet said; leave it out to list everything that is
set"), `cancel_reminder` says to list without it, and a list asked
`pending_only` that left items out carries `not_yet_due` (their count, from
`Status`) and a `next` telling the model to list again before saying none
are set (`pai_schedule::tools::NOT_YET_DUE`). The count is best effort: a
`Status` that can't be read leaves the list as it was. Test:
`a_just_set_timer_is_listed_counted_beside_a_due_only_list_and_cancelled_for_good`
(`crates/schedule/tests/it/tools.rs`, against the real Schedule service).
Each listed item also says its `kind`, and `cancel_reminder` says to cancel
only an item of the kind asked for, so "cancel my timer" with a reminder also
due cancels only the timer. The list stays oldest first. Test:
`cancel_my_timer_with_a_reminder_also_due_cancels_only_the_timer`.

**Questions about their reminders and timers are answered from the list,** never from memory: reminders are no memories. `list_reminders`'
own words say when to call it (`LIST_DESCRIBED` in `tools.rs`), and the model chooses; no phrase forces a call.

Each listed item now says when it was set: `set_day` (`today`,
`yesterday`, or its `YYYY-MM-DD`) and `set_clock` (its local `HH:MM`), so
the lamp can say "you set it yesterday at nine". They come from the
`created_unix_ms` every stored item has always kept (a `Set` needs a trusted
wall clock, so it is a real time), said in the lamp's zone as it is when
listed (`time::set_at`); the store's format is unchanged, so old stores
load with their set times. They come from a request of their own,
`list_set` (`Request::ListSet`, the same arguments as `list`), whose items
add `set_local` (RFC 9557) and `set_day`; with now's wall clock untrusted,
the day is its date, never `today` on a guess. `list` and `get` are exactly
as they were (an older reader would refuse a field it doesn't know). An older Schedule
service refuses `list_set` as `bad_request`; the adapter then asks the same
`list` once (a read, nothing to repeat), and every other refusal is not
asked again. Only Voice's `list_reminders` asks `list_set`: the app's
`schedule.list` (`crates/cloud`) asks plain `list`
and its items carry no set time, so its contract is unchanged. `set_day` and `set_clock` are null, told as "I don't know
when", when they can't be said: a zone this build can't name, or an older
Schedule service. Tests: `a_list_set_item_says_when_it_was_set_in_the_lamps_zone`
and `kept::each_kept_state_reads_with_its_items` (`crates/schedule/tests/it`),
`each_listed_item_says_when_it_was_set_and_a_day_on_it_is_yesterday`,
`an_item_without_a_readable_set_time_lists_with_it_unknown` and
`list_reminders_is_described_for_questions_about_reminders`
(`crates/schedule/tests/it/tools.rs`).

**Reminders already said are answered from the list too (29e7, 2 Nov).**
`list_reminders` returns `said_recently` beside `items`: the line's said
record (above), newest first, each with `text`, `kind`, `said_day` and
`said_clock` (when the lamp said it), `due_day` and `due_clock`, `on_time`,
and `waiting_for_answer`; `said_complete` is false when some did not fit
the 4,080-byte result. What is older than seven days is `recall`'s. One said less than ten minutes ago (C68, above) also has its
`id`, and the result `said_note` (`JUST_SAID`): "snooze it" or "again in N minutes" is `snooze_reminder` with it,
"cancel it" `cancel_reminder` (by id, or by its words, which also match it).
`snooze_reminder` on a gone id reads the line's said record for its
delivery; said longer ago, or already snoozed or cancelled, a snooze or a
cancel answers `said_too_long_ago` with `SAID_TOO_LONG_AGO` (nothing changed,
never say it is snoozed), not only "no longer active". Its description says
"snooze it" with no length is 300 seconds (`SNOOZE_DEFAULT_SECONDS`), and
never to say it is snoozed unless the call returns committed. Tests: `a_reminder_just_said_*`,
`a_snooze_after_the_window_does_nothing_and_says_so`,
`another_persons_line_never_snoozes_or_cancels_a_reminder_just_said` and
`the_0130_plumber_sequence_snoozes_then_cancels`
(`crates/schedule/tests/it/tools.rs`).

**Another timer or a retry?** Someone puts in a second egg and asks
for another five minutes on a new voice line.
Each line gets its own timer, even with the same label, duration and
start time. On a single line, “two egg timers, five minutes each” still
makes one timer if both calls use the same label. Give them distinct
labels, such as “first egg” and “second egg”, or ask separately.

The voice sends the id of the line that asked as `cause`. A call can
have a fresh act id when the same line comes through again. Schedule
recognizes the original timer by the request id it saved on the item.
The id is a digest of the store, line, setter, label (ignoring case and
extra spaces), seconds and wake setting. It fits the existing record.
The line and setter stay out of the list shown to the model.

- Schedule checks every visible page for that request id. A retry while
  the timer is still there gets `status: "already_set"` and the same timer
  id. The elapsed time between requests plays no part.
- A reminder by a time is known again the same way.
- The mind names the line a deed was *first* asked in. When a new line cuts
  the answer and the talk asks for the same thing over again, it is still the
  first line's ask, and nothing new is set. "2", the lamp's own "two minutes"
  heard as a line, had set the same reminder a second time (27 Dec).
- With no line id, there is no evidence of a retry. An agent's own work
  keeps its existing request id prefix.
- A different duration on the same line can set another timer: they want
  both, and nothing is told of it. Set from another line, it is told with
  those of the same label on the first page (`still_running`, `tell_them`).
  To change the end of an existing timer, use `change_timer`.

The Schedule service tests in `crates/schedule/tests/it/tools.rs` cover
a second egg, a delayed retry, a timer beyond the first page and requests
without a line id.

**Whose reminders a line hears (Reviewer-three's after-merge P2 on #4527,
the first builder's (a), 31 Oct).** After #4527 sent every question about
"my" reminders to this list, a colleague at the desk asking "what did I ask
you to remind me about?" would have heard the owner's "take my pills". So
each reminder now keeps who set it, as the person's memory id (`p-` and 16
hex digits, as the hello does in #4625), never a name: the stored item's
optional `person`, written by `Set`'s optional `person`. It is optional
stored metadata, so there is no `schema` bump: a store from before loads
with every item set by no one, and an older build reads a newer store,
dropping the field (its items then are no one's: the room's, heard on every line).

- **Who set it and who asks** comes from `pai-mind`, beside the call (`ScheduleCaller`: `asker`, `setter`, `everyone`): whoever it knows
  to have said the line. Nobody sure is nobody: what such a line sets is the room's.
- **In a private room everybody sees every item** (`everyone`, `PAI_PRIVATE_ROOM=on`, as the product's units have it, contract 0.189): one
  home's lamp. New items keep their `setter` all the same. What follows holds wherever that is off.
- **A line hears its own and the room's.** `list_set` with an `asker`
  (`protocol::Asker`, `{person, owner}`) lists only the items it may see
  (`Asker::may_see`): a person's own, only on their line; one set by no one,
  the room's, on every line. An unknown face or the room hears only the
  room's, never a person's. Its `not_yet_due` is the line's
  own count, told beside a `pending_only` list in place of `Status`'
  whole-store one.
- **The room's line is told how many it may not see** (the memory owner's
  option 2, 4 Nov). On 29e7 on 3 Nov, "what reminders do I have?" read as
  the room's got "only call your dad", the person's own "call your mom" left
  out, and the person heard memory forget it. `list_set` with an `asker`
  also has `hidden`: for a line with no `person`, how many items it may not
  see (with `pending_only`, of those due); 0 on a person's line. A count
  only, never their text, time or whose. `list_reminders` passes a count
  above 0 on as `hidden`, with `hidden_note` (`HIDDEN` in `tools.rs`):
  never call the list all that is set, or say none are, never guess what
  they are, and say that many more belong to someone, to ask again where
  their face can be seen. The empty list too: none of the room's, so many
  someone's. Off, the tool's reply is the one before, byte for byte. Tests:
  `the_rooms_line_is_told_only_how_many_belong_to_someone`
  (`tests/it/engine.rs`).
- **A timer set with nobody sure is the room's** (option 1 on #4656's
  after-merge P2), as every item set by no one now is (below). Every line
  hears, cancels and snoozes a timer set as no one's, of any length; the
  two-hour `ROOM_TIMER_MS` no longer narrows who hears it. A timer is
  `set_timer`'s duration from now: an item whose deadline keeps an elapsed
  clock, the `kind` `list` says. Without it, a person at the stove with
  their back to the lamp set a timer as no one's, and then "how long's
  left?" found no timer and "cancel the timer" was `not_found`. When it's
  due it's said aloud to whoever is there. A timer a person set stays
  theirs, as do their relative reminders (`set_timer` also sets them, up to
  a year out: "in three weeks, renew my prescription", Reviewer-three's P1
  and Third's line on #4668).
- **`cancel_reminder` and `snooze_reminder` by id** act only on an item the
  line may see: `Cancel` and `Snooze` with an `asker` answer someone else's
  reminder as `not_found`, never as someone else's, and a snooze says that
  before "not due". A guest can't cancel the owner's reminder by its id,
  but can cancel the room's reminders and timers.
- **The app is the owner's view.** `schedule.list` and `schedule.cancel`
  send no asker and see every
  item, as before: the app is the owner's, over the lamp's own account
  channel. That route is pai-cloud's, always open (#6851).
- **A forget takes them too.** A person's "forget everything about me"
  that emptied their memory cancels every reminder they set
  (`Request::Forget`, the `schedule_forget` op, which no
  model call can name), and the answer says `reminders: {"cancelled": n}`,
  or that they could not go. The app's `face.remove` with `entirely`
  cancels them for each of the memory ids it forgets, with the schedule
  given to pai-cloud; without it they stay and
  the answer is as before, with no `reminders`. The reminders are cancelled, not kept as no
  one's: kept, they would turn up on every line, as the room's. A factory reset
  already wipes the store.
- **An older Schedule** refuses an `asker` or a `person` as `bad_request`:
  the list is then the owner's line's alone (every item there is no
  one's), and a set, cancel or snooze is unavailable.
- **A due reminder is said as before**, to whoever is there: it is due, so
  it is said. `list` and `get` are unchanged.
- **No switch.** It narrows a person's reminders to their own line, and widens the ones with no setter to every line: one stored before setters existed (an owner's "take my pills" set on an older build), or one whose `person` an older build dropped when it rewrote the store, was the owner's line's only and is now the room's.

A reminder set while nobody known is in view is the room's (the first
builder on #4710, 3 Nov 10:09): anyone in the room may hear it listed and
stop it by voice, and a known person's own reminders stay theirs. Before,
one set by no one was heard only on the owner's line: on lamp-9adf "remind
me to drink water every day at five", set with nobody known in view, and
then "stop reminding me to drink water" found nothing; on lamp-a0ae the
owner's face never matched (#5015), so the owner could not stop their own
15-minute repeat. An item stored before setters existed has no setter
either, so it is the room's too. Tests:
`each_line_lists_only_the_reminders_it_set_and_every_line_hears_the_rooms`,
`the_room_line_that_set_a_reminder_hears_and_cancels_it_and_never_a_persons`,
`the_room_hears_every_one_set_by_nobody_and_never_a_persons`,
`a_cancel_or_snooze_by_another_persons_id_is_not_found_and_changes_nothing`,
`a_persons_forget_cancels_every_reminder_they_set_and_survives_a_reopen`
and
`a_store_from_before_setters_loads_with_every_item_no_persons_and_keeps_the_setter_on_reopen`
(`crates/schedule/tests/it/engine.rs`);
`each_person_hears_and_changes_only_their_own_and_the_rooms_reminders_through_the_real_server`
and `a_persons_forget_cancels_their_reminders_only_through_the_voices_own_op`
(`crates/schedule/tests/it/tools.rs`); `face_remove_entirely_cancels_the_persons_reminders`
(`crates/cloud`).

The declarations use Gemini's small `parameters` schema subset, omitting
`additionalProperties`, `maxLength`, and regex patterns. Runtime validation
enforces the stricter contract above. First must qualify the declarations on
the actual model; host acceptance is not provider qualification.

The adapter enforces 00–23 hours, the service's UTF-8 byte limit, valid
day/zone values, and weekday presence only for weekly requests; the schemas
above do not replace service validation. It maps `set_timer` to `After`,
`set_reminder` to `At`, and `repeat_reminder` to `Daily` or `Weekly`. List output
remains bounded to 4,080 JSON bytes for the model's separate tool-result budget.
It returns complete item texts, an explicit next cursor and a truthful page
boundary, never a silently truncated reminder. The adapter
obtains current guards and the current pending delivery for snooze. Neither
guards, delivery acknowledgements, wall-clock trust, nor boot-clock arithmetic
belong in the model's arguments.

Relative requests use `set_timer` even when phrased as a reminder:
"remind me in two minutes to stretch my legs" becomes
`set_timer {"text":"Stretch my legs","seconds":120}`. "In ten minutes" uses
600 seconds and "in an hour" uses 3600 seconds, with the requested label.
Both tool descriptions distinguish these elapsed durations from clock times;
they must not be rounded into `set_reminder`'s minute-only `HH:MM` argument.
Only a requested clock time, such as "at nine tomorrow morning", uses
`set_reminder`. This is model guidance, not a deterministic natural-language
parser: the actual selected tool still needs lamp qualification.

Other example model arguments are `set_timer {"text":"Check the pasta","seconds":480}`,
`set_reminder {"text":"Water the plant","time":"09:00","day":"tomorrow"}`,
and `repeat_reminder {"text":"Take the bins out","time":"19:00","every":"weekly","weekday":"thursday"}`.
“Snooze that for ten minutes” can become
`snooze_reminder {"id":1,"seconds":600}` only after the caller selects the current
reminder ID from a list or context. The adapter validates that ID's exact pending
delivery. The owner resolves the date and returns the
actual local deadline. If Schedule cannot commit, the lamp must say it cannot
set the reminder just now; it must not give a success confirmation anyway.

A call that cannot have reached Schedule (no service, a caller it
refuses) is unavailable; one that may have gone out and gets no answer is
uncertain. One tool call has one absolute
1,250 ms deadline across every Status/Get/mutation hop. Voice gives its new
Schedule-only call 1,500 ms; ordinary tool transport keeps its old behavior.
The healthy local target is 250 ms, measured separately from model/audio delay.
A malformed or lost reply after a possible write means confirmation is unknown.
There is no automatic fresh-guard mutation retry and no exactly-once promise
for repeated model calls. List current state before deciding whether to ask
again. Item IDs are meaningful only in the current store: replacing Schedule's
store requires listing again before selecting an old remembered ID.

### A length or time not heard is asked (`PAI_TIMER_ASKS_HOW_LONG`)

**The tools say so themselves** ([`tools.rs`](../crates/schedule/src/tools.rs)). `seconds` is optional on the wire: a `set_timer` without it
sets nothing and answers `no_length`, and the model asks "For how long?". `set_reminder` does the same with "What time?". Once the person
has answered, the model sets it from that. No list of words decides it.

## How a due one is said

`schedule/due` names the oldest occurrence still waiting to sound. When
all pending reminders have sounded, it names the oldest still owed words.
`pai-mind` (`crates/mind/src/owed.rs`) checks the exact id and delivery and reads the words from
`schedule/call` (`get`) and asks `pai-act` for a turn to talk, as for any
remark; a person asked for it, so it ranks as theirs. `pai-mind` supplies the words and
`pai-speak` sends the sound to `pai-sound` for playback.

**It is worded before its time and told at it.** Up to ten seconds before (as long as a model may take to begin, and its few
words), the mind has the model write what it will say, asked as it would be asked then and told the time it is for. Nothing is said and no turn is asked for
until `schedule/due` names it: then the words are there, and the model isn't asked again. They are for that item, that time and
who is in the room. Called off or changed, it takes its words with it. When somebody else has come in, they are written anew. Each time
words are let go so, the journal has one line that says why ("the words written ahead are let go: …"), never what they were.
So they are when it only rang, as they were on the phone, or when its turn comes later than they were early: then the model
is told how long ago it was.
Muted, on the phone or with no voice service none are asked for. On the virtual lamp the words of a quick model began 0.66 s
after the time before that, and with a slow one it was the plain ones after 3.05 s. Now they begin within 0.07 s, whether it
is quick, slow or never there (`made-timers-prompt`, 36 of 36, 28 Dec).

When the model has no words by then, or keeps quiet, it is said in the person's own: "Close the window." While the internet is
away, or when the voice couldn't make those, it is said in the plain ones ("You have a reminder." or "Your timer is done.",
and the person's text), whose beginning is a clip the voice rendered while its speech
service answered ([offline.md](offline.md#timers-and-reminders-with-no-link)).

`schedule/due` names the oldest spoken item alone, so with more than one due the mind reads the others from
`schedule/call` (`list`, `pending_only`) and has them all told in one telling. Each is still let go by
itself: when the next one is the oldest, the model is asked whether the words already heard told it
(and is given what else they were to tell, so that "the pasta" isn't taken for "the pasta sauce"),
and it is said again only when they didn't. A line said meanwhile is told of all that are due.

The mind sends `ack` once it was heard to its end, or the person stopped it. It goes by the voice's own word for that end and
not by the schedule's next beat, so what is due behind it is named at once.
Cut or never begun, it is still due and is asked again. Begun and cut, the
model is told so with the very words that were heard, and its quiet then means that they
have had it. Words nobody heard any of are said at the next ask as they were written. A newer
line doesn't drop it: the voice says it in its first pause
([0.209](contract/0.209.md)). On a lamp they put to sleep it rings all the same
([0.367](contract/0.367.md)). While the lamp is
muted or its slide is shut it isn't asked, and stays due. The contract:
[0.177](contract/0.177.md). Tests:
`cargo test -p pai-mind --lib owed`.

Until Dec 24 the voice read `schedule/due` itself, with a ledger of what it
had said (`PAI_SCHEDULE_SPEAK`, `PAI_SCHEDULE_DELIVERY_DIR`), and the
Reminders skill asked for it. Both are gone.

### During a phone call

The lamp infers a call from visible activity. When `world/doing`
shows `on_a_call` at the usual confidence, an ordinary timer or reminder
still sounds at its deadline. The talk checks again before sending words
in case the call began while it was writing. Wake-up calls stay as they are.

The talk asks for `rings: true` and `ring: "timer"` without words. Only a
matching, completed playback with `heard: 0` earns a private `rung` request.
It uses the same store, revision, request id and occurrence guard as `ack`.
A refused or interrupted sound stays due. A person's stop dismisses it.

* Nothing ends there, a timer neither (contract 0.538): a sound tells nobody
  what it was for. An entry in `told` with `ring_only: true` is from a build
  before that.
* It keeps its words on the original occurrence. Only the talk sees
  `rang: true` on a pending read. Other alerts take their turns first.
  The talk can answer a question about it. Once another activity is visible,
  it says the words without another sound. When activity is unknown, a
  conversation with the listener or their return after an observed absence
  also gives the talk a chance to tell them. Losing sight of the caller alone
  leaves the words pending. If the eyes are shut or reported down, the lamp
  resumes ordinary delivery without waiting for a picture. The voice gate
  still applies. The usual check decides whether an answer already told them
  enough.
  Restart, snooze, cancel and forget all use the same occurrence.

## What is still to come

`schedule/next` (`pai_msgs/ScheduleNext` version 1, **Latest**, each second and at once on a
change, good for 3 seconds; contracts [0.189](contract/0.189.md) and [0.329](contract/0.329.md)) lists upcoming
timers, reminders and skills in order. The fields are `{items[<=16]{id, kind, text, person, set_unix_ms,
due_unix_ms, due_local, again}, more}`. `more` counts those past the sixteenth. One that is due
has left it and is `schedule/due`'s. An empty list says that none is set; while the storage
worker doesn't progress nothing is said, so no old list is taken for today's.

An installed skill first appears after the skills service confirms its time on this boot.
If a later list is delayed, the time stays visible. A complete list can move or remove it.
When the time comes it leaves this list as usual. Starting the skill still requires a current list.

It holds people's words, so it is in `STAYS_ON_THE_LAMP` and pai-skills' `NEVER_READ`.
`pai-world` puts it in `world/state` as `self.timers`. On a scene's clock its times are the
scene's, as its readers count on that clock. Test:
`what_is_still_to_come_is_said_soonest_first_with_whose_it_is`.
