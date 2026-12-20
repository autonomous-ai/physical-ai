# PhysicalAI developer kit

[Set up your robot](../README.md#set-up-your-robot) with a simulator or a real robot.
Then [write your first program](../README.md#write-your-first-program) in the terminal, Python or JavaScript.

<a id="1-set-up"></a>
<a id="set-up-5-minutes"></a>

## Install a specific release

In a [Python 3.10+ virtual environment](guide/python-setup.md), install the [published kit](CHANGELOG.md).
Use a separate environment if you already have another package named `pai`.

```sh
pip install physical-ai-sdk==0.1.113rc8
```

Use a trusted network. The bridge starts automatically after setup, so anyone on that network can control the robot. Replace the example below with your robot’s name.

<!-- checked: read-only -->
```sh
export ROBOT=lamp-1a2b.local
pai find
```

## Build with the kit

- [CLI](guide/cli.md) · [Python](python/README.md) · [JavaScript](js/README.md) · [Coding agents](AGENTS.md)
- [Key concepts](../README.md#key-concepts) · [Tutorials](../README.md#tutorials) · [Project ideas](guide/ideas.md)
- <a id="part-2-physical-skills"></a>[Physical Skills](../README.md#part-2-physical-skills) · <a id="part-4-build-full-programs"></a>[Full programs](../README.md#part-4-build-full-programs) · [Deployment](../README.md#deploy-on-your-robot)
- [Topics and services](reference/) · [Wire protocol](reference/wire.md)

## Practice in a local environment

Run `pai env ls` for the catalog that ships with your SDK. Choose a name, then
run `pai env open photo-booth` from a directory where you want a new folder.
Read `photo-booth/PROBLEM.md`, edit `main.py` there and run `pai env test`
inside that folder. This runs your program with your local permissions.
Use `--variation 1` to select the second scenario where available, or
`--speed 4` for faster practice. Stop the simulator with `pai sim stop`.

Listing works offline. The first open fetches the selected starter, public
practice data and room assets from the SDK's pinned Git revision. The SDK
checks their SHA-256 hashes and reuses verified files under
`$XDG_CACHE_HOME/physical-ai/environments` (by default under `~/.cache`).
Reopening preserves your program and edited guide. An editable checkout uses
its own root `environments/`. Developers can set `PAI_ENVIRONMENTS` to an
absolute directory to try another set of local folders.

### Create an environment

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
