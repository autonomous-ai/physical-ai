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

Run `pai env new desk-bell --author "Your name"` in an empty working
directory, then `pai env check desk-bell --require-score`. The generated
folder has a starter, two examples, a scene, a card and a room builder.
The check validates the folder, renders the card, and runs both examples
with your permissions. Only run it on code you trust. It checks each
variation and compares local goals. A rubric without a configured judge
gets playback checks only. Use `--require-score` to reject a missing comparison.
Rebuild Mirror after adding a new room builder to the root environments folder.

Review each room builder as executable code. It runs in Mirror with access
to the simulator connection. The environment workflow runs Python examples
from pull requests on GitHub-hosted runners. Keep unreviewed contributions
off self-hosted runners.
