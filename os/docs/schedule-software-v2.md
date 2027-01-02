# Schedule and the old voice (Software V2)

**None of this runs on a lamp any more.** It is how `pai-voice`, which is gone since 30 December 2026, and `pai-actions`, which went before
it, asked [`pai-schedule`](schedule.md) for timers and reminders, which phrases forced a call, and how the service was first qualified. Moved
here whole on 1 January 2027, for whoever needs the reasons and the numbers of then. Most of the switches, tests and files it names are gone.

## A move, as the old Policy and the linked record saw it

(The old Policy's hold on the lamp's actions, `PAI_POLICY_HOLDS_ACTIONS`,
which held a move as a set, went with the old Policy.) With `PAI_TIMER_ASKS_HOW_LONG`, a move whose words give no time is
asked "What time?", as a set is. The creator's linked record
(`PAI_SERVICE_RECORDS_REMINDERS`) follows it: the old one dismissed, the
new one set.

## Questions about reminders, and the calls that were forced

**Reading the earlier voice examples.** In Software V3, `pai-mind` asks for
the list and `pai-schedule` validates the arguments. See [who asks](schedule.md#who-asks-and-how)
for the current caller and setter rules. References below to the provider,
second route, forced calls, `crates/voice` and its environment switches
describe the earlier voice client. They are not instructions for V3.

**Questions about a reminder are answered from the list (the person's call,
30 Oct).** "What did I ask you to remind me about?", "when is my reminder?"
and "when did I set that reminder?" are the reminder list's, not memory's:
reminders are not memories (memory.md's decision record), and a fired
reminder's turn is kept out of the journal on purpose. The miss was the
model calling `recall`, or nothing, and saying it did not remember. So
`list_reminders`' description now ends (`LIST_ASKED`, after the earlier
text, kept as `LIST_BEFORE`): any question about their reminders or timers
(what is set, when it is due or when it was set; since #8181, their own, at
any point, "not lamp_help", below), in any wording or
language, even one that sounds a word short, is answered only after calling
this in that turn, not recall; and never list reminders unasked (rule 8).
The wording and language part is #7987's: on lamp-52e6 (gate 1079) "Hey
Lamp, what reminders do I have?" heard as 6 of its 7 words was not one of
the reminders question's exact phrases, so no call was forced, and the
model answered with no call. The forced call then took the exact phrases
only; since #7987's second fix it also takes a phrase of 4 words or more
heard one word short (one word lost or misheard, never "reminders" or
"my", never beside a word that changes the ask), after the gate's Mac
volume 45 heard the 7-word line whole in about 17 of 60 plays (the
reminders question, always on since its switch was removed). Every other line is the model's choice, which
this text makes. Both routes
declare the same catalog, so the Live route and the second route are told
the same.

**Their own reminders are `list_reminders`', how reminders work is
`lamp_help`'s (#8181).** On lamp-52e6 in gate 1126 (build 15285) the core
reminders line, asked as the 2nd line of a conversation, forced nothing
(round 1 `forced=none`, `opening=name`, `sentences=2`), and the model
called faq's `lamp_help` with `topic` `reminders` (`calls=use_skill:1`)
instead of `list_reminders`; the three first lines after a restart called
`list_reminders`. No new phrases: the two descriptions now tell the two
apart. `LIST_ASKED` now says any question about *their own* reminders or
timers *at any point* is answered only after calling this, "not recall or
lamp_help" (to fit a function's 1,024 bytes, its "(what is set, when due
or set)" is gone: the description is 1,021 bytes). Faq's description and
its `when` say it is "not for their own reminders or timers", which are
`list_reminders`' ([skills.md](skills.md), "Core skill: how to use the
lamp"), and its description names "how do reminders work?" among its
asks (in kit-8206c, #8206's ROW on 22 Nov, that line got no call in 2 of
4 while faq named reminders only as not its own). Tests:
`list_reminders_and_lamp_help_say_which_is_for_their_own_reminders` and
`faq_says_how_reminders_work_is_its_own`
(`crates/voice/src/tools/reminders_asked.rs`). Whether the model calls
`list_reminders` mid-conversation is a played row's. That line was 7 of
7 words heard and still not forced, and the journal could not say which
word fell outside the exact phrases. So a
person's line with a word of "remind" in it that the force refuses, as
said and past the lamp's name (`second_provider::forced_past_the_name`),
now says why, right after round 1's line, in counts only: `request N:
round 1: not forced to list_reminders: read=<as_said|past_name>
refused=<no_ask|outside|two_asks> words=N asks=N outside=N
first_outside_at=<N|none>`, `read` the reading reported (`past_name` when
the line opens with the lamp's name, the one the force tries last),
`no_ask` for none of
the phrases, `outside` for a word in no phrase and not among the words
around them, `two_asks` for two phrases. Never a word. Test:
`a_refused_reminders_line_says_why_in_counts_only`.

## What the list's description added

Its description adds `LIST_SAID`: asked what was set
earlier, use both lists, "I reminded you at 10:49"; what is older than their
seven days is in neither, and is `recall`'s (27 Dec: "Did I set a reminder
about the rent last month?" was answered from the lists alone, "no"). Only Voice's `list_reminders` has it (`list_set`); the app's list
has none.

## Whose line it was, by the old voice

- **The setter** is the person a keep in that line would be written for
  at that moment, under memory's scope rules (`memory_scope`): the line's
  own person; for a line read as the room's, the face the eyes named by
  its end (`keeper_within`) or the one-face keep (`kept_by_one_face`,
  #4584). A line held only by a face's gap, or carried as a conversation,
  keeps nothing at once, so what it sets is no one's. No sure person is
  none (`crates/voice/src/tools/schedule_whose.rs`).
- **The reader** is the line's person as memory's reads take it
  (`ScopeLease::scope`): a one-face line reads the room's, so it is not
  "theirs" for listing; a held gap reads nothing of theirs. With
  `PAI_ONE_FACE_REMINDERS=on` (on in the product, the memory owner's call
  on 4 Nov), a one-face line's `list_reminders`, `cancel_reminder` and
  `snooze_reminder` read as the person its keep goes to
  (`ScopeLease::kept_by_one_face`, `schedule_whose::one_face_reader`): their
  own and the room's, never another person's, and never as the owner's line
  (so an older Schedule lists none of theirs, not every item). On lamp-29e7
  on 3 Nov the person's face was alone in 17 of 17 looks, read speaking in
  0, and "What reminders do I have?" left out their own. Set calls, a second
  face, an unknown face, another voice, a narrowed line or the switch off
  read as before. Known risk, accepted by the memory owner on 4 Nov: a voice
  not seen saying it, with the person's face alone in view, hears their
  reminders and may cancel or snooze them.

## How the old voice sent the caller

- **The voice sends its line's caller.** Beside each schedule call on the
  executive's socket the voice adds `caller`
  (`{"asker":{"person","owner"},"setter"}`, `pai_actions::schedule::Caller`);
  a call without one is nobody's: it hears and changes only the room's,
  and what it sets is no one's.

## A relative time on the lamp, and a plain ask that had to set it

### Relative-time follow-up on the lamp

First reported on lamp-4ace that "in two minutes" fired about 73 seconds
after its request because the model used a rounded `set_reminder` clock time
([PR #747](https://github.com/autonomous-ai/physical-ai/pull/747#issuecomment-6179199142)).
The follow-up changes the two enabled descriptions and tests the catalog
published by Actions. The schemas, service timing, gates and deadlines stay
the same. It adds no network or storage operation; the healthy local tool-call
target remains 250 ms, separate from provider and audio latency.

First installs the follow-up's native CI `pai-actions` binary while retaining
the current lamp-owned settings, character, Schedule store and Voice delivery
ledger. Use the existing Task 31 off-minute procedure. After restoring the
enabled settings, restart Actions before Voice so its next provider session
reads the new `tools.json`; this follow-up requires no new Voice binary.

1. Start away from a whole-minute boundary. Say "remind me in one minute to
   stretch" and "remind me in two minutes to check the tea" in separate trials.
   Record the selected tool/arguments, accepted Schedule deadline, confirmation
   and audible due time. Expect `set_timer` with 60 and 120 seconds and the
   requested labels. Neither may fire before its elapsed deadline; delivery
   may wait for the existing local-silence, privacy and readiness conditions.
2. Ask for "in ten minutes" and "in an hour". Verify `set_timer` with 600 and
   3600 seconds and the requested labels, then list and cancel those items.
   These checks do not require waiting an hour or claim an hour-long timing run.
3. Ask for a reminder "at nine tomorrow morning". Verify `set_reminder` with
   `time:"09:00"` and `day:"tomorrow"`, then list and cancel it. Check a normal
   explicit timer, light/volume, interruption and privacy as before.

The likely remaining gap is the live model choosing or converting the wrong
tool despite its descriptions. Host catalog assertions cannot establish that
choice or acoustic delivery timing. Third has no lamp or live-provider result
for this follow-up.

### A plain ask must set it (always on)

On lamp-4ace on 25 Oct, on the ship build 6819 and its product unit, "Lamp,
remind me in three minutes to call my sister." was answered "Three minutes,
call your sister." with no call: nothing was set, and nothing was said three
minutes later. The two asks before it had called `set_timer`. On
the second route (always on; its switch was removed), a line
that plainly asks for a timer or a reminder at a sentence's start
(`tools::schedule_asked::asks_to_set`) makes its first chat round call the
function that sets it (`tool_choice`): `set_timer` for a duration from now,
`set_reminder` for a clock time, as their descriptions ask. The time must come
right after the ask ("remind me in three minutes …", "remind me tomorrow at
6:30 …", "wake me up at seven", "at seven in the morning"), a clock time must
stand as one, and after the time come only "to" and the task, or "please". A
task's length stands ("… to exercise for twenty minutes"), but a second time
or a day in the task ("… at ten", "… tomorrow"), a condition ("… when the oven
is ready", "… if it rains"), a clause after a comma ("…, translate that into
French"), another sentence's time or "at 180 degrees" forces nothing, and a
length runs from now, so "set a timer tomorrow for ten minutes" forces
nothing. It errs toward not forcing: the line must be one sentence, the ask
(beside a greeting), and a line with quote marks (single or double), brackets,
a dash, a `%`, or any word that may take the ask back, put it in doubt or make
it another operation ("don't", "no", "wait", "cancel", "actually", "or",
"leave it", …; a repeat or a span: "every day", "on Mondays", "twice a day",
"for a week"; a later start: "starting at noon"; a condition: "when", "if",
"once") and a
question that isn't an ask are asked as before, and the round after the call is asked with its
result, so the lamp says what the schedule did. The ask is read past the lamp's
name too (`second_provider::forced_past_the_name`, #8022: on lamp-52e6 on 20
Nov the gates' timer asks said `calls=none`): its own name set off by a stop
("Hey Lamp. Remind me in ten minutes to stretch.") and, on a line that names
the lamp, its name heard as another word ("Hey, Lynn, remind me …"). A line
said to a person ("Hey, Anna, remind me …") is read as said.

## Why a length is asked for

In gate 1126 (lamp-52e6, 21 Nov, #8182) the core timer line asked for one
minute; speech to text kept its words but lost the number and the unit, the
model set a ten-minute timer on its own, and the lamp said when it would
ring. pai-schedule's descriptions always ask. The voice's refusal is behind `PAI_TIMER_ASKS_HOW_LONG=on` (`pai_schedule::tools::ASKS_HOW_LONG_SWITCH`, off unless set; on in the product's pai-voice unit):

## A length or time not heard, refused by the old voice

In Software V3 the [tool definitions](../crates/schedule/src/tools.rs)
make the duration optional on the wire. A `set_timer` without `seconds`
returns `no_length` without setting a timer. The switch and voice tests
below record the earlier client.

- **The descriptions say so.** `set_timer` says that when the person's words
  give no length it sets nothing and asks only "For how long?", then sets it
  from the answer; `set_reminder` the same with "What time?"
  (`schedule::asking_how_long`). They fix the label question's words too,
  when one is asked: "What's the timer for?" and "What should I remind you
  about?", each naming the schedule, so a reply to it lends the asked line's
  length or time (below; the Reviewer-lead's second P2 on #8274: a free
  "What's it for?" lent nothing). 
- **The second route refuses the call.** A `set_timer` or `set_reminder`
  whose request's own heard line (`thread::heard_in_own_line`), and the
  person's lines the lamp's questions just before it answered
  (`thread::asked_before`: the run of exchanges whose lamp line ended in a
  question, each within `said_to_me::QUESTION_WAITS`, 120 s), have no digit
  and no word of `reminders::WHEN_WORDS` (the numbers one to twenty and the
  tens, "hundred", "half", "quarter", the units second, minute and hour with
  their short forms, "noon", "midnight", "o'clock") is never sent
  to the schedule (`reminders::when_not_heard`): the model is told `Nothing
  was set: the person's words gave no length or time for it, … Ask only this,
  in a few words: "For how long?"` (or `"What time?"`), and the journal says
  `request N: set_timer refused, its line gave no length or time`. The rule
  only checks that a length was said; it chooses no tool and reads no length.
  The person's answer ("One minute.", "Ten.") is a line of its own that gives
  one, so its call is set as the model makes it. A second call in the same
  request is refused the same way, so the model's rounds end in the ask; each
  new line is judged by its own words and the lines its question asked for:
  "Remind me at seven." → "What should I remind you about?" → "Take my
  pills." is set (Sixth's HOLD on #8274), and "Remind me tomorrow." → "What
  about?" → "Take my pills." still asks "What time?". An asked line lends
  its length only when it was itself a timer or reminder ask
  (`going_on_asks::names_the_schedule`: timer, reminder, remind, alarm,
  countdown or the lamp) and the lamp's question it answers, its last
  sentence (`thread::lamp_question_said`), names one of those words too: a
  question about the asked one ("What should I remind you about?") lends,
  so "Remind me to take my pills." and "Charge the lamp." after it are set
  (the Reviewer-lead's P2 on #8274), while "Anything else?" invites a fresh
  ask, which carries its own: "Set a timer for ten minutes." → "It rings at
  4:09. Anything else?" → "Set another timer." (or "Pasta.") asks "For how
  long?", and "What's five plus five?" → "Ten. Anything else?" lends "five"
  to nothing (Fifth's HOLD on #8274). A reply that names a timer, reminder,
  alarm or countdown itself (`going_on_asks::names_a_schedule_item`: any of
  those words but remind and the lamp) is a fresh ask and borrows nothing
  either, even when the question named one: "Want another timer?" → "Set
  another timer." asks "For how long?" (Sixth's P3 on #8321). A typed text, a line whose words are
  not known, and an owner's language other than English check nothing.
  Because the refusal is an error, `PAI_SECOND_SAY_WITH_CALL`'s at-once line
  never says "Timer set." for it (`second_provider::timer_line` needs a
  committed answer). The schedule ask forces a call only on a line with
  its time, which passes.

Test: `a_timer_whose_length_was_not_heard_asks_and_sets_nothing`
(pai-voice `tools.rs`: no length asks and sets nothing, "one minute" sets
60 s, "ten minutes" 600 s),
`a_reply_to_the_lamps_question_is_set_from_the_line_that_gave_the_time`
(pai-voice `tools.rs`),
`the_lines_the_lamps_questions_answered_are_the_run_back_within_its_bound`
(pai-voice `thread.rs`) and
`set_timer_and_set_reminder_say_to_ask_only_with_the_switch` (pai-schedule).
Lamp check owed: 10 timer lines with the length cut from the clip all ask,
10 whole ones set what was said, and a reply to the lamp's own question
(its label, or morning or evening) is set, from the journal.

## Its contract for delivery, and the reminder rows in memory

## First's Voice integration contract

**Earlier client.** For Software V3 use [the current calls](schedule.md#calling-schedule)
and [delivery by the talker](schedule.md#how-a-due-one-is-said).

Exactly one logical consumer must own delivery. There is no claim/lease API to
arbitrate multiple independent speakers. That consumer needs durable local
deduplication keyed by `(store_id, id, delivery)` and a stable request identity
for each acknowledgement. Bus sequence is not a delivery identity.

1. Validate a fresh enabled, ready notice, then call private
   `{"op":"get","id":1}` for the offered ID. Compare the reply's top-level
   `store_id` and its `item.id` and `item.delivery` with the offered tuple, and
   require `item.state:"pending"`. Do not add store or delivery fields to the
   `get` request; that operation accepts only `op` and `id`. A retained bus file
   alone is not authority to speak. Use the private text and current late
   metadata.
2. Let final Voice ownership decide whether privacy, interruption, local
   silence, owed follow-ups and current input/output readiness permit speech.
   A requested due reminder does not wait for a room classification: Unknown,
   Busy and Quiet are equivalent here. Schedule cannot grant microphone/camera
   permits or override the current owner. Do not copy greeting/“hello”
   heuristics into reminder eligibility.
3. Persist the consumer's delivery identity and its own in-flight correlation
   before starting playout. Recheck current work before a delayed start. A
   cancellation or snooze invalidates the old occurrence; integration must also
   cancel any matching queued or active audio and fence late callbacks.
4. Only a qualified receipt that the entire intended reminder audio completed
   playout permits `ack` of that exact delivery. A bus send, a provider accepting
   text, generated audio, queue insertion, or the first sound is insufficient.
   Interruption, cancellation, failure, and unknown completion leave it pending
   or require rereading current state; they are not fabricated completion.
5. Persist the completed-playout evidence, obtain a current mutation guard, and
   send one stable acknowledgement request. Resolve a lost acknowledgement
   reply through exact retry and durable receipt inspection. Do not replay the
   sound merely because its acknowledgement reply was lost, and do not let an
   old acknowledgement consume the next recurrence.

There is an unavoidable unproven boundary between sound finishing and durable
completion evidence. A process or power failure there leaves this consumer's
attempt uncertain and pending; the next voice offers it again (below), so it
may be heard twice. An explicit later snooze may also cause someone to hear it
again. The implementation does not promise
exactly-once speech or that anyone heard it. First must test that window with real playout
receipts, interruption, process restart, privacy changes, and the chosen
consumer's persistent deduplication. The implementation below adds Voice and
Actions only; installation and on-lamp qualification remain First's work.

### Reminder rows in the person's memory (`PAI_SERVICE_RECORDS_REMINDERS`)

The linked-service memory plan, slice 6, on in the product (the product
owner's rule of 18 Nov, everything on by default). Off unless
`PAI_SERVICE_RECORDS_REMINDERS=on` beside `PAI_SERVICE_RECORDS=on`, on the
second route only (`voice/src/service_records/reminder_rows.rs`). The
Schedule itself is unchanged: the voice writes the rows, through its linked
outbox ([memory-days.md](memory-days.md)), and no Schedule request is added.

| When | Key and action | Written for |
|---|---|---|
| `set_reminder` or `repeat_reminder` answered `committed` | `r-<id>-set`, `reminder_set` | The setter the voice names beside the call (`schedule_whose::caller`), a known person (`p-` id) only; in the private room, where the Schedule is told `everyone`, the line's own person or the one-face keep, else the owner (`schedule_whose::record_caller`) |
| The second route begins to say it (`ProviderInput::Reminder`'s `ids`) | `r-<id>-fired`, `reminder_fired` | Its creator, as kept at the set |
| `cancel_reminder` answered `committed` with `cancelled: true` | `r-<id>-dismissed`, `reminder_dismissed` | Its creator, whoever cancelled it |

- **No creator, nothing.** Outside the private room, a reminder set as the
  room's (nobody sure, an unknown face, the room's line) is never written,
  nor its ring or cancel. In the private room (`PAI_PRIVATE_ROOM`, on in
  the product) everyone can hear and change the item. Its record is kept
  for the person a keep in the line would go to, else the owner, so it is
  never dropped while the lamp knows its owner (#7960's ROW on lamp-06c1:
  every voice reminder there kept no row). A ring or cancel of an id the voice did
  not see set (another route, before a restart) gives nothing.
- **Each row:** service `schedule`, status `done`, `source_kind`
  `reminder`, `source_ref` `{service:"pai-schedule", id:"<id>"}`, the
  summary the reminder's own text (one line, at most 160 bytes), and the
  set's time as its deed time, so a forget after the set wins over a later
  ring.
- **Bounds:** at most 32 reminders followed, oldest let go first, in
  memory only. Timers are not kept. A repeating reminder keeps its first
  ring's row: the memory keeps a `done` row as it is.
- **Forget:** a forget of everything, or about a thing the reminder's text
  matches, lets it go before its rows are sent, and the memory's forget
  clears the rows. The Schedule's items are never touched by it.

Tests: `the_creator_is_mapped`, `an_unknown_creator_gives_nothing`,
`off_nothing_is_kept`, `only_a_committed_reminder_is_kept`,
`the_summary_is_the_text_in_one_short_line`, `the_followed_are_bounded`
and `a_forget_lets_them_go` (`service_records/reminder_rows.rs`).

## The first service's qualification, 14 October 2026

## Task 6 service verification and handoff

This section records the original Schedule service qualification, before the
Task 31 Voice integration above. Its counts and timing boundaries describe
that earlier source. The service subsequently went onto lamp-4ace; this
historical host evidence does not describe that installation.

All evidence below is from Third's development host on **2026-10-14**: Intel
Core i7-10700K at 3.80 GHz, 16 logical CPUs, 64 GiB RAM, macOS 26.6.2 / Darwin
25.6.0 x86_64, pinned Rust/Cargo **1.96.0**. The workspace and qualification
scratch parent `/private/tmp` were on the APFS data volume `/dev/disk1s2`,
mounted at `/System/Volumes/Data`; this was not a tmpfs check. See the
[machine record](verification/schedule-host-20261014/machine.json).

The pre-change workspace build passed. The full required gate passed
`cargo fmt --all --check`, strict all-target Clippy and serial tests for all
**15** touched/dependent packages, and `cargo build --workspace`, with Cargo
`--offline --locked`. Tests reported **2,618 passed, zero failed, nine inherited
ignored**. The package list, exact commands, timings, source hashes and
[ignored cases](verification/schedule-host-20261014/ignored.json) are retained
in [the gate record](verification/schedule-host-20261014/results.json).

The first release qualification exposed a Darwin client issue after that gate:
changing a read timeout after the server closed returned `EINVAL` despite
buffered reply bytes. Both failed full runs and a small socket reproduction
are retained in the [failure ledger](verification/schedule-host-20261014/failures.md).
Only the qualification example and its Cargo test/feature declaration changed
thereafter; production Schedule and Msgs source remained identical. The example
now uses nonblocking reads/writes with readiness polling and its cumulative
deadline, with explicit close/fragment/boundary regressions. The
[final supplement](verification/schedule-host-20261014/supplement-results.json)
passed workspace format, all 15 packages' strict all-target Clippy, Schedule's
**129 tests with none failed or ignored**, and the workspace build.
This task adds **141 tests**, none ignored; failures were corrected rather
than removed from the gate.

The source-only copy at
`/private/tmp/lamp-schedule-standalone-8mwn7xax/lampOS` initially contained
978 files, 28 workspace members and 29 local packages including vendored Tough.
Every local dependency resolved inside that copy; its target directory was
separate from the checkout. It built the whole workspace. After refreshing
the two corrected files, that build passed again and Schedule + Msgs reported
**185 passed, zero failed or ignored**. This uses the host's existing
Cargo cache and pinned toolchain, not dependencies copied from V1. Final source
hashes matched after the supplement and measurement.

One successful release invocation of `schedule_check --scratch-parent
/private/tmp --samples 100` records **510 real host timings**: five series
with a first call and 100 warm calls, plus five single observations. The first
call is the first of that operation after its labelled setup, not a whole
process cold start. Set grows the list from one to 101 items; Ack shrinks it.
List measures one page, not a full scan through every item. Warm median is the
average of the two middle samples; table values are rounded to six decimal
places. No other Third-owned build or test ran
during this measurement; unrelated host load was not controlled. Full samples,
boundaries and binary hashes are in the
[qualification output](verification/schedule-host-20261014/qualification.json)
and [measurement record](verification/schedule-host-20261014/measurement.json).

| Operation, milliseconds | First call | Warm median (100) | Warm maximum |
|---|---:|---:|---:|
| Direct durable Set | 75.44885 | 75.299712 | 94.280184 |
| Direct List, first page (up to 8 items) | 0.194719 | 0.139454 | 0.163894 |
| Direct durable Ack | 76.05017 | 75.226196 | 96.577391 |
| Unix durable Set roundtrip | 64.58232 | 81.878153 | 112.466039 |
| Unix Status roundtrip | 5.208467 | 5.959374 | 14.440621 |

| Single observation, milliseconds | Elapsed |
|---|---:|
| fresh Store + Engine open | 218.521855 |
| existing Store + Engine reopen | 0.671332 |
| one durable overdue transition for 101 timers | 75.2287 |
| authored clock jump to bus subscriber receipt | 136.05589 |
| one Status roundtrip beside a silent client | 7.582396 |

Direct durable calls include validation, snapshot serialization, SQLite commit
and directory sync. Unix Set also includes connection, request serialization,
owner queue and response read/parse; fetching its revision guard is outside
that timed call. The bus observation includes the nominal 50 ms scan, pending
commit, publication and receipt, with subscription setup excluded. It can use
the datagram or retained Latest value. The full labelled boundaries are in the
JSON. The client uses cumulative nonblocking read/write deadlines; an OS stall
in its initial local connect is not qualified. The 250 ms response target is
a reference, not an asserted lamp result.

The binary uses an authored trusted UTC epoch and authored boot clock. Its
one-hour clock jump makes 101 ten-minute timers 50 minutes late. It verifies
restart identity, every retained pending item, exact delivery acknowledgements,
an immediate Ack replay, an empty queue after Ack/reopen, every runtime pending
page, and service responsiveness beside one silent connection. These are
functional checks of authored downtime. They do not measure a real one-hour
outage, sound, model latency, clock synchronization or power-loss survival.
The temporary directory was removed after its owners stopped.

**First: build and run.** In the usual ARM64 build environment:

```sh
cargo build --release --locked -p pai-schedule --bin pai-schedule --example schedule_check
```

Copy the example binary through the usual review/deployment process. On the
lamp, choose a short absolute scratch parent on persistent storage. Check that
choice with `findmnt -T "$HOME"`; do not use `/tmp` if it is memory-backed. If
the home directory is on persistent storage, the qualification command is:

```sh
./schedule_check --scratch-parent "$HOME" --samples 100
```

It needs no Rust installation, source checkout or fixture files on the lamp.
It creates only its own private `sc-*` child, starts local storage/socket/bus
owners using authored clocks, and removes that child after they stop. It does
not open audio or motors. Expect exit 0, `ok:true`, 101 Set receipts in each
path, 101 verified runtime pending items, and zero pending items after the
direct Ack/reopen check. Keep the raw output and lamp name; a failed check
must remain a failure, not be silently retried into a timing claim.

Then qualify the actual enabled service with Linux BOOTTIME, the lamp's boot
identity and synchronization marker: suspend, restart/reboot, clock trust loss
and correction, overdue recovery, cancellation and repeating backlog. First
qualifies the optional Voice wiring and its privacy/quiet admission, exact token fetch,
interruption, completed-playout acknowledgement, and consumer crash window.
Register the private Schedule directory with personal-data reset before use.
No production deployment is included here.

**Most likely wrong on the lamp:** clock trust and the stored wall-time
fallback after a reboot, storage sync cost or power-loss recovery on its real
flash, and Voice treating a published due notice as completed speech. The
qualification binary deliberately does not substitute for those checks.

## What the Task 6 host evidence did not show

Linux/ARM64 execution, actual Orange Pi storage
durability under power loss, Linux suspend/reboot and
clock-synchronization transitions, ARM64 resource use, first and repeated
durable-request latency, due-to-audible latency, late-reminder wording through
the real model, provider tool declarations, final privacy/quiet admission,
interruption and completed-playout receipts, consumer crash deduplication, and
timezone-database upgrade recovery were not established by those host tests.
No reminder was claimed as heard from them. The current supported toolchain
is the version pinned in `rust-toolchain.toml`.
