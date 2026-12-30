# `pai-speak`: turns a speech request into timed speaker audio

## What it owns

It takes the private `speak/say` action from [mind](pai-mind.md) or [act](pai-act.md). It queues the words, synthesizes audio locally through [Phonon](pai-phonon.md) or through a configured provider, and sends `speaker/play` to [sound](pai-sound.md). A request may also carry a wordless sound. `voice/now` identifies the line being answered.

Playback advances on `speaker/played`. A pause, verdict or hold can change what should still sound. The speech state, phrases, spoken lines and action progress let the other programs follow the answer.

## What it never does

The speaker device and volume belong to [sound](pai-sound.md). The caller supplies the words.

<!-- facts: made by os/tools/program-pages/pages.py, not by hand -->

## What it reads

| Topic | Kind | Written by |
|---|---|---|
| `act/request` | event | `pai-attention`, `pai-expression`, `pai-gate`, `pai-mind`, `pai-thought` |
| `call/pause` | event | `pai-mind` |
| `call/verdict` | kept | `pai-mind` |
| `gate/hold` | kept | `pai-gate` |
| `gate/may_say` | kept | `pai-gate` |
| `hearing/turn` | kept | `pai-hear` |
| `mind/decision` | event | `pai-mind` |
| `relay/near` | kept | `pai-cloud` |
| `speaker/played` | – | `pai-sound` |
| `world/state` | kept | `pai-world` |

## What it writes

| Topic | Kind | Read by |
|---|---|---|
| `act/holds/speak` | – | `pai-act` |
| `act/progress` | event | `pai-act`, `pai-bridge`, `pai-cloud`, `pai-control`, `pai-mind`, `pai-skills`, `pai-tasks`, `pai-thought`, `pai-world` |
| `diagnostics` | – | `pai-health`, `pai-selftest` |
| `speaker/play` | – | `pai-sound` |
| `voice/line` | – | `lamp-update`, `pai-act`, `pai-bridge`, `pai-control`, `pai-mind`, `pai-name`, `pai-setup`, `pai-stop`, `pai-thought`, `pai-world` |
| `voice/now` | – | `pai-act`, `pai-bridge`, `pai-expression`, `pai-hear`, `pai-light`, `pai-mind`, `pai-seen`, `pai-world` |
| `voice/phrase` | event | `pai-act` |
| `voice/saying` | event | `pai-mind`, `pai-name`, `pai-stop` |
| `voice/state` | – | `lamp-update`, `pai-body`, `pai-bridge`, `pai-ears`, `pai-expression`, `pai-eyes`, `pai-gate`, `pai-keeper`, `pai-light`, `pai-mind`, `pai-selftest`, `pai-setup`, `pai-skills`, `pai-stop`, `pai-world` |

## Services and actions

| It answers | Asked by |
|---|---|
| `speak/say` | `pai-act`, `pai-mind` |

No fixed bus service or action called.

## Its code and tests

- Start in [`os/crates/speak/src/main.rs`](../../../os/crates/speak/src/main.rs).
- **On a lamp:** `os/deploy/product/pai-speak.service`
- **Tests:** beside the code and in `os/crates/speak/tests/a_talk_over_the_bus.rs`, `os/crates/speak/tests/sounds_as_the_old_voice_did.rs`
- From `os/` run `cargo test --locked -p pai-speak`.
<<<<<<< 026086191264640b1637fcd89d5a27cf31ce0e60
- **Scenes that check a topic it writes:** `act-sounds-talk`, `act-two-marks`, `answer-noise`, `asked-from-then-on`, `asked-while-writing`, `asleep-called-off`, `cut-then-go-on`, `door-kept`, `door-phone`, `door-said`, `due-no-model`, `first-faced`, `first-hold-new-wish`, `first-hold-silent`, `first-hold-stop`, `first-hold-wait`, `first-joke`, `first-minute`, `first-pause`, `first-stop`, `first-two-talking`, `first-unnamed`, `go-on-after-wait`, `light-at-its-lowest`, `news-on-the-phone`, `night-rest`, `reminder-asked`, `repeat-focus`, `repeat-long`, `rings-on-the-phone`, `seam-answer-waits`, `seam-need-focus`, `seam-record`, `seam-same-ask`, `seam-stop-waits`, `seam-tap-stop`, `seam-wish-left`, `see-says`, `see-unwatched`, `skill-light-out`, `sleeps-and-rings`, `split-stop`, `story-due`, `story-talked-into`, `task-long-talk`, `thought-acts-first`, `thought-gave-way`, `thought-looks-alone`, `thought-no-room`, `thought-pale`, `thought-reply`, `thought-said`, `thought-waited`, `unplug-asks`, `words-of-harm`, `yours-later`
=======
- **Scenes that check a topic it writes:** `act-sounds-talk`, `act-two-marks`, `answer-noise`, `asked-from-then-on`, `asked-while-writing`, `asleep-called-off`, `cut-then-go-on`, `due-no-model`, `first-faced`, `first-hold-new-wish`, `first-hold-silent`, `first-hold-stop`, `first-hold-wait`, `first-joke`, `first-minute`, `first-pause`, `first-stop`, `first-two-talking`, `first-unnamed`, `go-on-after-wait`, `light-at-its-lowest`, `need-as-it-rings`, `news-on-the-phone`, `night-rest`, `reminder-asked`, `repeat-focus`, `repeat-long`, `rings-on-the-phone`, `seam-answer-waits`, `seam-need-focus`, `seam-record`, `seam-same-ask`, `seam-stop-waits`, `seam-tap-stop`, `seam-wish-left`, `see-says`, `see-unwatched`, `skill-light-out`, `sleeps-and-rings`, `split-stop`, `story-due`, `story-talked-into`, `task-long-talk`, `thought-acts-first`, `thought-gave-way`, `thought-looks-alone`, `thought-no-room`, `thought-pale`, `thought-reply`, `thought-said`, `thought-waited`, `two-second-calls`, `two-talk-one-calls`, `unplug-asks`, `words-of-harm`, `yours-later`
>>>>>>> 9ef9003c08738f5086754c81b8923a2b701be7bd

<!-- /facts -->

## Run it alone

Use the package tests above. Check the case where speech is interrupted while audio is still queued.

## Start reading here

`os/crates/speak/src/serve.rs` binds the action and connects the playback cursor. `os/crates/speak/src/desk.rs` manages pending requests.
