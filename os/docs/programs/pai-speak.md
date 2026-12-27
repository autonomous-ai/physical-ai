# `pai-speak`: speaks: words made to sound, one after the other, and silent while somebody talks

## What it owns

TO WRITE

## What it never does

TO WRITE

<!-- facts: made by os/tools/program-pages/pages.py, not by hand -->

## What it reads

| Topic | Kind | Written by |
|---|---|---|
| `act/request` | event | `pai-attention`, `pai-expression`, `pai-gate`, `pai-mind`, `pai-thought` |
| `call/pause` | event | `pai-mind` |
| `call/verdict` | kept | `pai-mind` |
| `gate/hold` | kept | `pai-gate` |
| `gate/may_say` | kept | `pai-gate` |
| `hearing/turn` | kept | `pai-hear`, `pai-voice` |
| `mind/decision` | event | `pai-mind` |
| `relay/near` | kept | `pai-cloud` |
| `speaker/played` | – | `pai-sound` |

## What it writes

| Topic | Kind | Read by |
|---|---|---|
| `act/progress` | event | `pai-act`, `pai-cloud`, `pai-control`, `pai-mind`, `pai-seen`, `pai-setup`, `pai-skills`, `pai-thought`, `pai-world` |
| `speaker/play` | – | `pai-sound` |
| `voice/line` | – | `pai-act`, `pai-control`, `pai-mind`, `pai-name`, `pai-setup`, `pai-stop`, `pai-thought`, `pai-world` |
| `voice/now` | – | `pai-act`, `pai-expression`, `pai-light`, `pai-mind`, `pai-seen`, `pai-world` |
| `voice/phrase` | event | `pai-act` |
| `voice/saying` | event | `pai-mind`, `pai-name`, `pai-stop` |
| `voice/state` | – | `pai-body`, `pai-ears`, `pai-expression`, `pai-eyes`, `pai-gate`, `pai-light`, `pai-mind`, `pai-selftest`, `pai-setup`, `pai-skills`, `pai-stop`, `pai-voice`, `pai-world` |

## Asks

| It answers | Asked by |
|---|---|
| `speak/say` | by the design, not seen in the code: `pai-act` |

## Its code and tests

- **Code:** `os/crates/speak`
- **On a lamp:** `os/deploy/product/pai-speak.service`
- **Tests:** beside the code and in `os/crates/speak/tests/a_talk_over_the_bus.rs`, `os/crates/speak/tests/own_sounds_as_they_were.rs`, `os/crates/speak/tests/sounds_as_the_old_voice_did.rs`
- **Run them,** from `os/`: `cargo test --locked -p pai-speak`
- **Scenes that check a topic it writes:** `act-sounds-talk`, `act-two-marks`, `answer-noise`, `asked-from-then-on`, `asked-while-writing`, `asleep-called-off`, `cut-then-go-on`, `due-no-model`, `first-faced`, `first-hold-new-wish`, `first-hold-silent`, `first-hold-stop`, `first-hold-wait`, `first-joke`, `first-minute`, `first-pause`, `first-stop`, `first-two-talking`, `first-unnamed`, `go-on-after-wait`, `light-at-its-lowest`, `night-rest`, `reminder-asked`, `repeat-focus`, `repeat-long`, `seam-answer-waits`, `seam-need-focus`, `seam-record`, `seam-same-ask`, `seam-stop-waits`, `seam-tap-stop`, `seam-wish-left`, `see-says`, `see-unwatched`, `sleeps-and-rings`, `split-stop`, `story-due`, `task-long-talk`, `thought-gave-way`, `thought-looks-alone`, `thought-reply`, `thought-said`, `thought-waited`, `words-of-harm`, `yours-later`

<!-- /facts -->

## Rules to go

TO WRITE

## Run it alone

TO WRITE

## Start reading here

TO WRITE
