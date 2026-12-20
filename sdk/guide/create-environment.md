# Create an environment

From a fresh project directory, run `pai env new porch-light` and then
`pai env open porch-light`. The SDK remembers the source in
`environments/porch-light/` and creates your working program in `porch-light/`.
Read the source folder’s `AGENTS.md` for room parts, people, steps and goals.

Change the counter's `top` colour in `environments/porch-light/room.json`.
Save to refresh Mirror. Use `pai env parts --json` to inspect the palette.
Scene and challenge edits reload after active practice finishes. Reopen to
copy new assets. You can also add a JavaScript builder in `room/porch-light.ts`.

To remix an existing room, run `pai env new my-booth --from photo-booth`.
The new folder records the source and author. Use `--robot reachy-mini`
to target another robot by its folder ID. New rooms default to `lamp`
and local goals. The SDK can list other robots before it can simulate them.

Run `pai env check environments/porch-light --require-score` to validate the
folder and compare the examples in every variation. This runs Python with
your permissions. Only open and check code you trust. Rubrics without a judge
get playback checks only unless you request a score, in which case check fails.

Review each room builder as executable code. It runs in Mirror with access
to the simulator connection. The environment workflow runs Python examples
from pull requests on GitHub-hosted runners. Keep unreviewed contributions
off self-hosted runners.

### Verify the room in a browser

With Chrome or Chromium installed, `pai env check environments/porch-light`
opens a temporary headless browser to check that the room and expected people
appear. If Chrome is missing, local checks report that rendering was skipped.
Add `--require-render` to fail in that case. The pull request workflow uses
this flag and rebuilds Mirror from the candidate sources first.

When working from a source checkout, run `npm ci && npm run build` in
`sdk/apps/mirror` before checking rooms. The installed wheel includes the viewer.
