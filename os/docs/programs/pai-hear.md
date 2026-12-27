# `pai-hear`: hears: when somebody speaks, and the words

## What it owns

TO WRITE

## What it never does

TO WRITE

<!-- facts: made by os/tools/program-pages/pages.py, not by hand -->

## What it reads

| Topic | Kind | Written by |
|---|---|---|
| `call/pause` | event | `pai-mind` |
| `call/verdict` | kept | `pai-mind` |
| `ears/level` | – | `pai-ears` |
| `gate/senses` | kept | `pai-gate` |
| `mic2/audio` | – | `pai-sound`, `pai-voice` |
| `mic2/over_voice` | – | `pai-sound`, `pai-voice` |
| `name/heard` | – | `pai-name` |
| `relay/near` | kept | `pai-cloud` |
| `setup/language` | – | `pai-setup` |
| `speaker/played` | – | `pai-sound` |
| `stop/heard` | event | `pai-stop` |
| `world/state` | kept | `pai-world` |

## What it writes

| Topic | Kind | Read by |
|---|---|---|
| `hear2/line` | – | no program |
| `hear2/turn` | – | no program |
| `hearing/heard` | kept | `pai-mind`, `pai-world` |
| `hearing/line` | event | `pai-act`, `pai-cloud`, `pai-control`, `pai-memory`, `pai-mind`, `pai-skills`, `pai-thought`, `pai-world` |
| `hearing/turn` | kept | `pai-light`, `pai-mind`, `pai-speak`, `pai-voice`, `pai-world` |
| `hearing/word` | event | `pai-mind` |

## Asks

| It answers | Asked by |
|---|---|
| `hearing/open` | `pai-control` |

## Its code and tests

- **Code:** `os/crates/hear`
- **On a lamp:** `os/deploy/product/pai-hear.service`
- **Tests:** beside the code
- **Run them,** from `os/`: `cargo test --locked -p pai-hear`
- **Scenes that check a topic it writes:** `answer-noise`, `asked-while-writing`, `asleep-called-off`, `cut-then-go-on`, `first-unnamed`, `living-heard`, `reminder-asked`, `seam-tap-stop`, `task-long-talk`, `thought-busy`, `thought-hey`, `thought-lets-go`, `thought-reply`, `thought-welcome`, `words-of-harm`

<!-- /facts -->

## Rules to go

TO WRITE

## Run it alone

TO WRITE

## Start reading here

TO WRITE
