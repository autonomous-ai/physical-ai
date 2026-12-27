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
| Messages, SDK, bridge and expression | The SDK explains retired topics instead of offering them. Old wire types, playback decoders, identity checks for legacy senders and replay fixtures are not replacement writers. In particular a missing care message cannot count as a new permission. |
| Factory and product | A factory test pauses the split listeners that are running and restarts those only. Hardware tools still recognize legacy images. The shared voice slice protects the new audio programs. Conflicts and hidden paths protect a mixed installation. Old comments in pinned unit bytes describe earlier builds. |

## Existing lamps

Stop and disable the hourly records timer before retiring its service. Neither is enabled on a fresh install. Keep the old settings file for migration and retain the same bounded, atomic settings writes. Leave existing `/var/lib/pai/voice/sessions` bytes intact. Before shipping to customers, decide how to request and honor explicit owner consent to delete those diagnostics. Silence keeps them.

The 21233 migration maps the former voice unit to speech. It saves the cleaner, timer and activation links for a return and skips them going forward. A return restores them with the other originals. Keep the unit aliases, historical hashes, reset receipts, data folders called `voice`, image manifest and fault hook paths so installed images remain recognizable. A drop-in alone cannot start a removed unit. An explicit factory reset has its own reviewed plan.

## Historical names

The old journal readers, monitor, lab scripts, archived trials, rename tools, image profiles, model-specific installers, test fixtures, dated design pages and verification reports describe or work with earlier lamps. Their old unit names are intentional. In particular the old two-person, speaking A/B and switch-drift scripts and voice example renderer target revisions that still include the old executable. Do not use them to exercise this build. Current programs and their bus edges are listed in [the generated program pages](programs/README.md).
