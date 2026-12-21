# Practice in a local environment

Use an SDK release that includes `pai env`. In a virtual environment with
zsh or bash, refresh the shell’s command cache after installation.

```sh
python -m pip install -U physical-ai-sdk
hash -r
pai env ls
```

If `pai env` says `invalid choice: env`, an older `pai` may come first on
your PATH. Run `type pai` to see which command your shell found, then
`hash -r` and `type pai` again. If the older installation is the one you
intend to use, run `python -m pip install -U physical-ai-sdk` in its environment.

Choose a name from the catalog. For example, run `pai env open photo-booth` from a directory where you want a new folder.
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

Each environment names a robot by its folder ID under `robots/`. Use
`pai env ls --kind lamp` to filter the catalog. The SDK lists all robot
types and currently simulates `lamp`. The JSON listing includes `robot`
and `scored_by`. The latter identifies the scoring rule, currently `judge`
for official scoring or `goals` for local practice.
