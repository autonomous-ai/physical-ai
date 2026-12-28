# The speaker's volume

`pai-voice` owns it: a thread of the voice serves the private service `volume/call`, and it is the only writer of the speaker's control (contract 0.174). The code is the crate `pai-volume`; the voice starts it in `crates/voice/src/volume.rs`. A run of it that fails is said in the journal and begun again after 2 s, and the voice goes on meanwhile. `pai-sound` starts the same thread in the same way (`crates/sound/src/volume.rs`, contract 0.266) once it has the speaker in the voice's place.

## Who asks, and how

| Who | Asks | On |
|---|---|---|
| The talk (`pai-mind`) and the voice's own tools | `volume_up`, `volume_down`, `volume_mute`, `volume_unmute` | `act/ask` |
| The app, through `pai-cloud` | `volume_to` with `{"volume": 0..100}` | `act/ask` |
| A paired computer, through `pai-control` | `volume_to`, `volume_step` with `{"step": "up" \| "down"}`, `volume_muted` with `{"muted": true \| false}` | `act/ask` |
| `pai-cloud`, to show the level | `volume_level`: a read, no act | `volume/call` |
| A developer's program, through `pai-bridge` | any change, as an app asks it | `act/ask` |
| `pai-bridge`, the level | `volume_level`, and nothing else | `volume/call` |
| `pai-skills`, the night's limits | `caps_get`, `caps_put`, `caps_remove` | `volume/call` |

- **A change is taken from `pai-act` alone.** It gives the change its turn and weighs what holds the lamp, and the volume then does it. Each change ends with one end on `act/progress` under its ask's id.
- **Nothing is tried again.** The level is read before a change and after it, and the answer is what was read.
- The callers use one helper, `pai_ipc::act_ask`. It keeps apart "not asked", "the part said no" and "asked, and nobody confirmed".

## What the talk may ask

| Function | What it does | What the lamp may say |
|---|---|---|
| `volume_up` | One step louder, to the ceiling at most. Its description has "turn yourself up", louder and too quiet as the voice, and "turn the light up" as the light's (`light_brighter`): on lamp-4ace on 19 Oct the DeepSeek route took "turn yourself back up" for the light in both batteries, where Gemini Live turned the voice (#1712) | "My volume is now 70 out of 100; it was 50." or that it is already as loud as it is allowed to go |
| `volume_down` | One step quieter, to the floor at least. Its description has "turn yourself down", quieter and too loud as the voice, and "turn the light down" and "softer" alone as the light's (`light_dimmer`), whose description says "turn yourself down" is the voice (the same batteries) | The same form, or that it is already as quiet as it goes without being muted |
| `volume_mute` | Volume to nothing, remembering where it was | "My speaker is muted." |
| `volume_unmute` | Back to where it was, or the middle if that is not known | "My speaker is back, at 70 out of 100." |

`volume_level`, `volume_to`, `volume_step` and `volume_muted` are never offered to the model. They answer in numbers, `{"ok": true, "result": {"level": {"volume", "raw", "max_volume"}}}`, and a set that isn't read back within a point is not done.

The model is offered the volume as one of the lamp's settings (`set_setting {name: volume, value}`, contract 0.167): `louder`, `quieter`, `mute`, `unmute` or a level from 0 to 100. `pai-act` asks it on `volume/call` too, and it answers `{"ok": true, "result": {"name": "volume", "value", "already"?, "was"?}}`: the volume now, and whether it was that before, or what it was, so that "put it back to where it was" has its number. Its end on `act/progress` is `set_setting.volume`.

## The control

One ALSA control: on the product, `Speaker` on the card `allwinnerhdmi`, a hundred points over 30 dB. `PAI_MIXER_CARD` and `PAI_MIXER_CONTROL` name it. A robot whose unit names neither them nor `PAI_OUTPUT_CAPS_DIR` has no volume thread.

**The person's volume, kept across a power cut** (#5551). A V2 lamp has no power button and is unplugged, so
it almost never gets the clean shutdown at which `alsa-restore` stores the
mixer: `/var/lib/alsa/asound.state` was never written on lamp-a63e, and the
softvol `Speaker` control came back at 100 % at every boot, whatever the
person had chosen. So the volume keeps the level itself
(`kept_volume.rs`): after each change a person asks for (louder, quieter,
unmute, the app's slider), once changes stop for 1.5 s, the level is
written to `kept-volume` in `PAI_OUTPUT_CAPS_DIR` (synced, then renamed in
place; the product reset wipes the folder). At its start it sets
the control back to that level, within the ceiling, and tries again until the
speaker's first open has made the control; calls are answered meanwhile. A
temporary limit is not the person's choice, so it is not kept; nor is the cap's own level (#9048). With no file nothing is set, and a
new or reset lamp keeps its setup's level (#5576). The write is on its own
thread: a change is answered before it.

**A person's mute is kept too.** It is written to `kept-mute`, beside the level, before it is answered, with the level their unmute goes back to. A restart sets it back, so nothing but the person undoes it. The file goes once they unmute or turn the volume up. A build from before 0.174 doesn't read this file and starts at the kept level.

**A warning is said at the top of the control** (`loud.rs`, contract [0.529](contract/0.529.md)), whatever volume was set, at night
too, and never through a mute. The control raises all that sounds, so `pai-sound` lets everything else fall silent first, raises
it, plays the warning, puts it back and only then goes on. It is no change of the volume: whoever reads or changes it is told the
person's own level meanwhile, and what they choose meanwhile holds afterwards. A mute is silent at once. The person's level is
noted in `volume-under-a-warning`, beside `kept-volume`, before the control goes up, so a program that dies in the middle of
a warning puts it back at its next start, before anything sounds. If the raise fails, the warning is said at the level there is.
Only a skill's warning goes to the top, which is Smoky air's. A danger the thinking names by itself (a pan it sees) is said at once and
into any talk, but at the volume that was set: the judge that lets it through takes a film's fire for one in the room (12 of 12 on
28 Dec 2026).

## What others read

- **`speaker/volume`** (`pai_msgs::SpeakerVolume`, `{volume, muted}`, latest): from one read at the start, and after any call that read a different level. pai-control makes `volume.changed` from it.
- **`speaker/state`** and **`output/caps`**: as before 0.174, with `volume` as their source.

## The night's limits (#1672, #5753)

With exact `PAI_OUTPUT_CAPS=on`, the volume also requires its durable folder,
`PAI_OUTPUT_CAPS_DIR=ABS`, as the product unit gives it. With the switch
absent, the limits' store is not opened. `pai-skills` asks for them on
`volume/call`: `caps_get`, `caps_put` with a `cap` object, and `caps_remove`
with `source` and `token`. They have no model catalogue entry, and
`use_skill` can't reach them.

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
and the caps are held back while this build runs. The volume decides it at
every start, so a build that was put back holds them back on each start
until an update brings one that reads the store, which can be days. It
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
empty: health warns, naming the kept file, until the next start. It
looks for it once, at start, where Schedule looks on each report. Any other
store it can't read still stops the start. A storage error makes
later snapshots unavailable until reopen. Initialized time means 2020–2099;
it is a sanity check, not proof of synchronization. Unknown time retains
restored restrictions and refuses new caps; an explicit token removal works.

The ceiling is put on the speaker's own control, so it holds for all that sounds. **It is there for what the lamp does by itself,
and not against a person.** Who asks for more than it allows, "louder" or the app's slider, gets that at once, and it holds the
volume no longer that night: kept in the store beside the cap, told no more on `output/caps`, and `caps_get` still has it, so
nobody puts it anew. **What somebody asks for while a cap stands is for that time, louder and quieter alike:** as the cap
ends, the level from before it comes back, also after a restart in between. Only by day is a level kept as theirs. The next
night's cap holds again. A light ceiling in the same cap stays.

The volume is told in the same range by day and by night: under the ceiling of 35 it is 35 of 100. The talk is told beside it
which skill keeps it low, until when, and that somebody who asks for louder gets it, from `output/caps`, while it holds.

Startup restores and applies the volume restriction before readiness.
Effective volume is the minimum of the product ceiling and active caps.
Entry never raises a quieter mixer or unmutes it;
release gives back the level from before the cap, while the mixer still reads
what the volume last wrote. An
unmute back to the ceiling keeps nothing and leaves what entry lowered to
give back, also when the mute came at a level the control read a point
under the ceiling or the cap was tightened while muted, and never louder
than the level from before. That level
is kept in the caps store beside the caps, so a restart under the cap still
gives it back at release, or at start when the cap ended while the voice was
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

## Against V1, and what isn't measured

| V1's | Here | Why |
|---|---|---|
| Louder by a tenth of the range, quieter by half | Rebuilt | One "a bit quieter" took three or more "louder" to undo. Here both are one step of 20 points (about 6 dB), and quieter stops at a floor of 10; silence is mute's. The step is reasoned, not yet heard by a person |

The stop at `pai-act` costs well under a millisecond: from the ask to the
answer, a change took 0.4 ms asked of the volume itself and 0.9 ms through
`pai-act` (medians of 300 each; the worst 1.6 and 4.0 ms), in an unoptimised
build on a busy Mac with a made-up mixer. The real mixer's own time, the same
on both roads, and a lamp are not in it.

On lamp-4ace the volume's functions have been called by the real
conversation model ([tools.md](tools.md)). The step sizes as a person
hears them, and what a volume change does to the voice's hearing of
someone who speaks over it, are unmeasured.
