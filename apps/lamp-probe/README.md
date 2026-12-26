# lamp-probe

One app that does all a person's program can do today (hear-and-speak.md
"The order", point 6), only released lampos functions, no live line. For
sim-2 to play first on today's old voice, then on the new parts with
blue's bridge.

**Name:** `lamp-probe` (sim-2's patched pai-control finds it as
`apps/lamp-probe/`; `SIM_APP=lamp-probe`).

**Phrase:** "lamp checkup" (app.json's `triggers`; also used while it
runs, for the "hear" step — say it a second time once the log shows
`ready`).

**Grants:** speak, hear, speech, camera, light, body, volume.

**Log (stdout, one line per step):** `<time> <label>: ok` or
`<time> <label>: missing, because <reason>`. Labels, in order: ready,
phrase, say, say-rephrase, hear, said, mute, camera, light, gesture.

**Run against a virtual lamp's patched app socket** (as sim-2's own
phrase test did):

```sh
SIM_APP=lamp-probe PAI_APP_SOCKET=<patched socket path> python3 -I src/probe.py
```

On a real lamp it runs installed, as `pai-app@lamp-probe.service`.

**What a person (or scene) must do:** say "lamp checkup" once to start it
(the `phrase` step), then say it again any time after `ready` (and
before `hear` would time out, 20 s) for the `hear` step. Nothing else
needs a person: say, said, mute, light and gesture are the program's own
asking; camera and the body's gesture need the parts fitted (and the
lamp not private) to pass, which sim-2 noted may be the virtual lamp's
own gap, not the program's, if 6-b shows the same.
