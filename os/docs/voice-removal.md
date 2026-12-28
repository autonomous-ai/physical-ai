# Retiring the old voice

For [#12992](https://github.com/autonomous-ai/physical-ai/issues/12992). The implementation of the split is in [Hearing and speaking](hear-and-speak.md). This page accounts for the references that cross the old crate boundary. To list them at any revision, run `git grep -IlE 'pai-(voice|records)'` there. Use `git ls-files '*pai-voice*' '*pai-records*'` for names that occur only in paths.

## What runs

| Place | Decision |
|---|---|
| Workspace, release list, nextest, quick tests and workflows | Remove the voice, cleaner and their private process helper. Remove the old special case for linking the voice tests and the obsolete paired-cleaner workflow. Old package strings in synthetic CI inputs exercise parsers and historical builds. |
| Services and control | Keep the tool socket. Skills, control and tasks have separate, restricted operations. Remove the general voice caller. No successor can mint a spoken yes. Remove the spoken-asks file helper. Keep the time bound and the run key that still have users. |
| Control, apps and skills | Refuse the defunct turns grant. No subscription for an app to finished turn records. The app manager takes cloud requests and the separate push operations from control. The simulator may use its own-user path. No other part inherits the voice's credentials. |
| Mind, act, eyes, body, schedule, search and IPC | Remove the retired caller from the live admission lists. Mind's notes still have a cloud sender. The camera follows the gate. The SDK switch still applies to the bridge. A past caller's name in a receipt, test or denial does not authorize it. |
| Name, world, mood, stop and thought | Use current speech lines and actual speaker playback. The old mood program was already retired. The bridge can send mood targets. The virtual lamp stands in for sound, hearing and speech. |
| Ring, self-test, volume and cloud | Light owns the ring and its diagnostics. Sound hosts volume. Reports no longer expect the cleaner. Speaker, microphone and language settings keep their existing data locations. |
| Messages, SDK, bridge and expression | Keep the released SDK names until the coordinated SDK change after 10 January. The bridge lists missing streams in `GONE` with a message for older callers. A stale bus directory can still make a subscription appear live without a writer. Neither the missing publisher nor the old talk service is restored by keeping its name. Old wire types, playback decoders, identity checks for legacy senders and replay fixtures are not replacement writers. In particular a missing care message cannot count as a new permission. |
| Factory and product | A factory test pauses the split listeners that are running and restarts those only. Hardware tools still recognize legacy images. The shared voice slice protects the new audio programs. Conflicts and hidden paths protect a mixed installation. Old comments in pinned unit bytes describe earlier builds. |

## What nobody does on this build

Five jobs of the old voice have no part of their own in Software V3. One of them is switched on and leads nowhere. Whoever wants one back has to build its answering end first.

| Job | How it stands | Whom it concerns |
|---|---|---|
| Texts typed to the lamp in the app: `chat/in`, `chat/out` | Off: `PAI_MESSAGES` is set in no unit. Turned on, `pai-cloud` tells the app at once that nothing on this lamp answers texts, as nobody listens | Nobody, until the app's chat is to reach the talk. Then `pai-mind` has to answer `chat/in` |
| The owner's desk and Hydrate bottles: `devices/ask`, `devices/answer` | Off: `PAI_DEVICES` is set in no unit. `pai-cloud` still has its half, and nobody asks it | Owners of such a desk or bottle, once it is to be asked for by voice |
| `turns.finished`, the record of each finished turn (`voice/turn_record`), for an installed app that holds `turns` | Nobody writes it. `pai-control` refuses the subscription and says that it is no longer available | Writers of apps like Lamp Doctor. `voice/heard`, `voice/said` and `voice/state` carry the words and the state, and no timings |
| The owner's yes to what an installed skill writes by itself to a linked service (a mail, an event, a comment): `skill_write_approve` on `pai-services` | **On, and nobody asks:** `PAI_SKILL_WRITES=on` in `pai-services` and `pai-skills`. The old voice alone asked for the yes. `pai-services` would take it from the app too, and `pai-cloud` never sends it. So such a write waits for a yes that can't come | Whoever has an installed skill with such a step in its `skill.toml`. A skill made by voice is a page, holds no such step and can't send anything (core-loop-m2 on #13038), which the lamp is to say as it makes one. A mail or an event somebody asks for aloud goes another way (`services/change`) and is not touched by this |
| How long an answer took, in our own reports | No longer sent | Us alone. `pai-cloud` is to get it by itself later |

Two things in other programs waited for the old voice and wait for nobody now. No person meets them, and each has an owner on #13038:

- **`PAI_MEMORY_TIERS=shadow` in `pai-memory.service`** (Builder 2). Memory writes a second copy of what it keeps, and that copy's nights wait for `tiers_sleep_take`, which the old voice alone called. No answer changes by it. Either `pai-learn` takes that call, or the switch goes.
- **The ring's record of slow passes** (Light). `pai-light.service` sets no `PAI_STALLS_DIR`, so the record goes to `/run/pai-voice`, which no unit makes any more. The light runs on, and only that record is lost.

## Existing lamps

Stop and disable the hourly records timer before retiring its service. Neither is enabled on a fresh install. The migration and rollback format still expects the old settings file. The build ships it disabled. An existing local override can remain on disk. No worker uses it on this build. Leave existing `/var/lib/pai/voice/sessions` bytes intact. They go when they are two weeks old, as the old voice had promised when it wrote them (the PM on #13038, 28 December). The hourly job that did so went with it, so nothing does it on this build. **What takes its place has to be there before a customer's lamp gets this build.**

The 21233 migration maps the former voice unit to speech. It saves the cleaner, timer and activation links for a return and skips them going forward. A return restores their files and links. Restoring a live timer in the same boot needs a separate check. Keep the unit aliases, historical hashes, reset receipts, data folders called `voice`, image manifest and fault hook paths so installed images remain recognizable. A drop-in alone cannot start a removed unit. Only an explicit factory reset uses the [reset plan](setup.md). It clears the former language marker, daily counts and speech cache as well as sessions. In a mixed installation it stops either generation of the old timer before stopping its writer. An in-place reset clears both generations of runtime reports and leaves the retired timers stopped. An upgrade does none of this clearing.

### Customer migration checks

These are release blockers to verify on an upgraded lamp. The fresh-image and standalone installer checks do not establish any of them.

1. Compare the ordinary update round with the standalone installer. A release that omits a program can skip its installed part (`update/src/round.rs`, `parts_of`). Run retirement explicitly for existing installations. Verify the old unit, binary and activation links are gone after a reboot. A systemd conflict alone does not decide which service starts.
2. Inject a failed stop or disable. The retirement loop in `update/src/install.rs` currently logs the failure and removes files anyway. Check the process, the enabled state and the next attempt. A missing unit file alone cannot demonstrate that the old process stopped.
3. On a 21233 image with an active records timer, capture both its enablement and runtime state before switching. Force a rollback before a reboot. The migration catalog excludes the retired timer from the forward set. Verify the return starts every previously active original in that same boot, including the timer. A test that supplies the timer name by hand misses a snapshot omission.
4. Check consumers of the quiet SDK names below before customers receive the update. For each, verify an equivalent publisher or agree on retirement and migration at the coordinated SDK change after 10 January. Test for actual events and replies, including timeouts. An ordinary update can finish without rebooting. Check the bridge response with an existing topic directory and no writer in the same boot.

| Names with no writer or responder on this build | What a caller can rely on |
|---|---|
| `voice/activity`, `voice/playout`, `voice/progress`, `voice/sound`, `voice/timing` | `voice/state` gives coarse speech state. Word and playback timing are missing. |
| `voice/camera_permit`, `voice/privacy`, `voice/link` | `world/state` reports privacy and mute. Never infer camera permission from silence. `robot/online` does not establish a speech provider connection. |
| `voice/decision`, `voice/exchange`, `voice/tone`, `voice/turn`, `voice/turn_record` | `voice/heard` and `voice/said` carry words. They cannot reconstruct the decision, tone, timings or complete turn. |
| Additional bridge topics `voice/sentence`, `voice/stt` and service `voice/talk` | Use `voice/line` for spoken lines. The old sentence timing and recognition stream are missing. The old service cannot answer. Use `voice/say` for speech and do not wait for a `voice/talk/done` receipt. |

See the [upgrade audit](https://github.com/autonomous-ai/physical-ai/blob/c28e7d4105/os/tools/brain-counts/talk/reads/without-the-old-voice.md), rows 3, 4, 7, 8 and 13–16. These checks do not change the updater or authorize deleting sessions.

## Historical names

The old journal readers, monitor, lab scripts, archived trials, rename tools, image profiles, model-specific installers, test fixtures, dated design pages and verification reports describe or work with earlier lamps. Their old unit names are intentional. In particular the old two-person, speaking A/B and switch-drift scripts and voice example renderer target revisions that still include the old executable. Do not use them to exercise this build. Current programs and their bus edges are listed in [the generated program pages](programs/README.md).
