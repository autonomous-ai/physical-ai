# `pai-hear`: turns a person’s speech into a timed line

## What it owns

It reads the head microphone from [sound](pai-sound.md). The turn opens on `hearing/turn`. A completed utterance goes to `hearing/line`.
`hearing/heard` reports how far hearing has listened and whether a line is open.

When a possible stop interrupts the lamp, hearing checks that piece of audio separately.
`hearing/word` carries the result for that word ([contract 0.356](../contract/0.356.md)).

The [turn-end child](pai-turn-end.md) reads audio over a pipe. The room microphone and voice comparison services supply evidence about the speaker. `hearing/open` lets a caller open a listening turn. The product uses `mic2/audio`. The optional comparison mode has its own output names.

## What it never does

[Mind](pai-mind.md) decides whom a line addresses. Hearing publishes the final words without waiting for that decision.

<!-- facts: made by os/tools/program-pages/pages.py, not by hand -->

## What it reads

| Topic | Kind | Written by |
|---|---|---|
| `call/pause` | event | `pai-mind` |
| `call/verdict` | kept | `pai-mind` |
| `ears/level` | – | `pai-ears` |
| `gate/senses` | kept | `pai-gate` |
| `mic2/audio` | – | `pai-sound` |
| `mic2/over_voice` | – | `pai-sound` |
| `name/heard` | – | `pai-name` |
| `relay/near` | kept | `pai-cloud` |
| `setup/language` | – | `pai-setup` |
| `speaker/played` | – | `pai-sound` |
| `stop/heard` | event | `pai-stop` |
| `voice/now` | – | `pai-speak` |
| `world/state` | kept | `pai-world` |

## What it writes

| Topic | Kind | Read by |
|---|---|---|
| `diagnostics` | – | `pai-health`, `pai-selftest` |
| `hearing/heard` | kept | `pai-gate`, `pai-mind`, `pai-world` |
| `hearing/line` | event | `pai-act`, `pai-cloud`, `pai-control`, `pai-memory`, `pai-mind`, `pai-name`, `pai-skills`, `pai-thought`, `pai-world` |
| `hearing/turn` | kept | `pai-bridge`, `pai-eyes`, `pai-gate`, `pai-light`, `pai-mind`, `pai-speak`, `pai-world` |
| `hearing/word` | event | `pai-mind`, `pai-world` |
| `world/missed` | event | `pai-world` |

## Services and actions

| It answers | Asked by |
|---|---|
| `hearing/its_name` | `pai-name` |
| `hearing/open` | `pai-control` |

| It asks | Answered by |
|---|---|
| `ears/somebody` | `pai-ears` |
| `voices/whose` | `pai-same-voice` |

## Its code and tests

- Start in [`os/crates/hear/src/main.rs`](../../../os/crates/hear/src/main.rs).
- **On a lamp:** `os/deploy/product/pai-hear.service`
- **Tests:** beside the code and in `os/crates/hear/tests/full_log.rs`
- From `os/` run `cargo test --locked -p pai-hear`.
- **Scenes that check a topic it writes:** `answer-noise`, `asked-at-a-pause`, `asked-while-writing`, `asleep-called-off`, `cut-then-go-on`, `first-unnamed`, `known-next-morning`, `living-heard`, `need-and-a-call`, `need-as-it-rings`, `reminder-asked`, `seam-tap-stop`, `task-long-talk`, `thought-busy`, `thought-hey`, `thought-lets-go`, `thought-reply`, `thought-theirs-first`, `thought-welcome`, `words-of-harm`

<!-- /facts -->

## Run it alone

Use the package tests above. Follow a turn with a pause and check that interim and final words retain their line identity.

## Start reading here

`os/crates/hear/src/ear.rs` opens the subscriptions and publishes words. `os/crates/hear/src/somebody.rs` asks for speaker evidence.
