# Controls and the old voice (Software V2)

**None of this runs on a lamp any more.** It is how `pai-voice`, which is gone since 30 December 2026, took what
[`pai-controls`](controls.md) says: its mute and the record of it, the guard against a crash, the sleep and the line it said with it. Moved
here whole on 1 January 2027, for whoever needs the reasons and the numbers of then. The switches, tests and files it names are gone.

## What touching its head did, and the line it slept with

**What touching its head does (#8635).** Every session, on both routes, is
told one line of fact after that section (`without_a_tool::Head`), true for
that lamp, so "what does touching your head do?" is answered from it in one
short line of its own: with head sleep, a tap stops it if it speaks and
makes it listen, a hand resting on it makes it lean in, and a hand kept
still three seconds puts it to sleep, a tap waking it; with
`PAI_HEAD_TOUCH=on` but no durable mute, the tap and the resting hand
only; without `PAI_HEAD_TOUCH`, that its head has no touch sensor and
touching it does nothing. The voice passes head sleep to its provider
workers as `--head-sleep`, right after their `--head-touch`. Not a function
and no switch of its own.

**The hold says the line (#3748 part 1, `PAI_SLEEP_LINE=on`, off unless
on; on in the product unit since #6028).** At the hold's 2 s mark the voice plays the line "Going to sleep. Tap
my head to wake me." (`pai_msgs::SLEEP_LINE`) in place of the falling breath, as the same sound
turn of its own. The line comes from the voice's speech cache
(speaking-first.md, "A cached line"): rendered once at start in the product
voice through the voice's speech service (`tts_cache::WARM`) and kept on the
lamp, so it plays offline. The coordinator reads it at each hold, from the
file only, never waiting on a render, so a line rendered after the
conversation started plays at the next hold; with an owner's language
other than English, the line in that language when kept, the English
otherwise (#4473 (c), second-voice.md, "The fixed lines"). In the quiet
hours (the owner's setting from the app, off by default,
`pai_local_time::quiet_hours`, the one definition skills keep too) the breath plays in its place, and the asleep
face alone shows the sleep (#6028); a local time it cannot read is not quiet.
The journal says "a hand's hold in the quiet hours: the breath plays, not the
sleep line". The line is a sound turn of its own, not a line in the chat's
history: a later turn is not told it was said. If it isn't kept yet (no
speech cache, not rendered yet, or its render failed), the breath plays as
without the switch, and the journal says so. Either way the sleep now waits for that cue: the 3 s Hold no longer
mutes at once, it makes the sleep owed (`HandControls::land_owed_sleep`),
and the mute, the microphones closing and the asleep face come once the
cue has played whole, or 6 s after the Hold if it still sounds
(`SLEEP_OWED_CAP_US`). The coordinator says before each poll whether the
cue still sounds (`HandControls::sleep_cue_sounding`); a poll it doesn't
say so lands the owed sleep, so a hold seen between conversations, or with
no cue played, sleeps at once. Letting go before the Hold, before 3 s, cuts
the cue at once, as a head touch cuts speech (`head_stop`), and no sleep
follows. Letting go after the Hold changes nothing: the sleep is decided.
A tap or new speech while it is owed doesn't cancel it either: it still
lands when the cue's turn ends, which the tap's own stop may end early.

With a persistent mute record, hand controls save a pending sleep beside
that record as `<record>.owed-sleep` (#9998). The note contains the boot
clock identifier and timing, without speech. A voice restart during the
same boot can complete the sleep even after the original button event
expires. Saving the sleep or dropping the request removes the note.
A new boot discards the old note. Without a mute record, a spoken sleep request
cannot be armed.

The owed sleep is asked with the time the hand arrived, so a hand that woke
the lamp (a kept hand's wake at the stroke) and stays past 3 s still cannot
send it back. **Privacy:** with the switch on, the mute and the microphones
closing move from the 3 s Hold to the cue's end, at most 6 s after the
Hold. The microphones stay open past the person's hold for that time, and
speech in that window does not cancel the sleep. Not
while onboarding is under way, as above, and a pet asks no Hold. The journal says when the line starts (ms after the
hold's 2 s), when the owed sleep lands (ms after the cue ended, or at the
cap) and when a letting go cuts it. With the switch off, the hold sleeps at
3 s and cuts the breath, as before.

## The button's sleep and wake, as the old voice did them

Stop and sleep are separate from physical privacy, **the only mute left**:
no gesture opens capture through a closed privacy switch. **The button's
hold puts the lamp to sleep, as in V1** (#9036, the first builder's 09:36):
a release after 2 s (2 to 5 s with `PAI_SHUTDOWN=on`) is the sleep a hand's
3 s hold on the head asks, through the same path
(`Effects::sleep_asked`, `Receiver::request_sleep`, the owed sleep of
`HandControls::land_owed_sleep`): in a conversation with `PAI_SLEEP_LINE=on`
(on in the product unit) the lamp says the sleep line, "Going to sleep. Tap
my head to wake me.", and sleeps once it has played (the record stays open
while it sounds, as for a hand's hold); in the owner's quiet hours (off
by default, #6028) or with the line not kept yet, the breath plays in its place,
by the same rule as a hand's hold (`sleep_line_now`), and the sleep still
comes once it has played (trace basis `button_sleep_line` or
`button_sleep_breath`; tests `by_day_the_buttons_hold_says_the_sleep_line_and_sleeps`,
`in_the_quiet_hours_the_buttons_hold_breathes_and_still_sleeps`), shows the asleep face, and wakes by a
short press, a head tap or a replug. A hold seen outside a conversation, or
with the line not kept, sleeps at once (at the next poll). A hold on a
sleeping lamp asks nothing; a second hold is never an unmute, and a short
press while the line sounds cancels that sleep. Journal: "the button's hold
puts the lamp to sleep" (at once), or "the button's hold: its owed sleep lands
N ms after its cue ended (M ms after its release)". Tests:
`a_buttons_hold_sleeps_after_the_sleep_line_and_never_mutes`, and end to end
through Controls' own button and head recognizers (`TestButton`, `TestHead`):
`the_buttons_hold_sleeps_and_a_short_press_wakes_it_end_to_end`,
`the_buttons_sleep_wakes_by_a_head_tap_end_to_end`,
`a_press_with_the_slide_closed_opens_nothing_end_to_end`.

**A short press wakes a sleeping lamp, as in V1** (#9036, the first builder's 08:50): Voice's receiver
takes a fresh Stop on a muted record as the same wake a head tap asks
(`Receiver::wake_eligible`: fresh, begun after the clear fence and the mute),
its clear saved before the latch opens and the next conversation saying its
"hm?", whether the sleep came from a hold or the slide; it clears
the restart guard's mute and an older build's mute too. Journal: "a short
press on a muted lamp: it wakes, as a head tap wakes it".
On a listening lamp the press stays Stop. With the privacy switch read closed
(or unknown) on that same `controls/state`, the press wakes nothing: the
switch keeps its own cue. There is no voice-mode toggle, Harness entry, shutdown
or reset from a press. Tests: `a_short_press_wakes_a_lamp_the_buttons_hold_put_to_sleep`,
`a_short_press_wakes_a_sleep_asked_with_no_hand`, `a_short_press_on_a_listening_lamp_is_stop`,
`a_short_press_with_the_privacy_switch_closed_opens_nothing`, and Controls'
`a_press_on_a_muted_lamp_asks_its_own_wake_saved_before_it_opens`. The 2 s and 5 s feedback tiers both mean sleep on release; the 5 s
tier does not arm shutdown, unless `PAI_SHUTDOWN=on`, when a release from
5 to 15 s asks to turn the lamp off instead (#3697,
[shutdown.md](shutdown.md#the-button-held)). Feedback carries duration and intent, not an old
red shutdown cue. A press while asleep is a wake, never a way through the
privacy switch.

## The old voice's mute, its guard and its record

Voice's Linux-only `privacy_worker` integration fixture launches the selected
child with private IPC and Bus paths, a synthetic 5 ms producer already running
before subscription, and real Controller authority. It covers first-LOW
revocation, stable-HIGH gating, verified replacement and producer loss under the
unchanged 50/60 ms rules. It opens no GPIO or audio devices; authoring it does not
claim native ARM64 execution or lamp latency.

Voice's switches are independent and absent by default:

| Option | Effect |
|---|---|
| `--controls-stop` | Consume fresh, deduplicated Stop in the coordinator. |
| `--controls-mute ABS_PRIVATE_RECORD` | Restore the sleep record, take a released hold as sleep and a short press, a tap or the app's `mic.set` as its clear (#9036). The parent directory must already exist, be trusted and private (0700). |
| `--controls-bus-root ABS_PATH` | Override `PAI_BUS_ROOT` or `/run/pai-bus`; this option alone enables nothing. |
| `PAI_HEAD_TOUCH=on` (environment) | Consume the head pads' requests from `--touch` Controls (#711). A qualified head touch stops the lamp while it says its answer (its reply has audio or playback), through the same cancellation as Stop (the speaker's discard of the rest of the answer is then expected, as for the button's Stop, the mute, sleep and a capture gap; before 16 Oct it ended the voice, which came back muted); while it is quiet or still thinking, it is only noted (`head_touch_noticed`). With `--controls-mute` too, a hand held 3 s on the head puts the lamp to sleep: the software mute with the reason `sleep`, traced as `head_sleep` (`hand_control_cancel` and `service_cycle_muted`); a later tap on the head wakes it through the saved clear, as the usual unmute does. A tap on a quiet lamp plays a soft "hm?" of its own, at most once in 30 s ([attention.md](attention.md#a-tap-on-its-head-is-a-call-711)). With `--controls-mute`, a hand kept on the head 2 s gets a falling breath in the hold's last second, before the sleep, which it never moves; and the conversation a person's wake opens says the "hm?" first (#1362, [attention.md](attention.md#a-tap-on-its-head-is-a-call-711)). The voice then says `voice/mute` (muted, and `reason: sleep` while asleep) when it changes and every second, in a conversation and in the wait, from its one controls pump. Without `--controls-mute` a hold is not a sleep and `voice/mute` is not said. A head tap counts as a call for 8 s in the attention rule, with `PAI_BUS=on` ([attention.md](attention.md#a-tap-on-its-head-is-a-call-711)). A hand kept on the head dims the ring's face from 1 to 3 s, a countdown to sleep ([ring-choreography.md](ring-choreography.md#a-hand-kept-on-the-head-the-countdown-711)). A tap while the lamp waits out a mute or a closed privacy slide shows the asleep face for about a second, where that face is the muted look (not with `PAI_PRIVACY_CONTROLS=on` or `PAI_RING_ASLEEP=on`), traced as `head_tap_muted_face` ([ring-choreography.md](ring-choreography.md#the-asleep-face-712)). While a hand's sleep keeps it muted, the wait shows the asleep face, on the privacy route too while the slide is open, giving the ring to the slide's indication when it closes, traced as `head_sleep_face` (#1362, [ring-choreography.md](ring-choreography.md#the-asleep-face-712)). |

For example, append the selected options to `pai-voice serve
PRIVATE_CONFIG.json NEW_OUTPUT`. No controls clock/file read or pump starts
when both action switches are off. The separate Controls producer must also use
`--enable`; its default shadow messages are never actions. Changing/removing the
mute path is an operator configuration change, not a local clear procedure;
keep the same path and mute option across restarts.

After physical privacy validation and before provider traffic, Voice polls the
hand controls. Stop revokes the current turn, clears pending local PCM/provider
input and abandons the current input until its end. It sends fresh authority to
the speaker before provider, diagnostic, persistence or presentation work. Late
output of the stopped turn cannot revive the answer or schedule another look.
The existing playback ownership checks drop held audio. Stop neither admits a
replacement answer nor clears software/physical mute. This task does not cancel
unrelated agent work or add a new Body, music, endpoint or Policy action.

Software mute locally revokes microphone/camera/output permission and cancels
the answer. The already-armed durable guard keeps restart inhibited; after
teardown the next quiescent poll saves the newly observed request watermark.
A terminal service exit also attempts that save. `SoftwareMute` is distinct
from the physical token. `serve` returns to its privacy-only wait
only after verified cleanup, and polls controls throughout that wait, even when
the slide remains in one position. A finite `directed` run ends on mute; it does
not automatically create a new runtime. A fresh explicit clear while the slide
is closed removes only software inhibition. Opening the slide alone never
clears it. New audio still requires fresh stable physical permission, verified
old-worker destruction and the ordinary new-runtime readiness path.

`MuteRecord` is loaded and its initial/rebased state saved before any worker is
opened. No record at all is first use, unmuted; a folder that is missing or
not private (0700) still refuses, at that first save. The voice reads the
stored record's identity for the guard only after `load_noting` has found a
private regular file of at most 4 KiB, so a FIFO or a huge file at the path
refuses instead of blocking (Jarvis on #1548). Corrupt, future-watermarked, exposed or interrupted state refuses
startup. **A record from a newer build reads as muted** (#1505, harm 1): one
with a `version` above 1, a field this build does not know, or a `reason` it
does not know. It never stops the voice starting, and never reads as
unmuted: it is a mute with no reason, which a short press or a head tap
(#9036) clears, whatever it said (a hold asks for sleep, which a muted lamp
ignores), and the voice says so once: `the mute record at … was written by a
newer build, or is one this build cannot read (…): read as muted, until a
short press or a head tap clears it`. Saved back, it is this build's own record from then on. What counts:
**any** JSON object with a whole-number `version` of 1 or more whose strict
read fails reads as muted, so a v1 record with a wrong type, a missing field
or a duplicate key does too, not only one from a newer build. A record that
reads but breaks this build's own rules still refuses (unmuted with a
`reason`, an empty `clock_id`, a future watermark), and so does anything
that is no such object (not JSON, an array, no or a non-whole `version`,
`version` 0). Each fails closed (`MuteRecord::load_noting`; tests
`crates/controls/tests/it/mute.rs`). The mute
preference survives a service restart; a **new boot** (a replug) ends a
sleep or a person's mute (#9036, below). Timestamps are rebased to the new
boot.
The same-boot release watermark prevents a retained pre-clear hold from
re-muting. The JSON file is private; no CLI edits it behind the live owner.

**Sleep from the head is this mute with a reason (#711).** First decided it
on #711: one way to switch the microphones off, kept across restarts and
updates, so a lamp put to sleep stays asleep. `MuteRecord` has an optional
`reason`, written only while muted (`"reason":"sleep"`); a record without it
reads as before, and an unmuted record with one is refused.
- `Receiver::request_sleep` takes a head Hold that `TouchReceiver` accepted:
  muted, reason `sleep`, persisted as any new mute. A contact that began at
  or before the last mute change or clear asks nothing, so a hand that woke
  the lamp cannot send it back. A lamp already muted keeps its mute and
  reason: sleep never takes over a person's privacy mute.
- `Receiver::request_wake` takes a head Tap that `TouchReceiver` accepted,
  only while the reason is `sleep`, only with `with_wake_clear`, only for a
  tap that began after the owner's clear fence and the sleep, and released
  within 500 ms. It marks the clear pending; the quiescent owner prepares,
  saves and commits it exactly as for a clearing hold.
- The button's hold still clears a sleep. A button hold that becomes a mute
  instead makes the reason none: a person's privacy, which a tap never opens.
- A rebased record keeps its reason across a machine reboot.

Before audio starts, `arm_active` durably stores a conservative muted recovery
record without changing the live preference. A crash, provider fault or failed
cleanup therefore leaves that record muted on the disk, and since #9961 the
next start releases it, its marker naming it (below): a crash never mutes,
only the person does.
Only verified clean destruction permits `disarm_after_cleanup` to store the
actual unmuted preference, and so does a stop the service was asked for
(`guard_released_on_stop`, #960): SIGTERM or SIGINT ended the conversation,
cleanly or at a termination check, and then cleanup reported a fault. On
lamp-4ace at 09:40 on 2026-10-16 an ordinary restart for an install logged
"endpoint worker exit not confirmed within 500 ms" and came back muted, deaf
with nothing to show; such a stop now writes the latch as it was. A chosen
mute stays muted; a fault or a privacy exit keeps the guard. A failed initial arm opens no audio; an accepted mute
whose subsequent save fails still has the active durable guard. Persistence
failure stays visible and cannot clear the live latch.

**A run that never heard, and a fault after the stop** (#1567,
`PAI_GUARD_NEVER_LISTENED=on` on the voice, off unless set, and set by the
product unit since #4332; the first builder's decision of 18 Oct 19:00). On lamp-4ace on 18 Oct six first runs
after a restart failed and each left the lamp muted by the guard; two of
them (15:32, a capture that gave no block; 17:48, a microphone busy at its
open) had heard nothing. With the switch, two more cases release the guard,
the latch written as it was:
- **B, never listened:** the run ended in a fault, anywhere from its arming
  on (the cycle's wrapper `released_if_never_listened`), before its capture
  delivered a block and with no control input unread or unsaved (`queued`,
  `dirty`). A block delivered is any `MicrophoneFrame` the coordinator
  receives, marked (`HandControls::heard_audio`) before it is dropped or
  refused, and one sent before activation counts too (startup's
  "microphone opened before activation", `StartupEvents::microphone_spoke`):
  the microphone was open and gave audio, so that fault keeps the guard (the
  reviewer on #1592). It says once `pai-voice: the run failed before it heard
  anything (<the error>); the mute is kept as it was, not restored muted`,
  the trace gets `guard_released_never_listened`, and
  `<record>.never-listened` counts such runs in a row. While it is above 0
  the running voice's health is a warning, "the voice could not start (N
  times since it last heard anything); trying again", with the fact
  `could_not_start`, never "muted"; the run's first block ends the count.
  Each run says it as it starts, before any worker opens, so a lamp that
  keeps failing before it hears shows it on every try. The count is read
  only with the switch on, and only as a regular file of at most 16 bytes,
  so a FIFO or a large file there never holds the restore up. It is written
  to a new private file and renamed over, and removed, only where nothing or
  a regular file is: a link there is never followed.
- **A, the stop first:** a fault the conversation returned once SIGTERM or
  SIGINT had come is the stop's (`released_by_stop_first`), read as it
  returns, before any cleanup, and only with no control input queued and
  unread, as for B. When A is the release's only reason, the same is asked
  again at the release itself, after the teardown (`released_after_cleanup`):
  a press queued, or taken and unsaved, while the voice went keeps the
  guard, so it is never lost to an unmuted latch (Jarvis on #1592). A mute
  is never this; a switch that could not be read is, since the switch is
  read again at every start. The handler only sets its flag (the workspace
  allows no `unsafe`, so it keeps no time), so "before" is to within that
  return; a fault raised just before the signal and seen in the next pass
  is then the stop's too, which leaves the person's latch as it was, as a
  clean stop does (the first builder's yes, 18 Oct 20:48). The journal says
  `the run's fault came after SIGTERM; it is the stop's`. Not 08:34 on 18
  Oct: that run had no signal (the first builder, from lamp-4ace's
  journal); its leases lapsed 160 ms after it was ready.

**A switch unreadable, then the stop** (#3697, on for every lamp, no
switch). An update's round restarts pai-controls before the voice, in
startup order, so the old voice loses the privacy switch half a second
before its own stop: on lamp-06c1 at 08:33:16 on 29 Oct, Controls stopped at
.238, the run closed on `privacy switch unreadable` at .37, and the voice's
SIGTERM came at .87, while the service waited for the switch. The run's
close is no stop, so the guard stood and the lamp came back muted until a
tap. Now a run that closed on an unreadable switch, its cleanup verified
(`note_unreadable_close`), then the service's SIGTERM or SIGINT while it
waits, releases the guard, the latch written as it was
(`released_after_unreadable_stop`, `HandControls::release_after_unreadable_stop`),
only with no control input queued, or taken and unsaved, as A's release
(`release_if_still_quiet`). The journal says `the run closed on an
unreadable privacy switch before SIGTERM; the mute is kept as it was, not
restored muted`, and the trace gets `guard_released_unreadable_then_stop`.
After an update, the journal shows it in this order: lamp-update's
`switching to build N`, then pai-voice's `the run closed on an unreadable
privacy switch before SIGTERM; …`, and the next start with no `muted by the
restart guard`.
The switch is read again at every start. A wait that ends in a fault or
with no signal, a press in flight, a failed cleanup (which hides the
switch's error), and a later run that ended any other way keep the guard.

Everything else keeps the guard as before: a fault while listening without
a signal first, any fault with a control input in flight, a persistence
fault, a privacy exit, and a crash or abort.

**A sleep made while no voice ran** (#1607; it was the first builder's
accepted limit of 18 Oct 20:48). A head hold (sleep) made in the 4 s between
processes (`RestartSec=4s`) used to be dropped by the next process's touch
receiver, which takes no touch that began before it saw the source and none
older than its freshness, so after a fault A or B would have brought the lamp
back listening against the person's sleep. Now the start reads the record
(`restored_record`): its watermark (`through_us`), and its file's time, which
is when the voice before last looked for input. A release sets the file's
time to its look (`HandControls::release_if_still_quiet`), and a clean stop
(#960) to the conversation's last read of the press queue
(`HandControls::disarm_after_clean_stop`), so a head hold reached during its
teardown, which no voice read, is the next start's (the reviewer on #1632;
before, the save after the teardown was the floor and such a hold was
lost); otherwise it is the last save's write. Each is best effort, and a
hold the voice before took is refused by the watermark however early the
floor. From those it makes a one-shot window
(`pai_controls::touch_receiver::LateSleep`). A retained head **Hold asking
for Sleep**, from the same Controls session and source reader and sequence,
is then taken however old it is, and the lamp sleeps as for a fresh hold, if:
- it **began after the watermark**, so it is not one the record already
  holds;
- it was **reached (its 3 s) after that last look**, so the voice before
  never had it: a hand that came before the look and reached 3 s after it is
  taken (the reviewer on #1622);
- it was **reached before this start**, so a hold made minutes later, while
  states were refused, is not taken late;
- **no newer head event asks to wake**: a hold, then a tap, both while no
  voice ran, leaves the lamp awake, as the person's last act woke it.

The window is given to the touch receiver only once Controls' own state is
applied, so a button mute released in the same gap is taken first and never
refused behind the hold's watermark, and it is taken on the next touch state
after that. Only Sleep: a late tap (a Wake), touch or reset is never taken,
so the window can only close the microphones. With no record, or a file time
ahead of the wall clock, there is no window, as before. A sleep the voice
took and the person then woke never comes back: the sleep was saved with its
hold's watermark, the wake with the clear's, and the tap asks to wake, each
of which alone refuses it (the first builder on #1622).

**A press while a release looks and saves** (#1607, Jarvis on #1592): the
pump queues each input under the press queue's lock (`Shared::quiet`), and a
release (A's at the end of the run, B's in the cycle's wrapper) holds that
lock from its look for an input in flight through its save
(`HandControls::release_if_still_quiet`). A press that comes meanwhile waits,
and says it waited: the release then puts the guard back, so the next start
is muted whatever the press was, and the press is queued after the save. The
next start also takes it as above: a button's sleep by its watermark, a
head's sleep by the late window.

**What counts as a press** (Fourth and the reviewer on #1632), at the look and
during the save alike (`carries_press`): a head touch event, or a Controls or
touch state whose `event_sequence` moved past the last one queued (a new
mute, stop or head event in it). The last one is kept with its session: a
state from a new Controls session (Controls restarted) counts its events
from nothing, so its first mute is a press though its number is below the
old session's (Fourth on #1632). A state the full queue drops never reached
the owner, so its number is forgotten and the next state from its topic
counts as a press (the reviewer on #1632). A state the receiver refuses
(stale, or on another clock) never reaches the latch either, but its number
stays seen, so a routine copy queued after it does not count at the look.
That fails safe the same way: the next start takes a button's sleep back by
its watermark (the reviewer on #1637). Controls and the head pads each republish
their state every 100 ms with nothing new, so counting every queued input
would have kept the guard on any teardown longer than a republish, and
muted the next start with nobody having pressed. A routine state and a pet,
which never changes the mute, do not count; `nothing_in_flight` counts only
the press-carrying inputs queued and not yet taken (`Shared::pressing`).
The release sets the record's time to its look, best effort; without it
the floor is the save's own write, a moment later.

The switch stayed off on the product until a check with the owner, which
tried a 3 s head hold in the window after the EBUSY run; the product's
`pai-voice.service` sets `PAI_GUARD_NEVER_LISTENED=on` now (#4332). There is no backstop that mutes:
a lamp that cannot start cannot hear, so muting it would only bring back a
lamp muted after an update with nobody told. Tests:
`hand_controls::tests::a_run_that_heard_nothing_releases_the_guard_and_is_counted`,
`the_guard_stands_when_off_or_with_a_control_in_flight`,
`the_count_of_runs_that_could_not_start_is_read_back_or_none`,
`coordinator::tests::termination::a_cycle_that_failed_before_it_heard_releases_the_guard`,
`a_fault_after_the_stops_signal_is_the_stops`,
`the_stop_first_rule_is_off_unless_set_and_never_with_a_press_in_flight`,
`coordinator::tests::a_microphone_that_speaks_before_activation_counts_as_heard`,
`hand_controls::tests::the_count_file_is_read_only_as_a_small_regular_file`,
`the_count_is_loaded_only_with_the_switch_on`,
`a_link_where_the_count_is_kept_is_never_followed`,
`coordinator::tests::termination::a_press_during_the_stops_teardown_keeps_the_guard`,
`a_frame_or_a_spoken_startup_marks_the_run_heard`,
`hand_controls::tests::a_head_hold_made_while_no_voice_ran_puts_the_next_one_to_sleep`,
`a_hold_reached_after_the_last_look_is_taken_through_the_records_time`,
`a_hold_then_a_tap_while_no_voice_ran_leaves_the_next_one_awake`,
`the_late_window_waits_for_the_first_controls_state`,
`a_sleep_the_person_woke_from_never_comes_back_at_the_next_start`,
`a_tap_made_while_no_voice_ran_never_wakes_the_next_one`,
`the_late_window_returns_only_a_sleep_hold`,
`a_press_waits_while_a_release_looks_and_saves`,
`only_a_press_during_the_releases_save_keeps_the_guard`,
`a_new_controls_sessions_first_mute_is_a_press`,
`a_state_the_full_queue_dropped_counts_again`,
`routine_states_queued_at_the_look_do_not_keep_the_guard`,
`the_records_time_is_the_releases_look_not_its_save`,
`the_start_gives_the_records_window_to_its_controls`,
`bus_out::tests::runs_that_could_not_start_are_a_warning_never_a_mute` and
`a_run_starting_after_runs_that_could_not_start_says_the_count`.

**The guard's marker** (#960 point 2). Arming also leaves a private marker,
`<record>.restart-guard`, beside the record, written before the guard and
naming the guard record it goes with (its `clock_id` and `through_us`). A clean
release, a mute the person chose (as soon as it is taken), and a clear each
remove it, and so does a press that comes while a stop's release saves: the
record is saved muted for it, as the person's (`keep_muted_for_press`, the
reviewer on #11576). A start that finds the record muted with the marker
present, and the record as stored still the one the marker names, knows the
person chose no mute since the guard was armed, and releases it
(`released_after_power_cut`, below). A marker beside an unmuted record (a fault
between the two writes), or one that no longer names the record, is removed
(`restore_guard_marker`). **Writing** the marker is advice: failing to write
it leaves a crash's guard as a mute that stays. **Removing** it is not,
because a marker that names the record releases its mute at the next start.
So it goes as soon as a person's mute is accepted: after every
conversation, whatever its result, after revocation and before teardown
(`HandControls::mute_chosen`, from `run_inner`; `arm_active` refuses to start
muted, so a muted live latch there is the person's), and again before a muted
record is saved (`persist_muted`, `disarm_after_cleanup`), never after. The
folder is synced after the unlink, as a save is. A removal or sync that fails
is a persistence fault for this run, and the person's mute is still saved.
Across the restart that fault causes, a marker that could not be removed no
longer counts: every person's mute moves `through_us` forward, so it never
matches the guard record the marker names (the reviewer's P1 and P2 on #997).
One case is left, inherent to keeping the person's mute in the same record:
if both the removal and the save fail, the record on disk is still the
guard's and the marker still names it, so the next start releases it. The
person's mute never reached the disk in that case, which the persistence
fault says.

The marker is written with its folder synced before the guard is saved, so a
power cut soon after arming cannot leave it empty.

**Who muted it, on `voice/mute`** (#4332). Where the voice says `voice/mute`
(`PAI_HEAD_TOUCH=on` with `--controls-mute`), a mute carries `muted_by`, so
`pai-cloud`'s `mic.get` can tell the app: `sleep` for a hand's sleep, `unreadable`
for a record `load_noting` read as muted with its note (a newer build's, or a
write a cut left unfinished, `HandControls::unreadable`), and `button` for any
other mute, the person's. `restart_guard` stays in the type for older readers
and is no longer said (#9961). A mute the person chooses over an unreadable
one, or a clear, ends it. Test:
`voice_mute_says_who_muted_it`.

**A paired computer's mute** (pai-control's `listen.set false`, held on a
say socket connection: [speaking-first.md](speaking-first.md), "A computer's
mute for pai-control"; `crates/voice/src/control_mute.rs`). Only where the
voice has a mute record (`--controls-mute`): without one it is refused, "the
lamp has no software mute to hold". Each poll of the hand controls takes the
held mutes after its head events: while any holds, the observation is
`muted` (and `mute_changed` as it starts or lifts), so a conversation going
on ends as for a sleep (`SoftwareMute`, reason `software_muted`),
a cycle doesn't start, and the quiescent wait stays closed, with the muted
wait's ring and its refusals ("the lamp is muted", a computer's turn start
too), as for the person's mute. The record on disk is never written for it:
it is not the person's, and it ends with its connection. A tap on the head,
or a hand kept a second, lifts every computer's mute
(`HandControls::head_event`); it never opens the person's own. On `voice/mute` it is its own field, `control: true`, beside any
`muted_by`; alone, `muted_by` is absent. Not a `muted_by` value: the type is
closed, and an older reader would refuse the whole message. Tests:
`a_computers_mute_closes_the_microphones_without_touching_the_record`,
`a_computers_mute_and_the_persons_are_each_their_own`,
`a_hand_on_the_head_lifts_a_computers_mute_and_a_tap_the_persons`,
`a_computers_lift_never_opens_sleep`,
`a_computers_mute_keeps_the_muted_wait_closed_until_it_is_lifted`.

**The slide as the lamp's sleep and wake** (migrate-P4, #5182,
`PAI_SLIDE_WAKES`, off unless `on`, and on in the product since the lead's yes on 6 Nov). `crate::slide_wake` follows the states the
muted wait reads. A slide that closes asks the sleep a hold does
(`HandControls::slide_look`), which leaves a person's own mute. A slide that has
read open for `SETTLE_US` (1 s) asks a tap's wake (`HandControls::head_wake`), so
it clears a sleep and leaves a person's own mute,
and the next conversation says its "hm?". A slide closed again in that second
wakes nothing, and a sleep about to be woken doesn't start its name capture. A
slide first read open, or read again after it could not be read, asks nothing:
that is no person's move, so such a lamp still wants a tap. A slide first read
closed, at a start or after it could not be read, does ask the sleep. It reads only the
switch: it never grants a microphone. Tests: `slide_wake::tests`, `the_slide_*`.

**A crash or a power cut never mutes** (#4332, #9961). Pulling the plug is
how most people turn a lamp off, and lamp-220c (29 Oct) came back from one
muted by the guard, deaf until a head tap, with nothing telling the person
to tap; lamp-dbda on 22108 came back the same from a crash. A marker that
names the record as stored is a guard a crash or an earlier boot left:
before the controls are built, restore saves the record as the person left
it, listening, and removes the marker (`released_after_power_cut`, one log
line).
A matching marker means the person chose no mute since the guard was armed:
`arm_active` arms only an unmuted latch, and every mute a person makes drops
the marker before it is saved and moves `through_us` on, so a person's mute
survives a crash and a power cut. A press accepted in the last moment before
the power went or the voice crashed, before it was saved, is lost, as any
unsaved request is. The record is saved first, so a fault between the two
leaves an unmuted record beside the marker, which the next restore removes.
Tests: `a_power_cut_while_listening_starts_listening_with_no_tap`,
`a_crash_never_mutes_a_restart_of_this_boot_listens` and
`a_press_during_the_release_keeps_the_next_start_muted`.

**A power cut ends a sleep** (#9036, the first builder's 09:20, reversing
#4332's keeping of the person's mute). One rule:
**touch it, press it, or replug it, and it's back; the privacy switch is the
only thing that stays.** At a start, after the guard's release, a record still
muted from an earlier boot (a sleep, or an older build's mute) is saved listening
(`ended_by_power_cut`), so a replugged lamp comes back listening with no tap.
A restart of the same boot keeps it, and a record this build could not trust
keeps reading as muted. Only when the cut ended a sleep, never on an ordinary
boot (nor for an older build's mute, which ends unsaid), the first
conversation says one kept line, once: `pai_msgs::BACK_LINE`, "I'm back and
listening." (`tts_cache::WARM`, `TtsCache::back_line`, played through the
wake's cue path, `SpeechOrigin::WakeHum`, with its face on the ring, with or
without the head's hum, `HandControls::take_back_line`); not kept yet,
nothing. A replug with the privacy switch read closed (on Controls' state or
in the muted wait) did not open listening, so the line is dropped then and
never said later at the switch's opening; the journal says "the privacy
switch is closed: the replug's "I'm back and listening." is not said" (test:
`a_replug_with_the_switch_closed_never_says_it_is_back`). The privacy
switch is read from its line at every start, so its closed state is kept
across a replug. Journal: "a sleep of an earlier boot (a power cut) ends with
it: listening, and the lamp says it is back". **Use the privacy switch to keep
me from listening, even across a power cut.** Tests: `a_power_cut_ends_the_buttons_sleep_and_says_it_once`,
`a_power_cut_ends_a_sleep_and_says_it_once`,
`a_power_cut_keeps_an_unreadable_record_muted`,
`the_buttons_sleep_ends_at_a_power_cut_and_says_so_once_end_to_end`.

**The app's `mic.set`** is asked of `pai-gate` now, as the button and the head are (cloud.md). What
follows is the old voice's own way, until it goes.

**The app's `mic.set` clears a sleep or the software mute** (#9036, the
first builder's 09:20): `{"muted": false}` from the app, through pai-cloud,
asks the voice's say socket `{"skill":"app","listen":true}`, answered
`lifted` once asked (`say::APP_SKILL`, `ControlMutes::ask_clear`), only from
a peer in `pai-cloud.service`'s cgroup (`say::Caller::Cloud`; any other caller
is refused "skill app is asked by pai-cloud only"); the hand
controls' next poll asks the wake a tap asks, of any software mute, saved
before the latch opens. It never opens the privacy switch, which no software
clear touches, and the app still can't mute. Journal: "the app's mic.set clears the software mute". Tests:
`the_apps_mic_set_clears_a_mute_and_a_sleep`, `the_apps_mic_set_wakes_the_buttons_sleep_end_to_end`.

**No stop releases a guard's mute now** (#9961). From #4332 to #9961 a clean
stop saved a mute the guard had restored as listening
(`HandControls::release_restored_on_stop`, with a journal line naming what
kept it, #7368). Since a crash never mutes, no start restores the guard's
mute, so that release and its journal line are gone. The press a release
meets still keeps the next start muted (above). A muted record with no marker
(a marker that could not be written) stays muted at the next start, as
before, and a tap or the app clears it.
**A head tap wakes a mute, as it wakes sleep** (`Receiver::request_wake_after_fault`):
on lamp-4ace on 2026-10-16 a crash at 12:20 brought the voice up muted (the
guard's mute of that build, which no start restores now), and
with no main button and the base strip off nothing at the lamp could open it.
The tap is checked as a wake is (fresh, begun after the clear fence and the
mute, released within the event lifetime), and only makes the clear pending
for the quiescent owner to save. It needs `PAI_HEAD_TOUCH=on` too: there is
no head receiver without it. Since #9036 a tap clears a person's own mute
too, and any mute without the switch (`HandControls::head_wake_any`); a hand
kept a second still wakes only a sleep (and a guard's mute an older build saved). With `PAI_RING_ASLEEP=on` (#1025) the
wait shows the asleep face, not a dark ring.

Saves retain a private `.pending` inode while linking/renaming the replacement
and syncing file and directory. Removing the pending marker is the final
operation. Its directory sync is best effort (an error is ignored), because the
lamp images mount the root ext4 with `commit=600`: an unsynced unlink can stay
unjournaled for up to ten minutes, and lamp-06c1's unplug about 4 minutes after
a quiet save brought the marker back after an otherwise successful write
(29 Oct). The voice recovers at its next start on its own (#4332).
A `.pending` (with or without `.replacement`) that is the record's own inode,
the same `dev` and `ino`, is that finished write: the markers are removed and
the record is read as it is. Any other marker, or a marker with no record,
means the write may not have finished: the start reads as muted, says so once
in the journal, and moves the markers aside to `.<name>.pending.recovered` and
`.<name>.replacement.recovered`, so the next save, the hold that clears the
mute among them, works. Before the markers move, the muted record is written to
`.<name>.recovering`, synced and renamed over the record, so a second cut before
the voice's own save still reads muted. Only the latest marker pair is kept on
purpose: a second cut's markers overwrite the first's evidence. Loading writes,
so only the record's one owner (the voice, at its start) loads it. Before #4332 such a marker
refused every start: the voice never came back, and a person's only way out
was the 5 s RESET pinhole, a factory reset. No arbitrary storage/power-failure
guarantee is claimed. Clear saves its proposed unmuted record before changing
the live latch, then normal startup writes the active guard again. Disk sync
has no hard userspace bound and happens only outside the urgent audio loop.

The design target is **2 ms from coordinator observation to the local speaker
stop-authority send**. `hand_control_cancel` names both timestamps and the
original release separately; for a head touch, `reason` is `head_stop` and
`acquired_at_us` is Controls' qualifying acquisition.

**The head's stop (#711), from the touch to the speaker:** Controls qualifies
a touch after 20 ms of contact, at its next 5 ms acquisition; the bus and the
pump bring it to the coordinator's poll; the same cancellation sends the
speaker its stop. Measured on Third's Intel i7 Mac (macOS 26.6.2, release
build, `head_touch_bus_to_poll_latency`, ignored by default), from the touch
state and event being published on a real bus to the listener accepting it,
three runs of 100: medians 2.0, 2.1 and 1.8 ms, p95 2.7 ms in each, and a
worst of 2.9 ms in the first (the other two worsts were not kept).
The pump ticks every 2 ms. On a Linux laptop (x86-64, debug build,
18 Oct, 100 rounds), the median was 1.36 ms, p95 1.71 ms and worst
1.83 ms. An earlier run once failed to deliver
a touch within 2 s; it did not happen again in three runs, and the probe now
prints the listener's counts if it does. The 150 ms target from the touch to
silence still needs the lamp: the pad itself, the speaker worker and the
device's own buffer are not in these numbers. Injected-clock checks cover that software boundary;
GPIO recognition, bus/pump delivery, speaker processing and acoustic silence are
outside it. Measured results belong in the qualification entry, with their
machine and exact boundary, not inferred from this target.

Before enabling actions, First shadow-records one button press and both head
pads with `pai-controls serve --config deploy/lamp-4ace/controls.json --pins
deploy/lamp-4ace/controls-pins.json --record NEW_RECORD`, without `--enable`.
Correct polarity from those traces first. Then use the five operator sequences:

| Action at the lamp | Expected result |
|---|---|
| 1. During an audible answer, press/release the primary button once; repeat rapidly. | First release cuts the old answer locally; repeated delivery never restores it. No tap unmutes or starts an answer. |
| 2. Tap while waiting for an answer, then while listening/idle. | Pending/late output is abandoned. Idle Stop produces no spoken acknowledgement or new turn. |
| 3. Hold at least 2 seconds, release, then restart Voice after the mute save succeeds. | No action before release; capture closes and remains closed after restart using the same record. |
| 4. While asleep, close/open the slide, then press the button; also press with the slide closed. | The press with the slide closed wakes nothing; reopening capture requires the normal fresh privacy/startup path. With the slide open, the press wakes it. |
| 5. Pat each head pad, and repeat while muted. | Advisory `hand_pat_observed` only: no Stop, speech, mic opening or clear. |

These are First's future physical checks, not Fourth's results. The leading
board uncertainty remains head-pad polarity inferred only at rest. Body's
separate final intention boundary must use its locally safe controlled stop;
no gesture supplies raw joint targets, torque-off or clearance for a new move.
Controls emits no spoken listening cue and no feedback claims capture readiness.

## Who read the slide before

With `PAI_PRIVACY_CONTROLS` absent or `off`, the existing Voice GPIO worker
remains the physical slide reader. Selecting the new Controls producer does
not forge Voice's `PhysicalMute` restart token or grant capture. The consumer
must retain the fresh 50 ms observations, stable 60 ms unmute, verified shutdown,
new runtime identities and input-readiness checks in
[service privacy](service-privacy.md). Only one process may own chip 1 line 9;
the consumer's selected route must relinquish its direct GPIO request before
Controls can own the line.

## A touch stopped the desk

## A touch stops the desk (#7470 S3a)

With `PAI_DEVICES=on`, a desk move in flight arms a guard in the voice
([tools.md](tools.md), "`desk_stop`"): any contact with the lamp, its head or
its button, read from `controls/touch` (enabled, valid, from Controls, later
than the arming), sends `Stop` to the desk at once, once. A touch means a
person is at the lamp and wants it still; it grants nothing else, and the
touch keeps meaning what it meant to Controls too (a tap that stops the
lamp's speech still does).

## Onboarding, and a crash's mute

to hold the head. The voice declines that hold and plays no sigh, and
Expression follows the voice's word. The ring's countdown doesn't know about
onboarding: it dims under the hand and brightens at the letting go. Since
#9961 a crash never mutes: the next start finds the guard's marker naming
the record and saves the person's own mute back, listening unless they had
muted, in the same boot as after a power cut (#4332). Only the person
mutes, and the privacy switch stays the last word. So there is no guard's
mute left to clear: the tap and kept hand that cleared it (#960), its amber
pulse on the asleep face (#7224), its `warn` while the voice waits and
`PAI_RESTORED_MUTE`, which told it apart, are gone with it.

## The old voice as receiver

The opt-in Voice consumer subscribes to `controls/state` and advisory
`controls/gesture`. Body's consumer remains its owner's separate integration.
`receiver::Receiver` checks the payload, boot clock, enabled flag, monotonic
state, session and freshness, and deduplicates requests. It fences 32 retired
publisher sessions, then refuses further input until recreated with the saved
mute. This exhaustion is counted as unavailable hand input: unmuted Voice may
continue, while a muted Voice remains inhibited until restart and a fresh local
wake. Stop and a hold's sleep require both original release and publication
age below 500 ms; state must be younger than 300 ms. A heartbeat cannot renew
an old Stop or hold. `Effects::stop_requested` identifies only Stop; the legacy
combined `stop` field is the same Stop.

`Receiver::new` remains one-way. Voice explicitly uses `with_wake_clear` when
its mute record is enabled. A short press on a muted lamp asks the same pending
clear a head tap's wake does (`Effects::wake_requested`, #9036), judged before
that Stop's own fence and never while the state reads the privacy switch closed
or unknown (a state with no privacy evidence, the route off or no slide, counts
as open). The press must have begun after the current start/session/fault/gap
fence and the mute watermark, its release and publication must be fresh. A
hold never clears (#9036: it asks sleep, `Effects::sleep_asked`); retained
presses, duplicate delivery and a Controls restart never clear either. A later
press in the same snapshot as a hold cancels its sleep. Tests:
`press_wake.rs`. `prepare_clear` leaves the live latch muted; its proposed
record must be saved before `commit_clear`, synchronously with no other writer.
Voice only performs that transaction with audio workers absent.

`Receiver::pet` requires a fresh known owner and deduplicates advisory events.
Voice records `hand_pat_observed` with `action: none`; it does not speak, stop or
open input. Missing/stale Controls means no new hand gestures; otherwise healthy
Voice continues and an existing mute stays set.

## Its subscriber

`voice/src/hand_controls.rs` keeps one subscriber pump for the entire service,
including its mute cycles. It checks source `controls`, exact topic/type/kind,
JSON encoding, declared lifespan, expiry and payload; a state must name its bus
publisher's instance. Gesture publication has a separate instance, while its
payload names the state owner. A 32-entry channel uses nonblocking sends;
coordinator polling consumes at most 16 entries without bus/filesystem I/O.
Overflow, queued discontinuity and a full poll batch fence pending clear; Stop
and one-way mute remain recoverable from later retained state. The pump targets
a 2 ms tick, retries subscription errors after 250 ms, and records bounded
health counts. Final owner destruction asks it to stop and waits at most 20 ms
before detaching a thread stuck in an OS read. It is not respawned per audio
cycle. These are scheduling/resource choices, not measured physical deadlines.
