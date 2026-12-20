# Create an environment

From a fresh project directory, run `pai env new porch-light` and then
`pai env open porch-light`. The SDK remembers the source in
`environments/porch-light/` and creates your working program in `porch-light/`.
Read the source folder’s `AGENTS.md` for room parts, people, steps and goals.

Change the wood colour in `environments/porch-light/room/porch-light.ts`.
Save to refresh Mirror. Scene and challenge changes reload too, after any
active practice finishes. The room runs in your browser as JavaScript with
Three.js supplied by Mirror. Keep the .ts file free of TypeScript-only syntax.
You need no Node installation or viewer rebuild. Reopen to copy new assets.

Run `pai env check environments/porch-light --require-score` to validate the
folder and compare the examples in every variation. This runs Python with
your permissions. Only open and check code you trust. Rubrics without a judge
get playback checks only unless you request a score, in which case check fails.

Review each room builder as executable code. It runs in Mirror with access
to the simulator connection. The environment workflow runs Python examples
from pull requests on GitHub-hosted runners. Keep unreviewed contributions
off self-hosted runners.
