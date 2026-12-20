# Robot environments

Start with a simulated lamp in a photo booth.

Use Python 3.10 or newer in a fresh virtual environment and an SDK release that includes `pai env`.

```sh
python -m pip install -U physical-ai-sdk Pillow
pai env ls
pai env open photo-booth
cd photo-booth
pai env test
```

Watch the countdown in the browser. Read `PROBLEM.md`, edit `main.py`, then run
`pai env test` again. Try getting everyone in the frame before the flash.

**Submit for a score.** In a folder marked `[scored]`, review the files you’ll upload,
then run `pai login --site` and `pai env submit`. Local practice needs no account.

**Make your own.** Run `pai sim stop`, then `cd ..`. Create a working example with
`pai env new desk-bell --directory environments` and try `pai env check environments/desk-bell`.

## Practice locally

Run `pai env open photo-booth` again from the parent directory to reconnect without replacing your
edits. Use `--no-open` for a printed link. A separate background simulator
must finish first. Test runs your local Python program with your permissions
and sets `ROBOT` to the local simulator. Review unfamiliar code before testing.
Use `pai env test --speed 2` for a quicker look. Simulated speech and moves
follow playback speed. Speaker audio and Python's `time.sleep` use real time.

## Make your own environment

1. From the SDK repository root, run `python -m pip install -e sdk/python Pillow` and `pai env new parcel-window --author "Your name"`.
2. In `environments/parcel-window/`, edit `scene.json` for people and places, `room/parcel-window.ts` for 3D objects and `challenge.json` for the problem, steps and goals.
3. Edit `starter/main.py`, `examples/good.py` and `examples/weak.py`, then run `pai env check environments/parcel-window --require-score` from the root.
4. Build the viewer with `(cd sdk/apps/mirror && npm ci && npm run build)`, then run `export PAI_ENVIRONMENTS="$PWD/environments"` and `pai env open parcel-window`.
5. Run `cd parcel-window && pai env test` to watch the starter. Try `pai env test --variation 1` if you added a second case, then `pai sim stop`.

## One directory per environment

The table describes the source folders in this repository. A pip install gives you
the viewer and downloads the files needed to run a scenario. To try the examples,
get them from this repository and save a copy of your own `main.py` first.

**Review code before you run it.** Room builders are executable TypeScript.
They run in the viewer with access to the simulator. The checker runs Python
examples with your local permissions.

Use [photo-booth](photo-booth/) as the reference. Put one directory under
`environments/` at the repository root. Its name uses lowercase letters,
digits and single hyphens between words. Use UTF-8 throughout.

| Path | Contents |
| --- | --- |
| [environment.json](photo-booth/environment.json) | `name` matches the folder, `title` labels it, `teaser` describes the task, `author` credits its creator and `version` is a semantic version. |
| `environment.json` → `robot` | Folder ID under [`robots/`](../robots/). All current environments use `"lamp"`, the first robot supported by the simulator. The field lets future environments target other robots. |
| `environment.json` → `scored_by` | Use `"judge"` for official scoring against a rubric or `"goals"` for local practice goals. The format leaves room for future rules such as fastest time. |
| [scene.json](photo-booth/scene.json) | Complete `pai sim` scene with `scene` set to 1, matching `name`, a `title`, the full `place` and an array of public `moments` (usually empty). Include all people, spots and place overrides here. |
| [challenge.json](photo-booth/challenge.json) | One job with `room` equal to the slug, `starter` set to `starter/`, default `facts` and an ordered `practice` array. Each entry contains a problem, a simulator moment and public scoring criteria (`name`, `say`, `points`) or local practice goals. |
| [room/](photo-booth/room/) | `<name>.ts` exports `build(ctx)` using the viewer's shared `./index` types and `./kit`. Keep art alongside it and prefix asset names with the slug. Use `/mirror/rooms/<filename>` in the viewer. |
| [starter/](photo-booth/starter/) | A runnable `main.py` and optional `facts.json`. Programs connect with `pai.connect()` and can read current facts with `pai.latest("sim/facts")`. |
| [NOTES.md](photo-booth/NOTES.md) | Optional practice tips included in the generated `PROBLEM.md`. |
| [examples/](photo-booth/examples/) | `good.py` and `weak.py` illustrate contrasting approaches. Try one in place of your working `main.py`. |
| [picture.jpg](photo-booth/picture.jpg) | Card image. Use this relative path for the challenge picture. |
| `voices/` | Optional recorded lines under `<moment>/v0/` with `manifest.json` mapping spoken lines to audio filenames. |

A practice moment needs a unique `name`, `title`, `problem`, positive duration
in seconds (`limit_s` or `lasts`) and `steps`. It can set `start`, `topics`,
`facts` and public `variants`. Each variant replaces whole fields of the base
moment. `--variation 0` plays the first base moment. Subsequent numbers select
its variants in order, then the next base and its variants. The SDK loads
one moment at a time and sends only simulation fields to the bridge.

Keep secrets, exam variations, proof programs, attacks and recorded runs out
of this tree. Include only assets you can redistribute.

## Distribution

The SDK reads folders directly in a source checkout. Build the viewer when
changing TypeScript. No catalog edits are needed. Release builds from a Git
checkout include the viewer code and a small catalog of metadata, the Git
revision and SHA-256 digests. Build from a committed tree so the files at
that revision match the catalog. Source distributions retain the same index.

Listing works offline. On first open the SDK downloads the selected data,
starter and assets from that revision of this repository, verifies each file
and caches it under `$XDG_CACHE_HOME/physical-ai/environments` (default
`~/.cache/physical-ai/environments`). Later opens reuse verified files.
The working folder keeps `.pai-env.json` with the environment name, version
and simulator address. Keep it beside your program.
