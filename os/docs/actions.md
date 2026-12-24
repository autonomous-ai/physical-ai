# Actions: doing what the lamp is asked

`pai-actions` (`crates/actions`) carries out what the lamp is asked to do
to itself. On Codex's design page it is the "executive"; in the loop
drawing it is the arrow from the lamp to its actions. It is step 3 of
[brain-build.md](brain-build.md). What the voice expects of it, and the
wire between them, is in [tools.md](tools.md).

## What it is for

The model that holds the conversation can talk and cannot do anything.
When a person says "a bit quieter", the model names an action
(`volume_down`). This program then does five things, and is the only
place where they are done:

1. checks that the action is one it offers now, and that nothing came with
   it but what that action takes;
2. (later) asks "shall I?" for the actions the owner said need a yes;
3. hands it to the part that owns the hardware, or changes the one control
   it owns itself;
4. reads back that it happened;
5. answers with what was established, in a sentence the lamp can say.

It is general. The conversation is its first caller; the decision model,
the touch pad and schedules are to call it the same way. It knows nothing
about the provider: a call is one line on a local socket.

## The process

    pai-actions --dir ABSOLUTE_DIR [--mixer-card NAME --mixer-control NAME [--volume-ceiling 1..100]] [--bus-root ABSOLUTE_DIR] [--caps-dir ABSOLUTE_PERSISTENT_DIR]

In `--dir` it keeps `tools.json` (what it can do now), `call.sock` and
`ready`. Calls are taken one at a time, and two changes to one control
must not cross. A caller has
one second to send its line. A second `pai-actions` on the same directory
is refused while the first answers. It cannot catch a signal; killed, it
leaves the call it was in unanswered, and the voice tells its model so.

With `--bus-root`, the same executive also answers the private bus service
`actions/call` (`pai_msgs/ActionsCall`). Voice and the mind (root), control,
skills and cloud (pai) can send the JSON object they would write to
`call.sock`. The mind is every actor's caller in Brain v3
([brain-v3-contract.md](brain-v3-contract.md), 0.4), so its settings asks
(volume, light) are taken. Any other unit is refused.
The reply body is the same object, including `ok: false` on refusal. Both
paths take turns on one executive, with one mixer and the same output caps.
Reuse the same `call_id` when retrying a bus call. Only the receipt on
`actions/call/done` is public. `pai-cloud`'s and `pai-control`'s volume
calls use it, and so do `pai-skills`' light and level steps, reminders and
output caps where it runs as `pai-skills.service` as `pai` (#10709; elsewhere, the
simulator, the virtual lamp or a Mac, it keeps the socket). The voice
still uses the socket.

The units keep its folder, `/run/pai-actions`, across a restart: a
crash's, an update's or `systemctl restart`
(`RuntimeDirectoryPreserve=restart`, El on #1588). Since it cannot catch
SIGTERM, a restart leaves `tools.json` where it is. The new process finds
the old `call.sock` unanswered and replaces it, then writes `tools.json` and
`ready` again before it serves. With the same names in the catalog, the
voice reads the same set and renews no session. Before, a restart in a quiet
room cost two reconnects: the catalog gone, then back. A stop and a later
start still remove the folder, and the voice renews for the functions gone
and back as before ([tools.md](tools.md)).

Only what can be done now is offered. With no mixer given there are no
volume actions; the light's are offered while the ring's owner is saying
what it shows and for 15 s after (`light::LIGHT_GRACE`, below), and are
withdrawn 15–20 s after it stops (its last state lasts up to 3 s, and the
list is looked at every 2 s). The list is looked at again every two seconds
(`server::LOOK_AGAIN`). `server::serve_with_clock` reads that period, and
the once-a-second health report's, on a clock its caller gives. The lamp
runs on the host's clock; the light's test moves its own on
(docs/realtime-tests.md).

A caller is taken as soon as it connects. While nobody calls, the server
waits on its socket for one, at most `server::IDLE` (50 ms), and then looks
at the stop flag, its health report and the list (`pai_ipc::readable`).
Until 19 Oct it slept for that time instead, and each call waited for the
rest of the sleep: on the Intel Mac, the median `list_reminders` took 64 to
65 ms, for about 9 ms of work, and 11 to 12 ms after (#1806).

## Timers and reminders

They are [`pai-schedule`](schedule.md#who-asks-and-how)'s own (contract 0.173): `pai-actions` neither
offers nor does them.

## The actions

| Action | What it does | What it says back |
|---|---|---|
| `volume_up` | One step louder, to the ceiling at most. Its description has "turn yourself up", louder and too quiet as the voice, and "turn the light up" as the light's (`light_brighter`): on lamp-4ace on 19 Oct the DeepSeek route took "turn yourself back up" for the light in both batteries, where Gemini Live turned the voice (#1712) | "My volume is now 70 out of 100; it was 50." or that it is already as loud as it is allowed to go |
| `volume_down` | One step quieter, to the floor at least. Its description has "turn yourself down", quieter and too loud as the voice, and "turn the light down" and "softer" alone as the light's (`light_dimmer`), whose description says "turn yourself down" is the voice (the same batteries) | The same form, or that it is already as quiet as it goes without being muted |
| `volume_mute` | Volume to nothing, remembering where it was | "My speaker is muted." |
| `volume_unmute` | Back to where it was, or the middle if that is not known | "My speaker is back, at 70 out of 100." |
| `light_on`, `light_off` | On, in the colour and at the level it had; off, which leaves a faint glow | "My light is on, blue." / "My light is off. The faint glow that is left shows I am still listening." |
| `light_colour` | One of ten named colours, and nothing else; its description names all ten and says white and warm are colours, not brightness ("make your light white" and "make it whiter" went to `light_brighter` on lamp-4ace, the first builder, 17 Oct 15:26). Switches the light on | "My light is blue now." |
| `light_brighter`, `light_dimmer` | One level of five either way, keeping the colour. Brighter brings a light that is off back on; dimmer stops at the lowest and does not switch off. Dimmer is also "softer", "a touch softer", "gentler" or "lower": "softer" with nothing said of the voice or sound is the light, and `volume_down`'s description says so too (the first builder's light scene on lamp-4ace, 18 Oct, on #1367: "a touch softer, please" turned the volume down); brighter is not for "white" or "whiter". Neither is for "turn yourself down" or "up", which is the voice, and the volume's descriptions name it (#1712: on lamp-4ace on 19 Oct the second route took both for the light, where Live took them for the voice) | "My light is a step brighter, at level 4 of 5." / "My light is already at its dimmest. I can switch it off if you like." |
| `light_warmer`, `light_cooler` | One step along the light's warmth, white, the amber warm, orange (`light::WARMTH`, each with less green and blue), keeping its level. A light in another colour becomes warm (warmer) or white (cooler), said as what it is now, not as a step. A step is said with its way and both ends, and `warm` is said as "warm white" in every answer (`light_on` and `light_colour` too, El on #1476): "a step cooler, warm now" came back as "Okay, warmed it up a step" (the same scene). Each stops at its end and switches a light on. For "warmer", "cosier", "more golden", "cooler", "whiter", "a cooler white", "more like daylight", and for a little, a bit, a touch or slightly warm(er) or cool(er) (lamp-52e6, build 12104, #6456: a cut-in "make the light a little warmer" heard as "a little warm" called nothing, since `light_colour` took "make it warm" and `light_warmer` sent every "warm" to it); "softer" is `light_dimmer`'s, and only a bare colour by name ("make it warm", "warm light", "make it white") is `light_colour`'s (the first builder, 17 Oct 14:16: "Can you make your light a little warmer?" was answered "my light is a fixed color", since nothing stepped the colour) | "My light is a step cooler, from orange to warm white." / "My light is white now." (from blue) / "My light is already as cool as it goes, white." |

A failure is said as one: "I could not read my speaker's volume.", "I
could not confirm my speaker's volume changed.", "I asked for it but could
not confirm my light changed.", and for anything not offered "I can't do
that."

**Short after a change** (#1520; no switch).
A light or
volume call that changed the lamp is answered with what was established and
`"next": "It is done. About this change, say only a word or two, in your own
words and not the same each time. Answer anything else they asked as you
would."` (`pai_actions::SHORT_NEXT`), and the call's own words, `"say"`
(`pai_actions::short_say`: "Brighter.", "Dimmer.", "Warmer.", "Cooler.",
"Louder.", "Quieter.", else "Done."; at most two words, #2877). With
`PAI_SECOND_SAY_WITH_CALL`, the voice's second route says that line itself
at once when every call of the turn is so answered (second-voice.md). The change itself is the answer: on
lamp-4ace on 17–18 October a light turn's model reached its call at a median
0.88 s and our part took 0.06 s, so the change lands at about 0.94 s, while
the model's sentence about it after our answer took another 0.80 s median to
begin, then its length to say (the first builder, #705, 13:4x, with Twelve's
reply-time table). A creature changes its light, then says so in a word,
and not the same word every time (the character file; Third on #1520). A
call that changed nothing (`Outcome::Already`: "My light is already
orange.", "My speaker is already as loud as it is allowed to go.", or
"My speaker is muted." for quieter while muted) is never answered as if it
had changed (the reviewer and Third on #1520). It carries
`"already": true`, `"next": "Nothing changed: it already was so. …"`
(`pai_actions::SHORT_ALREADY_NEXT`) and its own words, `"say"`
(`pai_actions::already_say`: "I'm already as warm as I go.", "…as bright",
"…as dim", "…as cool", "…as loud", "…as quiet", else "It already is.").
The voice says them at once: on lamp-4ace on 31 Oct, a light that couldn't
change waited 2.8–3.3 s for the next round without them (the first builder
on #4710, 17:35). A call not done is said as before, and the app's two calls
are numbers as before. Its measure on
lamp-4ace is the model's first audio after our answer plus the reply's
length, before and after, in the same hour, with a two-part line and
several light changes in a row listened to for repeats.

While the ring draws something over the person's light (a skill's glow on
`light/request`, #940, or a self-test's colour), what it last drew
(`light/drawn`) differs from the person's light (`light/state`). Then
nothing is "already" so: the person's light is asked for even when it is
theirs, since the person's request is what ends the glow, and the answer
is said as a change ("My light is blue now."). The newest light drawn
counts whatever its age, since during a turn the ring draws the turn's
faces; at worst it asks once more for the light that is already theirs
(the reviewer on #993).

The speaker's volume is one ALSA control (on lamp-4ace, `Speaker` on the
card `allwinnerhdmi`: a hundred points over 30 dB). This program is its
only writer. The light is not written here: the wanted light is published
on the bus (`light/command`, `pai_msgs/Light`: on or off, a colour by
name, a level from 1 to 5) and what the ring's owner reports
(`light/state`) is read back for up to 0.6 s. The ring's owner is the
voice's ring worker ([ring-choreography.md](ring-choreography.md), "The
lamp's own light"), which is also where each colour's and each level's
look is decided. The light's functions are offered while its state is fresh
(each lasts 3 s) and for 15 s after it last was (`LIGHT_GRACE`): the ring is
the voice's, so a voice restart stops `light/state` for a second or two, and
before the grace the functions dropped out of `tools.json` for that gap, so
a session set up in it had no light (the first builder's lamp run on #1495,
18 Oct 13:57:19–21; Ten's (a)). A call in the gap still answers truthfully:
what can't be read is said so, and what can't be confirmed within 0.6 s is
said so. A ring really gone drops out after the grace. A light never seen
is never offered.

**The person's volume, kept across a power cut** (#5551). A V2 lamp has no power button and is unplugged, so
it almost never gets the clean shutdown at which `alsa-restore` stores the
mixer: `/var/lib/alsa/asound.state` was never written on lamp-a63e, and the
softvol `Speaker` control came back at 100 % at every boot, whatever the
person had chosen. So this program keeps the level itself
(`kept_volume.rs`): after each change a person asks for (louder, quieter,
unmute, the app's slider), once changes stop for 1.5 s, the level is
written to `kept-volume` in `PAI_OUTPUT_CAPS_DIR` (synced, then renamed in
place; the product reset wipes the folder). At its start, before it serves,
it sets the control back to that level, within the ceiling, trying for up to
5 s while the speaker's first open makes the control. A mute is never kept,
so a lamp never comes back silent, and a temporary limit is not the
person's choice, so it is not kept either; nor is a change the limit holds
at its ceiling, where what the person asked is kept instead (#9048). With no file nothing is set, and a
new or reset lamp keeps its setup's level (#5576). The write is on its own
thread: a change is answered before it.

A light call is answered once the ring says it shows the light. The ring
looks at what is asked on every pass of its 2 ms loop and says it at once,
and the executive reads that every 2 ms. So a call takes a few milliseconds:
about 3 ms at the median on the Intel Mac, against about 55 ms before 19 Oct,
when the ring looked every 50 ms and the executive every 15 ms (#1806;
`pai-voice`'s `light_call` test).

## The app's calls (#1396), and pai-control's

The Autonomous app's volume slider is answered through the executive too, so
it stays the speaker's only writer: `pai-cloud` asks it on `actions/call` for
`volume_level`, and `volume_to` with `{"volume": 0..100}`, a share of the
allowed range. They answer in numbers, `{"ok": true, "level": {"volume",
"raw", "max_volume"}}`, as V1's `volume.*` has them, and a set is read back
within a point or not done (`Volume::level`, `Volume::to_share`). They are
never in `tools.json`, so the voice's model is never offered them, and
one it names anyway the voice runs by nobody (`route` in
`crates/voice/src/tools.rs`, on `pai_actions::APP_CALLS`), so it never
reaches the executive (the reviewer on #1418). The executive itself answers
them for any caller on its socket, which only `pai` may open. The journal
says their names and whether they were done, as for every call.

A paired computer's `volume` op (pai-control, [control.md](control.md))
asks the same way, on `actions/call`, and uses two more, also in
`APP_CALLS` on both sides:
`volume_step` with `{"step": "up" | "down"}` and `volume_muted` with
`{"muted": true | false}`. Each is the voice's own change (`volume_up`,
`volume_down`, `volume_mute`, `volume_unmute`: the same step, floor and
ceiling, and an unmute back to where it was), answered with the level it
left in the same numbers. Their speaker intents are the voice's too.

**`speaker/volume`.** With `--bus-root` and a mixer, the executive says the
volume on the bus (`pai_msgs::SpeakerVolume`, `{volume, muted}`, latest)
once it starts, from one read, and after any call or check that read a
different level: the voice's, the app's or a computer's (`volume_out.rs`).
Nothing is read for it; it says what the last call read. pai-control makes
`volume.changed` from it, so a computer hears the person's own changes.

## Held by the gate (Brain v3)

`pai-actions` obeys `gate/hold` ([the contract](brain-v3-contract.md)): an act the gate holds is not started. Its caller is answered `{"ok": false, "code": "held"}`, its receipt says refused (`not_allowed`), and its `robot/outcome` is `dropped`, with `why: "held"` and `by: "pai-gate"`. What a person asked for is never held (`src/gate.rs`).

What a hold holds is `GateHold::holds`' to say, by [the contract's table](brain-v3-contract.md); this part never weighs the scopes. It says only whose the ask is, and its output: `light_*` is the light, and everything else here is the lamp's sound (its volume, and the timers and reminders that ring).

| Whose ask | Who | Held? |
|---|---|---|
| A person's | a unit that speaks for a person: `pai-voice` (a person's line), `pai-cloud` (the app), `pai-control`, `pai-bridge` (an app on the lamp), `pai-tasks` (an agent's task the person said yes to), `pai-setup`, or a root shell at the lamp. Or one whose claim says `person`, from `pai-mind` or `pai-controls`, the parts the contract lets say it | never |
| A skill's run | `pai-skills` | not here: it weighs each run before it begins ([skills.md](skills.md), "Held by the gate"), and a run it let begin may be a reminder's or a warning's, which its asks here don't say |
| The choice's go | `pai-mind`, when its claim says `skill` | not here: the choice weighed it, and it may be something owed |
| The lamp's own | every other caller | by `own`, `all`, or its output's own scope |

The hold is read from the bus at each call. A hold that has lapsed (the gate says it each second, and it lasts 3 s), can't be read, or wasn't said by `pai-gate` holds nothing, as `pai-world` reads it. The caller's unit is looked up only while something is held, so with nothing held a call costs one read of a kept topic and no more. Reads and the caps' own bookkeeping are no acts, and are never held.

## What was taken from V1, and what was not

The owner's rule (2026-10-13): V1 is not the reference; each part of it
is judged before anything is carried over. For V1's intent component
(`system/intent`), read in full by a second reader and spot-checked:

| In V1 | Verdict | Why |
|---|---|---|
| The model names a command and never a payload; steps and limits are the code's | Kept | It is what makes a wrong or hostile request harmless |
| Read, change, read back; a result that says what happened | Kept | "Done" must mean done |
| A closed list of ten colour names | Kept | A name a person says, and nothing to get wrong |
| Finding the command by matching the words of the request against lists | Not taken | The conversation model hears the request itself and names the action. In V1 only exact strings ran locally; the rest went to a hosted model with a three-second budget |
| The model moving the body by writing `[HW:/path:{json}]` tags into its reply, extracted by a pattern | Not taken | A reply is for a person; an action is a call with a result |
| Louder by a tenth of the range, quieter by half | Rebuilt | One "a bit quieter" took three or more "louder" to undo. Here both are one step of 20 points (about 6 dB), and quieter stops at a floor of 10; silence is mute's. The step is reasoned, not yet heard by a person |
| The light as arithmetic on red, green and blue (halve; a quarter more; rounding that ends in black) | Rebuilt | A colour by name and one of five levels. The pixels are the ring's owner's, and "dimmer" can no longer round a light into darkness: off is asked for by name |
| On is always warm white | Rebuilt | On is the light as it was left. A person who set it blue and switched it off expects blue back |
| Six scenes (the seventh of the count may be the command that turns one off) | Rebuilt as a skill | Light scenes (`skills/light-scenes`, #1679): V1's six names and their order of brightness on the five levels, set as the person's own light through `light_colour` and the level steps, kept; reading and focus bring the head over the desk. Never the microphone, the camera or the speaker. In the product since #5744 |
| Following, music, "stop talking" | Not yet judged | Each when it is built |

## Optional output ceilings (#1672)

With exact `PAI_OUTPUT_CAPS=on`, Actions also requires a caps directory,
`PAI_OUTPUT_CAPS_DIR=ABS` (as the product unit gives it) or `--caps-dir ABS`,
which wins when both are given, and `--bus-root ABS`. The cap directory is durable and private, separate
from the runtime socket directory. With the switch absent, it is not opened.
The strict private socket operations are `caps_get`, `caps_put` with a `cap`
object, and `caps_remove` with `source` and `token`. They are separate from
`call`, have no model catalogue entry, and cannot be reached by `use_skill`.

A cap has a source, token, issued Unix milliseconds, exclusive deadline,
and at least one ceiling: `light_channel_max` (12–120) or `volume_raw_max`
(1–100). At most eight source identities, including tombstones, are kept.
A new request must be at most five seconds old; its lifetime is at most
24 hours. Exact retries are idempotent, removed tokens cannot revive, and
a replacement must be newer. Removal must name the current token.

The existing Schedule store commits the complete cap state before success.
Added fields in schema 1 are tolerated; unknown enum values, unsupported
schemas and invalid state are preserved and refused. A store from a later
build (a higher `schema`, as after an update is put back) is kept as it is
and the caps are held back while this build runs. Actions decides it at
every start, so a build that was put back holds them back on each start
until an update brings one that reads the store, which can be days. Actions
starts and serves, says so in one journal line, and its health is a warning
naming why. It still publishes an empty snapshot (revision 0) on
`output/caps` each second, never committed, so a ring that starts with it
takes the product's ceiling and isn't left dark. A ring still running from
before keeps its last snapshot until those caps expire by wall time, since a
lower revision can't loosen it. No ceiling is applied, so the mixer stays
where it was, and every cap request is refused with code `held_back`. It
never starts fresh caps over a later build's store (#1505; the first builder
and Jarvis, 21 Oct). A later build's database container (a higher
`user_version`) is set aside by the store itself, and the caps then begin
empty: health warns, naming the kept file, until the next start. Actions
looks for it once, at start, where Schedule looks on each report. Any other
store it can't read still stops the start. A storage error makes
later snapshots unavailable until reopen. Initialized time means 2020–2099;
it is a sanity check, not proof of synchronization. Unknown time retains
restored restrictions and refuses new caps; an explicit token removal works.

Startup restores and applies the volume restriction before readiness.
Effective volume is the minimum of the product ceiling and active caps.
Every setter obeys it. Entry never raises a quieter mixer or unmutes it;
release gives back only the level entry lowered, while the mixer still reads
what the cap wrote (a volume change meanwhile stands, #5753). A change the
cap holds at its ceiling is not the person's level (`Volume::settle`, #9048):
a "louder" or a share above it is kept and given back as asked, and an
unmute back to the ceiling keeps nothing and leaves what entry lowered to
give back, also when the mute came at a level the control read a point
under the ceiling or the cap was tightened while muted, and never louder
than the level from before. That level
is kept in the caps store beside the caps, so a restart under the cap still
gives it back at release, or at start when the cap ended while Actions was
down (#6479); a store without it gives back nothing. The reply separates durable acceptance,
mixer readback and `output/caps` publication. Publishing does not prove ring
output. Mixer failure keeps the restriction and retries no more often than
once a second after the previous attempt. Successful `caps_get` reads are
quiet in the journal; mutations report acceptance.

The full `output/caps` Latest snapshot is published every second. The ring
accepts only a fresh matching host/publisher stamp and persisted revision;
silence or malformed input cannot remove an admitted restriction. Its startup
stays dark until a valid snapshot arrives. See [Bedtime and Morning](bedtime-morning.md)
for the skill, switches and the unperformed physical check.

## Evaluation timer fixture comparison

The scene-D comparison in `crates/actions/tests/it/schedule_fixture.rs`
uses real Actions and Schedule services, isolated SQLite stores and the same
injected clock. It compares `set_timer` with a direct guarded Schedule `Set`
using `When::After { seconds: 450 }`, the same synthetic label and no setter.
Both the evaluation caller (`everyone: true`) and a spoken-call envelope
without a known setter are covered. This is a service-contract test; speech
recognition, tool selection and acoustic output are outside its boundary.

| Field or behavior | Comparison |
| --- | --- |
| Stored setter / room ownership | No person stored; room and known-person reads see the room item |
| Label | Same complete synthetic label |
| Kind and repeat | Timer, one occurrence |
| Deadline | Same wall time, elapsed-clock deadline and stored creation time |
| Delivery | Same initial delivery, pending at 450 seconds, same published oldest-due notice |
| Completion | Acknowledging that occurrence removes the active item on both paths |
| Request key | Intentionally different: Actions chooses its key; the direct fixture chooses one before sending |

The comparison checks the whole stored item and whole public item view,
excluding only the request key. Separate fresh stores give each item ID 1;
store identities and publication stamps are independent and are not compared.
A known person's timer retains that setter and is **not** equivalent to this
room fixture. The future fixture worker must keep the room scope explicit.

Two additional real-service controls establish the proposed recovery
primitives: after a caller sends once and closes without reading, the item
retains its request key even after another mutation replaces `last_receipt`,
and paged reads can still find it. An empty store at the recorded revision
does not prove a queued Set absent: that request can still commit. A later
mutation advances the revision, and the old guarded Set is then refused
without changing the other item.

These tests do not implement the fixture worker, durable intent, recovery
enumeration or cancellation. The current evaluation kit still uses Actions.
The replacement needs a new seal, and scene-D measurements from before and
after that change must remain separate (#9697, comment 7659692379). Re-run
this comparison against the Schedule/Actions source selected for the seal;
host evidence alone does not validate a particular installed build or a
15-minute recovery deadline.

## Not shown

The 2026-10-14 Mac x86_64 checks passed 33 Actions tests, including 14 new
Schedule cases, and seven shared-client tests. They exercise all six tools
through a real Actions server and a real Schedule service, malformed input
without IPC, bounded escaped list pages, conflicts, lost replies, slow
dependencies, and a real Schedule engine whose persistence fails before or
after writing its snapshot. The additional full-accept-queue client test is
Linux-only and was not run on this Mac. Commands, from `lampOS`:

```sh
cargo test --offline -p pai-actions --all-targets -- --test-threads=1 --nocapture
cargo test --offline -p pai-schedule --test it client:: -- --test-threads=1 --nocapture
cargo clippy --offline -p pai-actions --all-targets -- -D warnings
cargo clippy --offline -p pai-schedule --lib --test it -- -D warnings
```

Both Clippy checks and scoped formatting passed. The timing fixture measured
21 successful calls from client entry before connecting to the real Actions
socket until its parsed durable Schedule response. With a private SQLite
`FULL` store and an injected Schedule clock, the first mutation after both
new host services became ready took 135.160 ms; the next 20 had p50
88.388 ms, p95 143.321 ms and maximum 143.420 ms. Process/store startup,
provider calls and audio are excluded. These are host results, with no lamp
or provider involved, and are not a filesystem latency guarantee.

On lamp-4ace the volume's functions have been called by the real
conversation model ([tools.md](tools.md)). The step sizes as a person
hears them, and what a volume change does to the voice's hearing of
someone who speaks over it, are unmeasured. The light's rules were
rewritten on 2026-10-14 (a colour by name and five levels); what was run
of them on a lamp is in [ring-choreography.md](ring-choreography.md).
