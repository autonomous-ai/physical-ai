# `pai-actions` is gone

Until 25 December 2026 one program, `pai-actions`, changed the lamp's volume, its light, and its timers
and reminders. Now each is changed by the program that owns it, and one program asks them:

| What | Who changes it | Asked by `pai-act` on |
|---|---|---|
| the speaker's volume, the level it keeps, the night's limits | `pai-voice` ([volume.md](volume.md)) | `volume/call` |
| the light | `pai-light` ([light.md](light.md)) | `light/call` |
| timers and reminders | `pai-schedule` ([schedule.md](schedule.md)) | `schedule/call` |

The mind, the voice, a skill, the app and a computer ask `pai-act` for a change on `act/ask`
([act.md](act.md)). A name nobody has is refused there: `unknown_function`, with "I can't do that." as its words.

- **A lamp that has it:** an update stops `pai-actions`, takes its unit and its program away
  (`crates/update/src/install.rs`, `RETIRED`), and leaves what it kept: the level and the night's limits are
  `pai-voice`'s in the same place.
- **A program written with the developer kit** still calls `actions/call` and `actions/tools`. The kit's bridge
  answers both from the programs above (`sdk/bridge/src/services.rs`).
- **Older pages** that name `pai-actions`' code, tests or journal tell what was so at their date.
