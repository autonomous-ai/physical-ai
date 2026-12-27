# `pai-speak`: speaks: words made to sound, one after the other, and silent while somebody talks

## What it owns

It makes the lamp's words into sound, has `pai-sound` play them, and tells how much of them was heard.

- **One ask at a time.** What is asked on `speak/say` sounds, waits or is refused. Each ask it takes ends once on `act/progress`: said whole, cut, dropped or failed, by whom, and how much was heard.
- **The voice.** The person's own if they set one, else the lamp's. If one can't say a sentence, the next one does. It asks for one sentence at a time, and hands `pai-sound` at most 160 ms ahead, so that a stop has little to drop.
- **When it is silent.** While somebody speaks, until it is known what their line was. After a noise it goes on where it stopped; after words to somebody else it begins the broken sentence again. A line said to the lamp ends what it was saying. An answer doesn't wait for a radio that was already on, a noise, or people who talk to each other.
- **What ends its words:** its asker, a person's stop, or the gate (`gate/hold`, `gate/may_say`).
- **What it tells of itself:** whether the lamp listens, thinks, speaks or rests (`voice/state`), which line it answers (`voice/now`), and where each sentence and marked phrase sounds (`voice/saying`, `voice/phrase`).
- **Sound without a service.** It keeps the sound of the lamp's own few lines, for when no voice can be reached, plays recordings of up to 30 s, and makes the lamp's "hm?", its breath and the ring of a timer.

## What it never does

- It does not choose the words. `pai-mind` writes them, or whoever asked `pai-act` for a line.
- It does not take asks from everybody. Only `pai-act` and `pai-mind` may ask; the others go through `pai-act`, which gives the voice its turn.
- It does not decide that somebody said stop, or whom a line was for. It goes by `pai-gate` and by `pai-mind`'s `call/verdict`.
- It does not hear people. It reads on `hearing/turn` that somebody speaks (`pai-hear`).
- It does not open the loudspeaker or set the volume. `pai-sound` does.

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

None listed. The register (`os/tools/rules-check/register/speak.tsv`) calls its fixed numbers plumbing, signal processing or safety. The audit of 24 Dec 2026 was made before this program.

## Run it alone

`alone.sh` doesn't know it: it needs a voice's service, and `pai-sound` to play.

**With nothing but Rust,** from `os/`:

```sh
# its whole loop on a bus, with a stand-in service and pai-sound's own player; no key, and nothing is heard
cargo test --locked -p pai-speak --test a_talk_over_the_bus
# all its tests
cargo test --locked -p pai-speak
```

**With the other programs of a talk,** and no key, speaker or network: a developer's example has its questions asked aloud by the computer's own voices, and counts the answers that were lost. It starts the real `pai-sound`, `pai-hear`, `pai-speak`, `pai-mind`, `pai-act`, `pai-gate` and `pai-controls`, with a stand-in for speech to text, the voice and both models. From `os/`, with `/tmp/clips` and `/tmp/al` as folders of your choice (keep the second path short):

```sh
export F=pai-bus/sim-paths,pai-sim/sim-paths
export P="-p pai-mind -p pai-act -p pai-gate -p pai-controls -p pai-bus -p pai-sim -p pai-sound -p pai-hear -p pai-speak"
sh -c 'cargo build --release --locked --features $F $P --bins && cargo build --release --locked --features $F $P --example answers_aloud'
python3 tools/answers-aloud/clips.py /tmp/clips
target/release/examples/answers_aloud /tmp/al target/release /tmp/clips 1 --part 1/4
```

No scene runs the real `pai-speak`: a stand-in voice in `pai-sim` speaks in all of them. `python3 os/tools/brain-v3-acceptance/run-scene.py story-due` shows a timer that rings during a story, with that stand-in.

## Start reading here

- `os/crates/speak/src/desk.rs`: which ask sounds, which waits, when it is silent, and how each ends. The heart of it, with no clock and no bus.
- `os/crates/speak/src/serve.rs`: the loop: what it reads and says on the bus.
- `os/crates/speak/src/door.rs`: what an ask on `speak/say` may hold, and why one is refused.
- `os/crates/speak/src/talk.rs`: one talk, from its pieces to its sound. `os/crates/speak/src/way.rs` hands that sound to `pai-sound`.
- `os/crates/speak/src/voices.rs`: which voice says a sentence. `os/crates/speak/src/service.rs` asks the service.
- `os/crates/speak/tests/a_talk_over_the_bus.rs`: the whole of it, case by case.

The long page is [hear-and-speak.md](../hear-and-speak.md).
